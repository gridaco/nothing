//! Read a film as a tree of compositions (RFC 0011). A composition is a folder
//! with an index. Its rows place artwork, media and other compositions on a
//! clock of its own, each by a path relative to the index. The film is the
//! composition that was opened.
use super::ncf_audio;
use super::rows::{Lane, leaf_name, read_ncf_source, take_track_directives};
use super::{
    AuthoringDocument, Background, CompositionFile, DetailFile, Drafts, FrameRate,
    GraphicsPlacement, Project, Shot, Title,
};
use crate::export::{AudioClip, sample_boundary};
use crate::inspect::{Layout, Placement as InspectedPlacement};
use crate::project_watch::InputOwner;
use crate::render::ncf::Scene as NcfScene;
use anyhow::{Context, Result, bail, ensure};
use nothing_format::{
    fonts::FontBindings,
    index::{Marker, is_ncf, read_header, read_markers},
    ncf::NcfDocument,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

/// The fixed name of a composition's index file.
pub(crate) use nothing_format::index::INDEX;

fn timeline_file(path: &Path) -> Result<PathBuf> {
    let file = Project::entry_path(path);
    ensure!(
        file.extension()
            .is_some_and(|extension| extension == "timeline"),
        "expected a .timeline file or composition folder, got {}",
        path.display()
    );
    Ok(file)
}

/// Read the authored label without opening the assets or nested timelines.
pub fn read_timeline_name(path: &Path) -> Result<Option<String>> {
    let file = timeline_file(path)?;
    let source = fs::read_to_string(&file).with_context(|| format!("read {}", file.display()))?;
    let (_, header, _) =
        read_header(&source).with_context(|| format!("read {}", file.display()))?;
    Ok(header.name)
}

/// Rename one timeline in place, including a timeline placed in another project.
pub fn rename_timeline(path: &Path, name: &str) -> Result<()> {
    let file = timeline_file(path)?;
    let file = file
        .canonicalize()
        .with_context(|| format!("open {}", file.display()))?;
    let baseline = fs::read(&file).with_context(|| format!("read {}", file.display()))?;
    let bytes = nothing_format::index::rename_timeline(&baseline, name)
        .with_context(|| format!("rename {}", file.display()))?;
    if bytes != baseline {
        super::storage::write_document(&file, &baseline, &bytes, || Ok(()))
            .with_context(|| format!("save {}", file.display()))?;
    }
    Ok(())
}

enum Target {
    Composition(usize),
    /// A Nothing scene, including its extension, by its path from the opened folder.
    Ncf(String),
    /// A movie or a sound a row names directly, by its path from the opened
    /// folder with its extension.
    Media(String),
}

struct Row {
    line: usize,
    start: u32,
    end: u32,
    track: String,
    lane: Lane,
    /// The last segment of the reference: the name used in an address.
    name: String,
    inpoint: u32,
    target: Target,
    markers: Vec<Marker>,
}

struct Index {
    file: PathBuf,
    bytes: Arc<[u8]>,
    name: Option<String>,
    /// Its folder as written from the opened folder. Empty for the opened one.
    key: String,
    /// The overlay and sound tracks this index switches off.
    off: BTreeSet<String>,
    rows: Vec<Row>,
    /// The extent of its rows on every track. Where no V1 row plays, the picture is black.
    length: u32,
    markers: Vec<Marker>,
}

/// Resolve `.` and `..` without consulting the file system.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir
                if matches!(out.components().next_back(), Some(Component::Normal(_))) =>
            {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// The path of `target` as written from `root`, with `..` where it lies outside.
pub(crate) fn relative(root: &Path, target: &Path) -> String {
    let root: Vec<_> = root.components().collect();
    let target: Vec<_> = target.components().collect();
    let shared = root.iter().zip(&target).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".into(); root.len() - shared];
    parts.extend(
        target[shared..]
            .iter()
            .map(|part| part.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join("/")
}

struct Reader<'a> {
    root: PathBuf,
    /// The bytes of the opened index, when a draft replaces the file on disk.
    draft: Option<&'a [u8]>,
    /// Unsaved text of other indexes, which replaces their files on disk.
    drafts: Option<&'a Drafts>,
    observe: &'a mut dyn FnMut(&Path),
    check_media: bool,
    captured: bool,
    project: Project,
    indexes: Vec<Index>,
    loaded: HashMap<PathBuf, usize>,
    /// The compositions being read, outermost first, to name a cycle.
    open: Vec<PathBuf>,
}

impl<'a> Reader<'a> {
    fn open(
        directory: &Path,
        draft: &'a [u8],
        drafts: Option<&'a Drafts>,
        observe: &'a mut dyn FnMut(&Path),
        check_media: bool,
        captured: bool,
    ) -> Result<(Self, usize)> {
        let root = normalize(directory);
        let (_, header, _) = read_header(std::str::from_utf8(draft)?)
            .with_context(|| format!("read {}", root.join(INDEX).display()))?;
        let project = Project {
            fps: FrameRate(header.fps.0, header.fps.1),
            size: header.size,
            shots: vec![],
            overlays: vec![],
            title: Title::default(),
            audio: vec![],
            graphics: vec![],
            exposure: None,
            allow_shaders: false,
        };
        let mut reader = Self {
            root: root.clone(),
            draft: Some(draft),
            drafts,
            observe,
            check_media,
            captured,
            project,
            indexes: Vec::new(),
            loaded: HashMap::new(),
            open: Vec::new(),
        };
        let opened = reader.load(&root)?;
        Ok((reader, opened))
    }

    fn load(&mut self, dir: &Path) -> Result<usize> {
        if let Some(at) = self.open.iter().position(|open| open == dir) {
            let chain: Vec<_> = self.open[at..]
                .iter()
                .chain([&dir.to_path_buf()])
                .map(|dir| dir.display().to_string())
                .collect();
            bail!("a composition contains itself: {}", chain.join(" → "));
        }
        if let Some(&index) = self.loaded.get(dir) {
            return Ok(index);
        }
        let file = dir.join(INDEX);
        (self.observe)(&file);
        self.open.push(dir.to_path_buf());
        let parsed = self
            .parse(dir, &file)
            .with_context(|| format!("read composition {}", file.display()));
        self.open.pop();
        self.indexes.push(parsed?);
        self.loaded
            .insert(dir.to_path_buf(), self.indexes.len() - 1);
        Ok(self.indexes.len() - 1)
    }

    fn parse(&mut self, dir: &Path, file: &Path) -> Result<Index> {
        let disk;
        let opened = self.draft.take();
        let unsaved = self.drafts.and_then(|drafts| drafts.get(file));
        let bytes = match (opened, unsaved) {
            (Some(bytes), _) => bytes,
            (None, Some(bytes)) => &**bytes,
            (None, None) => {
                ensure!(
                    !self.captured,
                    "composition was outside the accepted project: {}",
                    file.display()
                );
                disk = fs::read(file).context("read the index")?;
                &disk
            }
        };
        let source = std::str::from_utf8(bytes)?;
        let (first, settings, code) = read_header(source)?;
        let mut code = code.peekable();
        ensure!(
            FrameRate(settings.fps.0, settings.fps.1) == self.project.fps
                && settings.size == self.project.size,
            "line {}: a placed composition must have the frame rate and size of the film that places it",
            first.number
        );
        let off: BTreeSet<String> = take_track_directives(&mut code)?
            .into_iter()
            .filter(|(_, _, enabled)| !enabled)
            .map(|(_, track, _)| track.to_owned())
            .collect();
        let (placements, length) = nothing_format::index::placements(code)?;
        let mut attached = BTreeMap::<usize, Vec<Marker>>::new();
        let mut markers = Vec::new();
        for site in read_markers(source)? {
            if let Some(line) = site.placement_line {
                attached.entry(line).or_default().push(site.marker);
            } else {
                markers.push(site.marker);
            }
        }
        let mut rows = Vec::with_capacity(placements.len());
        for nothing_format::index::TrackPlacement { row, kind } in placements {
            let number = row.line;
            let base = normalize(&dir.join(row.name));
            let target = if is_ncf(row.name) {
                (self.observe)(&base);
                ensure!(
                    self.captured
                        || self.drafts.is_some_and(|drafts| drafts.contains_key(&base))
                        || base.is_file(),
                    "line {number}: no scene at {}",
                    base.display()
                );
                Target::Ncf(relative(&self.root, &base))
            } else if row.media {
                (self.observe)(&base);
                ensure!(
                    !self.check_media || base.is_file(),
                    "line {number}: no media file at {}",
                    base.display()
                );
                Target::Media(relative(&self.root, &base))
            } else {
                self.nested_composition(&base, &row)?
            };
            rows.push(Row {
                line: number,
                start: row.start,
                end: row.end,
                track: row.track.to_owned(),
                lane: kind,
                name: leaf_name(row.name).to_owned(),
                inpoint: row.inpoint,
                target,
                markers: attached.remove(&number).unwrap_or_default(),
            });
        }
        Ok(Index {
            file: file.to_path_buf(),
            bytes: bytes.into(),
            name: settings.name,
            key: relative(&self.root, dir),
            off,
            rows,
            length,
            markers,
        })
    }

    /// A row without an extension names a composition folder.
    fn nested_composition(&mut self, base: &Path, row: &super::rows::Placement) -> Result<Target> {
        let number = row.line;
        let nested = base.join(INDEX);
        (self.observe)(&nested);
        ensure!(
            self.drafts
                .is_some_and(|drafts| drafts.contains_key(&nested))
                || nested.is_file(),
            "line {number}: expected a composition at {}; write the .nothing extension for a scene",
            nested.display()
        );
        let child = self.load(base).with_context(|| format!("line {number}"))?;
        // Validate the full authored row, including portions clipped by an outer window.
        let length = self.indexes[child].length;
        let shown_to = row.inpoint.checked_add(row.end - row.start);
        ensure!(
            shown_to.is_some_and(|end| end <= length),
            "line {number}: shows frames {} to {} of a composition that is {length} long",
            row.inpoint,
            u64::from(row.inpoint) + u64::from(row.end - row.start)
        );
        Ok(Target::Composition(child))
    }
}

pub(super) fn font_roots(directory: &Path, source: &[u8]) -> Result<BTreeSet<PathBuf>> {
    let mut ignore = |_: &Path| {};
    let (reader, _) = Reader::open(directory, source, None, &mut ignore, false, false)?;
    Ok(reader
        .indexes
        .iter()
        .flat_map(|index| &index.rows)
        .filter_map(|row| match &row.target {
            Target::Ncf(key) => Some(normalize(&reader.root.join(key))),
            _ => None,
        })
        .collect())
}

/// Turns the tree of indexes into the flat film the engine renders.
struct Film<'a> {
    root: &'a Path,
    indexes: &'a [Index],
    project_frames: u32,
    candidate: Option<(&'a str, &'a [u8])>,
    /// Unsaved text of details, which replaces their files on disk.
    drafts: Option<&'a Drafts>,
    observe: &'a mut dyn FnMut(&Path),
    project: Project,
    details: BTreeMap<String, DetailFile>,
    ncf_scenes: BTreeMap<String, Arc<NcfScene>>,
    ncf_documents: BTreeMap<PathBuf, Arc<NcfDocument>>,
    fonts: Option<Arc<FontBindings>>,
    context: Option<&'a AuthoringDocument>,
    previous: Option<&'a AuthoringDocument>,
    opening: Option<&'a mut crate::render::ncf::OpeningMedia>,
    /// The media files that rows name directly.
    media: BTreeSet<String>,
}

impl Film<'_> {
    /// Share a prepared document across all uses of the scene, including on different tracks.
    fn ncf(&mut self, key: &str, located: impl Fn() -> String) -> Result<Arc<NcfScene>> {
        let checkpoint = self.opening.as_deref().map(|opening| opening.checkpoint());
        let scene = self.prepare_ncf(key).with_context(&located)?;
        if let (Some(checkpoint), Some(opening)) = (checkpoint, &mut self.opening) {
            opening.located_since(checkpoint, located());
        }
        Ok(scene)
    }

    fn prepare_ncf(&mut self, key: &str) -> Result<Arc<NcfScene>> {
        if let Some(scene) = self.ncf_scenes.get(key) {
            return Ok(Arc::clone(scene));
        }
        let source = normalize(&self.root.join(key));
        if let Some(context) = self.context {
            let scene = context.prepared_scenes.get(&source).with_context(|| {
                format!(
                    "scene was outside the accepted project revision: {}",
                    source.display()
                )
            })?;
            self.ncf_scenes.insert(key.to_owned(), Arc::clone(scene));
            self.details.insert(
                key.to_owned(),
                DetailFile {
                    path: key.into(),
                    document: Arc::clone(scene.document()),
                },
            );
            return Ok(Arc::clone(scene));
        }
        let fonts = match &self.fonts {
            Some(fonts) => Arc::clone(fonts),
            None => {
                let fonts = Arc::new(FontBindings::load(self.root, self.observe)?);
                self.fonts = Some(Arc::clone(&fonts));
                fonts
            }
        };
        let (root, drafts, candidate) = (self.root, self.drafts, self.candidate);
        let mut load = |path: &Path| {
            let path = normalize(path);
            match self.ncf_documents.entry(path.clone()) {
                std::collections::btree_map::Entry::Occupied(entry) => Ok(Arc::clone(entry.get())),
                std::collections::btree_map::Entry::Vacant(entry) => {
                    let candidate = candidate
                        .filter(|(id, _)| *id == relative(root, &path))
                        .map(|(_, bytes)| bytes);
                    Ok(Arc::clone(
                        entry.insert(read_ncf_source(&path, drafts, candidate)?),
                    ))
                }
            }
        };
        let document = load(&source)?;
        let previous = self
            .previous
            .and_then(|doc| doc.prepared_scenes.get(&source));
        let previous = previous.map(Arc::as_ref);
        let scene = Arc::new(if let Some(opening) = self.opening.as_deref_mut() {
            NcfScene::prepare_with_media(
                Arc::clone(&document),
                fonts,
                &mut load,
                self.observe,
                previous,
                Some(opening),
            )?
        } else {
            NcfScene::prepare_reusing(
                Arc::clone(&document),
                fonts,
                &mut load,
                self.observe,
                previous,
            )?
        });
        self.ncf_scenes.insert(key.to_owned(), Arc::clone(&scene));
        self.details.insert(
            key.to_owned(),
            DetailFile {
                path: key.into(),
                document,
            },
        );
        Ok(scene)
    }

    /// Black picture where no V1 row plays, so the shots still tile the film.
    fn gap(&mut self, frames: u32) {
        let black = Background {
            color: [0, 0, 0],
            grain: 0,
            seed: 0,
        };
        self.project.shots.push(Shot {
            cameras: vec![],
            camera: None,
            camera_cuts: vec![],
            name: None,
            source: None,
            source_in: 0,
            duration: frames,
            inpoint: 0,
            background: Some(black),
            graphics: vec![],
        });
    }

    /// Place the rows of one composition that the window `[first, last)` of its
    /// own clock shows, starting at film frame `film`.
    fn place(
        &mut self,
        index: usize,
        [first, last]: [u32; 2],
        film: u32,
        parent: &str,
    ) -> Result<Vec<InspectedPlacement>> {
        let indexes = self.indexes;
        let composition = &indexes[index];
        let mut placements = Vec::new();
        let mut overlays = Vec::new();
        // The film frame up to which this use has picture so far.
        let mut pictured = film;
        for row in &composition.rows {
            let line = row.line;
            let located = || format!("{} line {line}", composition.file.display());
            // The part of the row this use shows, and where that part falls in the film.
            let (start, end) = (row.start.max(first), row.end.min(last));
            if start >= end {
                continue;
            }
            let length = end - start;
            let cut_from_head = start - row.start;
            let inpoint = row
                .inpoint
                .checked_add(cut_from_head)
                .context("in-point overflow")?;
            let at = film + (start - first);
            if row.lane == Lane::Picture {
                if at > pictured {
                    self.gap(at - pictured);
                }
                pictured = at + length;
            }
            let mut shown = InspectedPlacement::new(
                parent,
                0,
                &row.name,
                &row.track,
                [row.start, row.end],
                None,
            )?;
            shown.project = [at, at + length];
            shown.inpoint = inpoint;
            shown.row_line = Some(row.line);
            shown.markers.clone_from(&row.markers);
            match (&row.target, row.lane) {
                (Target::Composition(child), _) => {
                    let inner = &indexes[*child];
                    // The row's own window fits its composition, and this is a part of it.
                    let window = [inpoint, inpoint + length];
                    shown.definition = Some(inner.key.clone());
                    shown.children = self.place(*child, window, at, &shown.path)?;
                }
                (Target::Media(key), Lane::Picture) => {
                    // The movie fills the frame. The row's in-point is where it starts.
                    let shot = Shot {
                        cameras: vec![],
                        camera: None,
                        camera_cuts: vec![],
                        name: None,
                        source: Some(key.into()),
                        source_in: 0,
                        duration: length,
                        inpoint,
                        background: None,
                        graphics: vec![],
                    };
                    shown.definition = Some(key.clone());
                    shown.owner = Some(InputOwner::Shot(self.project.shots.len()));
                    self.media.insert(key.clone());
                    self.project.shots.push(shot);
                }
                (Target::Media(key), _) => {
                    let fps = self.project.fps;
                    let from = sample_boundary(fps, at)?;
                    let to = sample_boundary(fps, at + length)?;
                    // A sound on a track that is off keeps its place and is left out of the mix.
                    let enabled = !composition.off.contains(&row.track);
                    shown.enabled = enabled;
                    shown.definition = Some(key.clone());
                    shown.owner = Some(InputOwner::Audio(self.project.audio.len()));
                    self.media.insert(key.clone());
                    self.project.audio.push(AudioClip {
                        source: key.into(),
                        start_sample: from,
                        source_in_sample: sample_boundary(fps, inpoint)?,
                        samples: to - from,
                        gain: 1.,
                        gain_curves: vec![],
                        enabled,
                    });
                }
                (Target::Ncf(key), lane) => {
                    inpoint
                        .checked_add(length)
                        .context("scene source range exceeds the timeline clock")
                        .with_context(located)?;
                    shown.definition = Some(key.clone());
                    let fps = self.project.fps;
                    let scene = self.ncf(key, located)?;
                    let enabled = !composition.off.contains(&row.track);
                    shown.enabled = enabled;
                    let clips = ncf_audio::clips(
                        scene.document(),
                        ncf_audio::Window {
                            fps,
                            project_frames: self.project_frames,
                            frames: [at, at + length],
                            inpoint,
                            enabled,
                        },
                        &mut |path| {
                            self.ncf_documents
                                .get(&normalize(path))
                                .cloned()
                                .or_else(|| scene.reference_document(&normalize(path)))
                                .with_context(|| {
                                    format!("NCF reference {} was not prepared", path.display())
                                })
                        },
                    )
                    .with_context(located)?;
                    self.project.audio.extend(clips);
                    match lane {
                        Lane::Picture => {
                            let index = self.project.shots.len();
                            shown.owner = Some(InputOwner::Shot(index));
                            self.project.shots.push(Shot {
                                cameras: vec![],
                                camera: None,
                                camera_cuts: vec![],
                                name: None,
                                source: None,
                                source_in: 0,
                                duration: length,
                                inpoint,
                                background: Some(Background {
                                    color: [0, 0, 0],
                                    grain: 0,
                                    seed: 0,
                                }),
                                graphics: vec![scene.graphic(fps)],
                            });
                        }
                        Lane::Overlay(number) => {
                            overlays.push((
                                number,
                                placements.len(),
                                GraphicsPlacement {
                                    detail: key.clone(),
                                    start: at,
                                    duration: length,
                                    inpoint,
                                    enabled,
                                    graphics: vec![scene.graphic(fps)],
                                },
                            ));
                        }
                        Lane::Sound(_) => unreachable!("validated picture track"),
                    }
                }
            }
            placements.push(shown);
        }
        if pictured < film + (last - first) {
            self.gap(film + (last - first) - pictured);
        }
        // Compositions placed here have added their overlays already, so the
        // overlays of this one paint above them, a higher track above a lower.
        overlays.sort_by_key(|&(number, ..)| number);
        for (_, slot, overlay) in overlays {
            placements[slot].owner = Some(InputOwner::Overlay(self.project.overlays.len()));
            self.project.overlays.push(overlay);
        }
        Ok(placements)
    }
}

/// `directory` holds the opened index. `draft` replaces its bytes on disk, and
/// `drafts` those of the indexes it places.
pub(super) fn read_in(
    directory: &Path,
    draft: &[u8],
    drafts: Option<&Drafts>,
    candidate: Option<(&str, &[u8])>,
    observe: &mut dyn FnMut(&Path),
    context: Option<&AuthoringDocument>,
    previous: Option<&AuthoringDocument>,
    opening: Option<&mut crate::render::ncf::OpeningMedia>,
) -> Result<AuthoringDocument> {
    let (reader, opened) = Reader::open(
        directory,
        draft,
        drafts,
        observe,
        context.is_none(),
        context.is_some(),
    )?;
    let Reader {
        root,
        project,
        indexes,
        observe,
        ..
    } = reader;
    let mut film = Film {
        root: &root,
        indexes: &indexes,
        project_frames: indexes[opened].length,
        candidate,
        drafts,
        observe,
        project,
        details: BTreeMap::new(),
        ncf_scenes: BTreeMap::new(),
        ncf_documents: BTreeMap::new(),
        fonts: None,
        context,
        previous,
        opening,
        media: BTreeSet::new(),
    };
    let placements = film.place(opened, [0, indexes[opened].length], 0, "")?;
    for composition in &indexes {
        for row in &composition.rows {
            match &row.target {
                Target::Ncf(key) if !film.details.contains_key(key) => {
                    film.ncf(key, || {
                        format!("{} line {}", composition.file.display(), row.line)
                    })?;
                }
                // A file that no use shows is still part of the film.
                Target::Media(key) => {
                    film.media.insert(key.clone());
                }
                _ => {}
            }
        }
    }
    if let Some((name, _)) = candidate {
        ensure!(
            film.details.contains_key(name),
            "detail {name:?} is not placed in this film"
        );
    }
    let name = indexes[opened].name.clone().unwrap_or_else(|| {
        let folder_name = |path: &Path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
        };
        folder_name(&root)
            .or_else(|| {
                let directory = if root.as_os_str().is_empty() {
                    Path::new(".")
                } else {
                    &root
                };
                folder_name(&directory.canonicalize().ok()?)
            })
            .unwrap_or_else(|| "film".into())
    });
    // A placed composition is a definition. Its rows are listed on its own clock,
    // whole, so a row that some use cuts or hides is still found here.
    let mut compositions = BTreeMap::new();
    for (at, index) in indexes.iter().enumerate() {
        if at == opened {
            continue;
        }
        let mut rows = Vec::with_capacity(index.rows.len());
        for row in &index.rows {
            let definition = match &row.target {
                Target::Composition(child) => indexes[*child].key.clone(),
                Target::Ncf(key) | Target::Media(key) => key.clone(),
            };
            let span = [row.start, row.end];
            let mut listed =
                InspectedPlacement::new("", 0, &row.name, &row.track, span, Some(definition))?;
            listed.inpoint = row.inpoint;
            listed.row_line = Some(row.line);
            listed.markers.clone_from(&row.markers);
            listed.enabled = !index.off.contains(&row.track);
            rows.push(listed);
        }
        compositions.insert(
            index.key.clone(),
            CompositionFile {
                path: Path::new(&index.key).join(INDEX),
                source: index.file.clone(),
                off: index.off.clone(),
                duration: index.length,
                rows,
                markers: index.markers.clone(),
            },
        );
    }
    Ok(AuthoringDocument {
        project: film.project,
        fonts: crate::font_report::AuthoredFontReport::collect(&root, film.ncf_scenes.values()),
        details: film.details,
        media: film.media,
        compositions,
        prepared_scenes: film
            .ncf_scenes
            .into_iter()
            .map(|(key, scene)| (normalize(&root.join(key)), scene))
            .collect(),
        picture_root: root.clone(),
        indexes: indexes
            .iter()
            .map(|index| (index.file.clone(), Arc::clone(&index.bytes)))
            .collect(),
        layout: Layout {
            name,
            placements,
            off: indexes[opened].off.clone(),
            markers: indexes[opened].markers.clone(),
        },
    })
}
