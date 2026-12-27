//! Opening a scene with everything it uses: other scenes, images, brushes,
//! shaders and footage.
use super::{
    Element, Scene, brush, describe, elements,
    file::{SceneFile, SceneTree, picture_tokens},
    fonts, is_drawable, media,
    names::Names,
    paint, rig, shader, time_dependent,
};
use crate::project::normalize;
use anyhow::{Context, Result, ensure};
use nothing_format::{
    fonts::FontBindings,
    ncf::{self, NcfDocument, UnqualifiedAttributes},
};
use roxmltree::Node;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};
use yoke::Yoke;

impl Scene {
    #[cfg(test)]
    pub(crate) fn prepare(
        document: Arc<NcfDocument>,
        fonts: Arc<FontBindings>,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        observe: &mut dyn FnMut(&Path),
    ) -> Result<Self> {
        Self::prepare_reusing(document, fonts, load, observe, None)
    }

    pub(crate) fn prepare_reusing(
        document: Arc<NcfDocument>,
        fonts: Arc<FontBindings>,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        observe: &mut dyn FnMut(&Path),
        previous: Option<&Self>,
    ) -> Result<Self> {
        Self::prepare_with_media(document, fonts, load, observe, previous, None)
    }

    pub(crate) fn prepare_with_media(
        document: Arc<NcfDocument>,
        fonts: Arc<FontBindings>,
        load: &mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
        observe: &mut dyn FnMut(&Path),
        previous: Option<&Self>,
        opening: Option<&mut OpeningMedia>,
    ) -> Result<Self> {
        let mut preparation = Preparation {
            load,
            observe,
            stack: BTreeSet::new(),
            loaded: BTreeMap::new(),
            media: BTreeMap::new(),
            previous,
            opening,
        };
        let file = preparation.file(document)?;
        Ok(Self {
            file,
            fonts: Arc::new(fonts::FontEnvironment::new(fonts)?),
            media: preparation.media,
            inputs: Arc::default(),
        })
    }
}

/// Checks held by one opening candidate. Rendering initializes only the
/// footage it reads, and the same footage is validated at full acceptance.
#[derive(Default)]
pub(crate) struct OpeningMedia {
    footage: BTreeMap<PathBuf, Arc<media::Footage>>,
    probes: media::OpeningProbes,
    checks: Vec<MediaInterval>,
}

struct MediaInterval {
    footage: Arc<media::Footage>,
    placement: ncf::Placement,
    muted: bool,
    locations: Vec<String>,
}

impl OpeningMedia {
    pub(crate) fn checkpoint(&self) -> usize {
        self.checks.len()
    }

    pub(crate) fn located_since(&mut self, checkpoint: usize, location: String) {
        for check in &mut self.checks[checkpoint..] {
            check.locations.push(location.clone());
        }
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn require_full_for_direct_movies(&self, project: &crate::Project) {
        if self.footage.is_empty() {
            return;
        }
        let sources = project
            .shots
            .iter()
            .filter_map(|shot| shot.source.as_deref());
        // Direct sampling depends on the completed CFR/VFR classification.
        for path in sources {
            if let Some(footage) = self.footage.get(&canonical_path(path)) {
                footage.require_full_scan();
            }
        }
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn sampling_failed(&self) -> bool {
        self.footage
            .values()
            .any(|footage| footage.preparation_failed())
    }

    #[cfg(feature = "host-audio")]
    pub(crate) fn release_samples(&self) {
        for footage in self.footage.values() {
            footage.release_opening_sample();
        }
    }

    #[cfg_attr(not(feature = "host-audio"), allow(dead_code))]
    pub(crate) fn finish(self) -> Result<()> {
        for check in self.checks {
            let mut result = check.footage.validate(&check.placement, check.muted);
            for location in check.locations {
                result = result.with_context(|| location);
            }
            result?;
        }
        Ok(())
    }
}

struct Preparation<'a> {
    load: &'a mut dyn FnMut(&Path) -> Result<Arc<NcfDocument>>,
    observe: &'a mut dyn FnMut(&Path),
    stack: BTreeSet<PathBuf>,
    loaded: BTreeMap<PathBuf, Arc<SceneFile>>,
    media: BTreeMap<PathBuf, Arc<media::Footage>>,
    previous: Option<&'a Scene>,
    opening: Option<&'a mut OpeningMedia>,
}

impl Preparation<'_> {
    pub(super) fn file(&mut self, doc: Arc<NcfDocument>) -> Result<Arc<SceneFile>> {
        // A scene's authored directory determines its relative references.
        // Two aliases of the same file can therefore resolve different dependencies.
        let key = normalize(doc.path());
        if let Some(file) = self.loaded.get(&key) {
            return Ok(Arc::clone(file));
        }
        enter_reference(&mut self.stack, &key, doc.path())?;
        let has_rig = ncf::rig::validate(&doc)?;
        let mut references = BTreeMap::new();
        let mut images = BTreeMap::new();
        let mut brushes = BTreeMap::new();
        let mut shaders = BTreeMap::new();
        let mut media = BTreeMap::new();
        let mut placements = BTreeMap::new();
        let tree: Yoke<SceneTree<'static>, _> =
            Yoke::attach_to_cart(Arc::clone(&doc), |doc| SceneTree(doc.xml()));
        let viewport;
        let rate;
        let picture_source;
        let spatial;
        let still;
        let static_prefix;
        {
            let xml = &tree.get().0;
            let root = xml.root_element();
            picture_source = picture_tokens(root, has_rig);
            viewport = ncf::viewport(root)?;
            rate = ncf::scene_rate(root)?;
            spatial = elements(root).any(|node| {
                node.has_tag_name("camera")
                    && matches!(
                        node.unqualified_attribute("projection"),
                        Some("perspective" | "orthographic")
                    )
            });
            still = !has_rig && !time_dependent(root);
            // A varying scene background or camera would change the pixels of
            // even unanimated drawables. Keep the cached prefix in output space.
            static_prefix = if has_rig
                || spatial
                || elements(root).any(|child| {
                    child.has_tag_name("animate")
                        || child.has_tag_name("camera") && time_dependent(child)
                }) {
                0
            } else {
                elements(root)
                    .filter(|&node| is_drawable(node))
                    .take_while(|&node| !time_dependent(node))
                    .count()
            };
            if has_rig {
                images = rig::textures(&doc, xml, self.observe)?;
            }
            for node in xml.descendants().filter(Node::is_element) {
                let name = node.tag_name().name();
                let placement = if name == "sequence" {
                    let rate = rate.as_ref().context("validated sequence rate")?;
                    let placement = ncf::placement(node, rate)?;
                    Some(placements.entry(node.range().start).or_insert(placement))
                } else {
                    None
                };
                if let Some(href) = brush::href(node) {
                    let path = reference_path(&doc, node, href)?;
                    (self.observe)(&path);
                    if !brushes.contains_key(href) {
                        let art = brush::Artwork::open(&path)
                            .with_context(|| ncf::location(doc.path(), node))?;
                        brushes.insert(href.to_owned(), art);
                    }
                    continue;
                }
                let Some(href) = node.unqualified_attribute("href") else {
                    continue;
                };
                if name == "shader" {
                    let path = reference_path(&doc, node, href)?;
                    (self.observe)(&path);
                    if !shaders.contains_key(href) {
                        let program =
                            shader::open(&path).with_context(|| ncf::location(doc.path(), node))?;
                        shaders.insert(href.to_owned(), program);
                    }
                    shader::check(&doc, node, &shaders[href])?;
                    continue;
                }
                if !matches!(name, "sequence" | "image") {
                    continue;
                }
                let path = reference_path(&doc, node, href)?;
                (self.observe)(&path);
                if name == "sequence" && is_ncf(&path) {
                    if !references.contains_key(href) {
                        let child =
                            (self.load)(&path).with_context(|| ncf::location(doc.path(), node))?;
                        let checkpoint = self.opening.as_deref().map(OpeningMedia::checkpoint);
                        let child = self
                            .file(child)
                            .with_context(|| ncf::location(doc.path(), node))?;
                        if let (Some(checkpoint), Some(opening)) = (checkpoint, &mut self.opening) {
                            opening.located_since(checkpoint, ncf::location(doc.path(), node));
                        }
                        references.insert(href.to_owned(), child);
                    }
                    // Two placements can use the same checked source and still
                    // have different inputs. Check each edge, even if trimmed.
                    if let Some(saved) = ncf::motion::Sample::saved_inputs(node) {
                        ncf::motion::Sample::placement_inputs(
                            references[href].xml(),
                            Some(saved),
                            &[],
                        )
                        .map_err(anyhow::Error::msg)
                        .with_context(|| ncf::location(doc.path(), node))?;
                    }
                } else if name == "image" && !images.contains_key(href) {
                    let image = paint::StillImage::open(&path)
                        .with_context(|| ncf::location(doc.path(), node))?;
                    images.insert(href.to_owned(), image);
                } else if let Some(placement) = placement {
                    let media_key = canonical_path(&path);
                    let footage = match self.media.entry(media_key) {
                        std::collections::btree_map::Entry::Occupied(entry) => {
                            Arc::clone(entry.get())
                        }
                        std::collections::btree_map::Entry::Vacant(entry) => {
                            // Recheck the source even if the authored scene changed only
                            // in time or position. Every candidate validates its new interval.
                            let previous = self
                                .previous
                                .and_then(|scene| scene.media.get(entry.key()))
                                .filter(|footage| footage.is_current(&path));
                            let footage = if let Some(opening) = &mut self.opening {
                                Arc::clone(
                                    opening.footage.entry(entry.key().clone()).or_insert_with(
                                        || {
                                            Arc::new(media::Footage::deferred(
                                                &path,
                                                &opening.probes,
                                            ))
                                        },
                                    ),
                                )
                            } else {
                                match previous {
                                    Some(footage) => Arc::clone(footage),
                                    None => Arc::new(
                                        media::Footage::open(&path)
                                            .with_context(|| ncf::location(doc.path(), node))?,
                                    ),
                                }
                            };
                            Arc::clone(entry.insert(footage))
                        }
                    };
                    if let Some(opening) = &mut self.opening {
                        opening.checks.push(MediaInterval {
                            footage: Arc::clone(&footage),
                            placement: placement.clone(),
                            muted: explicitly_muted(node),
                            locations: vec![ncf::location(doc.path(), node)],
                        });
                    } else {
                        footage
                            .validate(placement, explicitly_muted(node))
                            .with_context(|| ncf::location(doc.path(), node))?;
                    }
                    media.insert(href.to_owned(), footage);
                }
            }
        }
        self.stack.remove(&key);
        let file = Arc::new(SceneFile {
            rig: has_rig
                .then(|| rig::Rig::prepare(&tree.get().0))
                .transpose()?,
            tracks: ncf::Tracks::read(&tree.get().0, rate.as_ref()),
            names: Names::read(&tree.get().0),
            restless: describe::Restless::read(&tree.get().0),
            doc,
            tree,
            picture_source,
            viewport,
            rate,
            placements,
            references,
            images,
            brushes,
            shaders,
            media,
            spatial,
            still,
            static_prefix,
        });
        self.loaded.insert(key, Arc::clone(&file));
        Ok(file)
    }
}

fn canonical_path(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

pub(super) fn enter_reference(
    stack: &mut BTreeSet<PathBuf>,
    key: &Path,
    path: &Path,
) -> Result<()> {
    ensure!(
        stack.insert(key.to_owned()),
        "{}: recursive NCF scene reference",
        path.display()
    );
    ensure!(
        stack.len() <= 128,
        "{}: NCF reference nesting exceeds 128 scenes",
        path.display()
    );
    Ok(())
}

pub(super) fn reference_path(
    document: &NcfDocument,
    node: Element<'_, '_>,
    href: &str,
) -> Result<PathBuf> {
    document
        .resolve_reference(href)
        // Resolve symlinks and parent components in filesystem order, like
        // the standalone preview. The image loader pins the resulting file.
        .map(|path| {
            if node.has_tag_name("image") || node.has_tag_name("mesh") {
                path
            } else {
                normalize(&path)
            }
        })
        .with_context(|| ncf::location(document.path(), node))
}

pub(super) fn is_ncf(path: &Path) -> bool {
    path.extension()
        .is_some_and(|name| name.eq_ignore_ascii_case("nothing"))
}

fn explicitly_muted(node: Element<'_, '_>) -> bool {
    node.unqualified_attribute("gain")
        .is_some_and(|value| ncf::finite(value).is_ok_and(|gain| gain == 0.))
        && crate::project::ncf_audio::gain_animation(node).is_none()
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::graphics::SampleTime;
    use crate::project::FrameRate;
    use crate::render::ncf::Scene;

    /// A scene that shows eight frames of a movie beside it.
    #[cfg(unix)]
    const CUT: &str = r#"<scene width="640" height="360" frame-rate="24">
          <sequence href="clip.mp4" begin="0f" dur="8f" source-start="0s"/>
        </scene>"#;

    /// Put that movie into a folder, in place of the one that is there.
    #[cfg(unix)]
    fn put_movie(folder: &Path) -> Result<()> {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        std::fs::copy(fixture, folder.join("new.mp4"))?;
        std::fs::rename(folder.join("new.mp4"), folder.join("clip.mp4"))?;
        Ok(())
    }

    /// The index of the first movie in a project's scenes.
    #[cfg(unix)]
    fn movie_in(document: &crate::AuthoringDocument) -> &Arc<media::Footage> {
        let mut movies = document
            .project
            .scenes()
            .flat_map(|layer| layer.scene.media.values());
        movies.next().expect("a movie in a scene")
    }

    #[cfg(unix)]
    #[test]
    fn each_scene_reference_resolves_assets_from_its_declaring_path() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let source = dir.path().join("source.nothing");
        std::fs::write(
            &source,
            r#"<scene width="1" height="1" frame-rate="24">
            <sequence href="color.nothing" begin="0f" dur="1s" source-start="0s"/>
        </scene>"#,
        )?;
        for (name, color) in [("left", "#FF0000FF"), ("right", "#00FF00FF")] {
            let folder = dir.path().join(name);
            std::fs::create_dir(&folder)?;
            std::os::unix::fs::symlink(&source, folder.join("alias.nothing"))?;
            std::fs::write(
                folder.join("color.nothing"),
                format!(r#"<scene width="1" height="1" background="{color}"/>"#),
            )?;
        }
        let master = Arc::new(NcfDocument::parse(dir.path().join("master.nothing"), r#"<scene width="2" height="1" frame-rate="24">
            <sequence href="./left/alias.nothing" begin="0f" dur="1s" source-start="0s"/>
            <sequence href="./right/alias.nothing" begin="0f" dur="1s" source-start="0s" translate-x="1"/>
        </scene>"#.to_owned())?);
        let scene = Scene::prepare(
            master,
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let raster = scene.paint_frame(
            [2, 1],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 0, 0), [255, 0, 0, 255]);
        assert_eq!(pixel(&raster, 1, 0), [0, 255, 0, 255]);
        Ok(())
    }

    #[cfg(all(feature = "host-audio", unix))]
    #[test]
    fn timeline_edit_reuses_movie_indexes_until_the_source_or_profile_changes() -> Result<()> {
        use crate::{graphics::PreparedAssets, project::Drafts, project_watch::ProjectInputs};
        use std::fs;

        let dir = tempfile::tempdir()?;
        let root = dir.path();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        let movie = root.join("clip.mp4");
        let scene = root.join("cut.nothing");
        let index = root.join("composition.timeline");
        let composition =
            "composition fps 24/1 size 640x360\n[0,24) V1 clip.mp4\n[2,10) V2 cut.nothing\n";
        let artwork = r#"<scene width="640" height="360" frame-rate="24">
          <sequence href="clip.mp4" begin="0f" dur="8f" source-start="0s"/>
        </scene>"#;
        fs::copy(&fixture, &movie)?;
        fs::write(&index, composition)?;
        fs::write(&scene, artwork)?;
        let (initial, initial_inputs) = ProjectInputs::load(root)?;
        let initial_assets = PreparedAssets::prepare(&initial.project, None, &initial_inputs)?;
        let direct = (movie.clone(), [640, 360]);

        let moved = composition.replace("[2,10)", "[4,12)");
        let mut draft = Drafts::from([(index.clone(), moved.clone().into_bytes().into())]);
        let (edit, edit_inputs) =
            ProjectInputs::load_candidate(root, Some(&draft), Some(&initial))?;
        let edit_assets = PreparedAssets::prepare(
            &edit.project,
            Some((&initial_assets, &initial_inputs)),
            &edit_inputs,
        )?;
        assert!(Arc::ptr_eq(movie_in(&initial), movie_in(&edit)));
        assert!(Arc::ptr_eq(
            &initial_assets.profiles[&direct],
            &edit_assets.profiles[&direct]
        ));

        let changed_rate = moved.replace("24/1", "30/1");
        draft.insert(index.clone(), changed_rate.into_bytes().into());
        let (faster, faster_inputs) =
            ProjectInputs::load_candidate(root, Some(&draft), Some(&edit))?;
        let faster_assets = PreparedAssets::prepare(
            &faster.project,
            Some((&edit_assets, &edit_inputs)),
            &faster_inputs,
        )?;
        assert!(Arc::ptr_eq(movie_in(&edit), movie_in(&faster)));
        assert!(!Arc::ptr_eq(
            &edit_assets.profiles[&direct],
            &faster_assets.profiles[&direct]
        ));

        draft.insert(index.clone(), moved.into_bytes().into());
        draft.insert(
            scene.clone(),
            artwork.replace("8f", "50s").into_bytes().into(),
        );
        let error = ProjectInputs::load_candidate(root, Some(&draft), Some(&edit))
            .err()
            .expect("reused index must still validate the requested source interval");
        assert!(format!("{error:#}").contains("source interval"));
        draft.remove(&scene);

        let replacement = root.join("new.mp4");
        fs::copy(&fixture, &replacement)?;
        fs::rename(replacement, &movie)?;
        let (replaced, replaced_inputs) =
            ProjectInputs::load_candidate(root, Some(&draft), Some(&edit))?;
        let replaced_assets = PreparedAssets::prepare(
            &replaced.project,
            Some((&edit_assets, &edit_inputs)),
            &replaced_inputs,
        )?;
        assert!(!Arc::ptr_eq(movie_in(&edit), movie_in(&replaced)));
        assert!(!Arc::ptr_eq(
            &edit_assets.profiles[&direct],
            &replaced_assets.profiles[&direct]
        ));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn a_scene_opened_by_itself_keeps_its_movie_index_until_the_movie_is_replaced() -> Result<()> {
        use crate::{project::Drafts, project_watch::ProjectInputs};

        let dir = tempfile::tempdir()?;
        let scene = dir.path().join("cut.nothing");
        put_movie(dir.path())?;
        std::fs::write(&scene, CUT)?;
        let (opened, _) = ProjectInputs::load(&scene)?;
        let edited = |from: &str, to: &str| {
            let text = CUT.replace(from, to);
            let draft = Drafts::from([(scene.clone(), text.into_bytes().into())]);
            ProjectInputs::load_candidate(&scene, Some(&draft), Some(&opened)).map(|(next, _)| next)
        };
        for (from, to) in [
            ("<sequence", r#"<sequence opacity="0.5""#),
            (r#"begin="0f""#, r#"begin="4f""#),
            (r#"frame-rate="24""#, r#"frame-rate="30""#),
        ] {
            let next = edited(from, to)?;
            assert!(Arc::ptr_eq(movie_in(&opened), movie_in(&next)), "{to}");
        }
        let error = edited("8f", "50s")
            .err()
            .expect("a kept index must still validate the requested source interval");
        assert!(format!("{error:#}").contains("source interval"));

        let reloaded = || ProjectInputs::load_candidate(&scene, None, Some(&opened));
        assert!(Arc::ptr_eq(movie_in(&opened), movie_in(&reloaded()?.0)));
        put_movie(dir.path())?;
        assert!(!Arc::ptr_eq(movie_in(&opened), movie_in(&reloaded()?.0)));
        Ok(())
    }

    #[cfg(all(feature = "host-audio", unix))]
    #[test]
    fn a_reload_without_an_editor_keeps_the_movie_index_until_the_movie_is_replaced() -> Result<()>
    {
        use crate::host::{PreparedSnapshot, ProjectSnapshot};

        let dir = tempfile::tempdir()?;
        let root = dir.path();
        put_movie(root)?;
        std::fs::write(root.join("cut.nothing"), CUT)?;
        std::fs::write(
            root.join("composition.timeline"),
            "composition fps 24/1 size 640x360\n[0,8) V1 cut.nothing\n",
        )?;
        let opened = ProjectSnapshot::load(root, 0)?;

        let faded = CUT.replace("<sequence", r#"<sequence opacity="0.5""#);
        std::fs::write(root.join("cut.nothing"), faded)?;
        let (_, changed) = PreparedSnapshot::reload(root, &opened, None)?;
        let kept = movie_in(&changed.snapshot.document);
        assert!(Arc::ptr_eq(movie_in(&opened.document), kept));

        put_movie(root)?;
        let (_, replaced) = PreparedSnapshot::reload(root, &changed.snapshot, None)?;
        assert!(!Arc::ptr_eq(kept, movie_in(&replaced.snapshot.document)));
        Ok(())
    }

    #[test]
    fn a_movies_soundtrack_requires_an_explicit_unanimated_mute() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        let output = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(fixture)
            .args([
                "-f",
                "lavfi",
                "-i",
                "anullsrc=channel_layout=stereo:sample_rate=48000",
                "-map",
                "0:v",
                "-map",
                "1:a",
                "-c:v",
                "copy",
                "-c:a",
                "aac",
                "-shortest",
            ])
            .arg(dir.path().join("clip.mp4"))
            .output()?;
        ensure!(
            output.status.success(),
            "ffmpeg: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let prepare = |second: &str| -> Result<Scene> {
            let doc = Arc::new(NcfDocument::parse(
                dir.path().join("cut.nothing"),
                format!(
                    r#"<scene width="640" height="360" frame-rate="24">
                <sequence href="clip.mp4" begin="0f" dur="1f" source-start="0s" gain="0"/>{second}
            </scene>"#
                ),
            )?);
            Scene::prepare(doc, Arc::default(), &mut |_| unreachable!(), &mut |_| {})
        };
        let scene = prepare("")?;
        let raster = scene.paint_frame(
            [640, 360],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 0, 0)[3], 255);
        for second in [
            r#"<sequence href="clip.mp4" begin="1f" dur="1f" source-start="0s"/>"#,
            r#"<sequence href="clip.mp4" begin="1f" dur="1f" source-start="0s" gain="0"><animate attributeName="gain"><key frame="0" value="0" ease="linear"/><key frame="1" value="1"/></animate></sequence>"#,
            r#"<group><morph id="unmute" weight="1"/><sequence href="clip.mp4" begin="1f" dur="1f" source-start="0s" gain="0"><morph-target morph="unmute" gain="1"/></sequence></group>"#,
        ] {
            let error = format!("{:#}", prepare(second).unwrap_err());
            assert!(error.contains("static gain of zero"), "{error}");
        }
        Ok(())
    }

    #[test]
    fn compound_trim_checks_base_and_unsampled_keys_at_their_source() -> Result<()> {
        for (path, end, keys, invalid) in [
            (
                "M 1 1 H 7 Z M 12 1 H 18 Z",
                "1.1",
                "",
                "<trim>: invalid end",
            ),
            ("M 0 0 M 1 1 H 7 Z", "1.1", "", "<trim>: invalid end"),
            ("M 1 1 H 7 Z Z", "1.1", "", "<trim>: invalid end"),
            (
                "M 1 1 H 7 Z M 12 1 H 18 Z",
                "1",
                r#"<animate attributeName="end">
                    <key frame="12" value="0.5" ease="hold"/>
                    <key frame="24" value="-0.1"/>
                </animate>"#,
                "<key>: invalid end",
            ),
        ] {
            let scene = source(&format!(
                r##"<scene width="24" height="16" frame-rate="24">
                    <shape><path d="{path}"/>
                        <stroke stroke-width="0">
                            <trim start="0" end="{end}">{keys}</trim>
                            <paint><solid color="#FFFFFFFF"/></paint>
                        </stroke>
                    </shape>
                </scene>"##
            ))?;
            let result = scene.paint_frame(
                [24, 16],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            );
            let error = result
                .err()
                .context("expected an invalid trim diagnostic")?;
            assert!(format!("{error:#}").contains(invalid), "{error:#}");
        }
        Ok(())
    }
}
