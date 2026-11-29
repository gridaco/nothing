//! What a film can place, and what bringing one of those in means.
//!
//! A drop names what is brought in, a frame, and the track or the point in the
//! picture it was let go over. The kind of the thing decides where it can go:
//! a sound goes to a sound track, a composition and a shot go to V1, and a
//! picture goes to V1 or above it. Final Cut Pro, Premiere and Resolve route a
//! clip by its kind the same way.
use super::{
    Draft, EditResult, EditorError, EditorSession, LayerRef, ROOT, Target, handles::written, under,
};
use crate::{
    FrameRate, Project,
    media::probe::{self, Holds, Probe},
    project::{
        self, Drafts, INDEX, Lane, NewRow, PictureEdit, index_extent, is_media, lane, leaf_name,
        normalize, place_rows, relative,
    },
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

/// How long a still or a piece of artwork lasts when a drop does not say.
/// Premiere and Resolve bring a still in at five seconds.
const STILL_SECONDS: u32 = 5;
/// Where an imported file is copied to, under the opened folder.
const IMPORTS: &str = "assets";
/// How deep under the opened folder the list looks, and how many files it reads.
const DEPTH: usize = 6;
const ENTRIES: usize = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MediaKind {
    Composition,
    Artwork,
    Movie,
    Image,
    Sound,
}

/// One thing a film can place.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaItem {
    /// Its path from the opened folder, as a row of the opened index names it.
    pub source: String,
    pub name: String,
    pub kind: MediaKind,
    /// The length of a movie, a sound or a composition in frames of the film.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frames: Option<u32>,
    /// The size of a movie or an image in pixels.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<[u32; 2]>,
    /// Whether a movie carries sound.
    pub sound: bool,
}

/// What is brought in and where it was let go.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Drop {
    /// A path from the opened folder, as the list gives it.
    pub source: String,
    /// The composition whose index takes the rows. The scope the editor shows
    /// where left out.
    #[serde(default)]
    pub scope: Option<String>,
    /// A frame on the clock of that index.
    pub frame: u32,
    /// The track it was let go over. Without one it was let go over the picture.
    #[serde(default)]
    pub track: Option<String>,
    /// How a shot meets the shots on V1: `insert` where left out.
    #[serde(default)]
    pub edit: Option<PictureEdit>,
    /// Where in the picture the middle of a new layer goes.
    #[serde(default)]
    pub point: Option<[f64; 2]>,
    /// A length in frames, no longer than the source.
    #[serde(default)]
    pub length: Option<u32>,
}

/// A row a drop adds, as it lands.
#[derive(Clone, Debug, Serialize)]
pub struct LandedRow {
    pub occurrence: String,
    pub track: String,
    pub start: u32,
    pub end: u32,
}

/// What a drop would do, before it is installed.
#[derive(Debug, Serialize)]
pub struct Landing {
    pub rows: Vec<LandedRow>,
    /// The artwork file the drop writes for a picture that is not placed by a
    /// row, by its path from the opened folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub creates: Option<String>,
    #[serde(skip)]
    draft: Draft,
    #[serde(skip)]
    renamed: Vec<(String, String)>,
    #[serde(skip)]
    select: Target,
}

/// A file's measurements, kept while the file stays as it was.
#[derive(Clone, Copy)]
pub(super) struct Measured {
    bytes: u64,
    modified: Option<SystemTime>,
    probe: Option<Probe>,
    /// The frames a decode supplies: of the picture, and of the sound.
    picture: Option<u32>,
    sound: Option<u32>,
}

pub(super) type MediaCache = HashMap<PathBuf, Measured>;

/// The index a drop writes its rows in.
struct Site {
    file: PathBuf,
    /// The use it was reached through. Empty for the opened index.
    holder: String,
    uses: Vec<String>,
}

enum Source {
    Composition {
        length: u32,
    },
    Artwork {
        shot: bool,
    },
    Movie {
        size: [u32; 2],
        frames: u32,
        sound: Option<u32>,
    },
    Image {
        size: [u32; 2],
    },
    Sound {
        frames: u32,
    },
}

fn refused(message: impl Into<String>) -> EditorError {
    EditorError::new("unsupportedMedia", message)
}

fn failed(error: anyhow::Error) -> EditorError {
    EditorError::operation(error)
}

/// A name a row can write without an extension, made from a file's name.
fn plain_name(stem: &str) -> String {
    let mut name = String::new();
    for c in stem.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            name.push(c);
        } else if !name.ends_with('-') {
            name.push('-');
        }
    }
    let name = name.trim_matches('-');
    if name.is_empty() {
        "clip".into()
    } else {
        name.into()
    }
}

/// Whether two files hold the same bytes, read a piece at a time.
fn same_bytes(a: &Path, b: &Path) -> bool {
    use std::io::Read;
    let length = |path: &Path| fs::metadata(path).ok().map(|file| file.len());
    if length(a).is_none() || length(a) != length(b) {
        return false;
    }
    let (Ok(mut a), Ok(mut b)) = (fs::File::open(a), fs::File::open(b)) else {
        return false;
    };
    let (mut left, mut right) = (vec![0; 1 << 20], vec![0; 1 << 20]);
    loop {
        let Ok(read) = a.read(&mut left) else {
            return false;
        };
        if read == 0 {
            return true;
        }
        if b.read_exact(&mut right[..read]).is_err() || left[..read] != right[..read] {
            return false;
        }
    }
}

fn attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('"', "&quot;")
}

impl EditorSession {
    fn root(&self) -> &Path {
        self.path.parent().expect("an index has a folder")
    }

    fn measured(&mut self, path: &Path) -> Measured {
        let file = fs::metadata(path).ok();
        let bytes = file.as_ref().map_or(0, fs::Metadata::len);
        let modified = file.and_then(|file| file.modified().ok());
        let fps = self.project().fps;
        *self
            .media_cache
            .entry(path.to_owned())
            .and_modify(|known| {
                if known.bytes != bytes || known.modified != modified {
                    *known = Measured {
                        bytes,
                        modified,
                        probe: probe::probe(path, fps).ok().flatten(),
                        picture: None,
                        sound: None,
                    };
                }
            })
            .or_insert_with(|| Measured {
                bytes,
                modified,
                probe: probe::probe(path, fps).ok().flatten(),
                picture: None,
                sound: None,
            })
    }

    /// The compositions, the artwork and the media under the opened folder.
    pub(super) fn list_media(&mut self) -> Result<Vec<MediaItem>, EditorError> {
        let root = self.root().to_owned();
        let (fps, size) = (self.project().fps, self.project().size);
        let mut items = Vec::new();
        let mut folders = vec![(root.clone(), 0)];
        let mut seen = 0;
        while let Some((folder, depth)) = folders.pop() {
            let Ok(entries) = fs::read_dir(&folder) else {
                continue;
            };
            for path in entries.filter_map(|entry| Some(entry.ok()?.path())) {
                seen += 1;
                if seen > ENTRIES {
                    break;
                }
                let Some(source) = path.strip_prefix(&root).ok().and_then(Path::to_str) else {
                    continue;
                };
                let source = source.replace(std::path::MAIN_SEPARATOR, "/");
                let name = leaf_name(&source).to_owned();
                if name.starts_with('.') {
                    continue;
                }
                let plain = |part: &str| {
                    !part.is_empty()
                        && part
                            .bytes()
                            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
                };
                if path.is_dir() {
                    if depth < DEPTH {
                        folders.push((path.clone(), depth + 1));
                    }
                    // A composition of another rate or size is another film.
                    let index = self.text(&path.join(INDEX));
                    let extent = index.and_then(|bytes| index_extent(&bytes).ok());
                    if let Some((rate, frame, length)) = extent
                        && rate == fps
                        && frame == size
                        && source.split('/').all(plain)
                    {
                        items.push(MediaItem {
                            source,
                            name,
                            kind: MediaKind::Composition,
                            frames: Some(length),
                            size: None,
                            sound: false,
                        });
                    }
                } else if let Some(stem) = source.strip_suffix(".xml") {
                    if stem.split('/').all(plain) {
                        items.push(MediaItem {
                            source: stem.to_owned(),
                            name: leaf_name(stem).to_owned(),
                            kind: MediaKind::Artwork,
                            frames: None,
                            size: None,
                            sound: false,
                        });
                    }
                } else if probe::recognized(&path)
                    && let Some(found) = self.measured(&path).probe
                {
                    items.push(MediaItem {
                        source,
                        name,
                        kind: match found.holds {
                            Holds::Movie => MediaKind::Movie,
                            Holds::Image => MediaKind::Image,
                            Holds::Sound => MediaKind::Sound,
                        },
                        frames: found.frames,
                        size: found.size,
                        sound: found.holds == Holds::Movie && found.sound,
                    });
                }
            }
        }
        items.sort_by(|a, b| a.source.cmp(&b.source));
        Ok(items)
    }

    /// The working text of a file of the film, or what is on disk.
    fn text(&self, file: &Path) -> Option<Arc<[u8]>> {
        match self.working.get(file) {
            Some(bytes) => Some(Arc::clone(bytes)),
            None => fs::read(file).ok().map(Into::into),
        }
    }

    fn drop_site(&self, scope: Option<&str>) -> Result<Site, EditorError> {
        let scope = scope.unwrap_or(&self.scope);
        if scope == ROOT {
            return Ok(Site {
                file: self.path.clone(),
                holder: String::new(),
                uses: vec![String::new()],
            });
        }
        let document = &self.viewer.snapshot.document;
        let Some(key) = self.composition_of(scope) else {
            return Err(EditorError::new(
                "invalidTarget",
                "media is placed in the film or in a composition it uses",
            ));
        };
        let file = document
            .composition_index(key)
            .expect("a placed composition has an index");
        Ok(Site {
            file: file.to_owned(),
            holder: scope.to_owned(),
            uses: self
                .inspection()
                .uses(key)
                .iter()
                .map(|use_| use_.path.clone())
                .collect(),
        })
    }

    /// What `source` names under the opened folder, measured as a drop needs it.
    fn drop_source(&mut self, source: &str, file: &Path) -> Result<Source, EditorError> {
        let (fps, film) = (self.project().fps, self.project().size);
        if is_media(source) {
            if !file.is_file() {
                return Err(EditorError::new(
                    "invalidTarget",
                    format!("no file at {source}"),
                ));
            }
            let mut known = self.measured(file);
            let Some(found) = known.probe else {
                return Err(refused(format!(
                    "{source} is not a movie, an image or a sound the engine reads"
                )));
            };
            let size = found.size.unwrap_or(film);
            if found.holds == Holds::Movie && known.picture.is_none() {
                known.picture = Some(probe::movie_frames(file, size, fps).map_err(failed)?);
            }
            if (found.holds == Holds::Sound || found.sound) && known.sound.is_none() {
                known.sound = Some(probe::sound_frames(file, fps).map_err(failed)?);
            }
            self.media_cache.insert(file.to_owned(), known);
            let whole = |frames: Option<u32>| match frames {
                Some(frames @ 1..) => Ok(frames),
                _ => Err(refused(format!("{source} is shorter than one frame"))),
            };
            return Ok(match found.holds {
                Holds::Image => Source::Image { size },
                Holds::Sound => Source::Sound {
                    frames: whole(known.sound)?,
                },
                Holds::Movie => Source::Movie {
                    size,
                    frames: whole(known.picture)?,
                    sound: known.sound.filter(|&frames| frames > 0),
                },
            });
        }
        if let Some(index) = self.text(&file.join(INDEX)) {
            let (rate, size, length) = index_extent(&index).map_err(failed)?;
            if rate != fps || size != film {
                return Err(refused(format!(
                    "{source} has another frame rate or size than the film"
                )));
            }
            return Ok(Source::Composition { length });
        }
        let mut artwork = file.as_os_str().to_owned();
        artwork.push(".xml");
        let key = self
            .root()
            .join(format!("{}.xml", relative(self.root(), file)));
        match self
            .working
            .get(&key)
            .cloned()
            .or_else(|| self.text(Path::new(&artwork)))
        {
            Some(bytes) => Ok(Source::Artwork {
                shot: project::artwork::is_shot(&bytes).map_err(failed)?,
            }),
            None => Err(EditorError::new(
                "invalidTarget",
                format!("nothing to place at {source}"),
            )),
        }
    }

    /// A name for a new artwork file beside an index that nothing there has.
    fn free_name(&self, folder: &Path, wanted: &str) -> (String, PathBuf) {
        let root = self.root();
        for count in 1.. {
            let name = if count == 1 {
                wanted.to_owned()
            } else {
                format!("{wanted}-{count}")
            };
            let base = normalize(&folder.join(&name));
            // The path the reader opens it at, which is the draft's key for it.
            let key = root.join(format!("{}.xml", relative(root, &base)));
            let on_disk = ["", ".xml", ".json"].iter().any(|extension| {
                let mut path = base.clone().into_os_string();
                path.push(extension);
                Path::new(&path).exists()
            });
            if !on_disk && !self.working.contains_key(&key) {
                return (name, key);
            }
        }
        unreachable!("some count is free")
    }

    /// Work out what a drop does: the rows it adds, the rows it moves and the
    /// artwork file it writes. Nothing is installed.
    pub(super) fn landing(&mut self, drop: &Drop) -> Result<Landing, EditorError> {
        let site = self.drop_site(drop.scope.as_deref())?;
        let (fps, film) = (self.project().fps, self.project().size);
        let file = normalize(&self.root().join(&drop.source));
        let folder = site
            .file
            .parent()
            .expect("an index has a folder")
            .to_owned();
        let source = self.drop_source(&drop.source, &file)?;
        let target = relative(&folder, &file);
        let asked = drop.track.as_deref().and_then(lane);
        if drop.track.is_some() && asked.is_none_or(|lane| lane == Lane::Camera) {
            return Err(EditorError::new(
                "invalidRequest",
                "a drop names V1, an overlay track or a sound track",
            ));
        }
        let above = || match asked {
            Some(Lane::Overlay(_)) => drop.track.clone().expect("an asked track"),
            _ => "V2".to_owned(),
        };
        let sound_track = || match asked {
            Some(Lane::Sound(_)) => drop.track.clone().expect("an asked track"),
            _ => "A1".to_owned(),
        };
        let on_v1 = asked == Some(Lane::Picture);
        let picture_track = || if on_v1 { "V1".to_owned() } else { above() };
        if drop.length == Some(0) {
            return Err(EditorError::new(
                "invalidRequest",
                "a placement lasts at least one frame",
            ));
        }
        let within = |frames: u32| drop.length.map_or(frames, |length| length.min(frames));
        let still = drop.length.unwrap_or_else(|| {
            let FrameRate(numerator, denominator) = fps;
            (STILL_SECONDS * numerator).div_ceil(denominator).max(1)
        });
        let row = |track: String, target: &str, length: u32| NewRow {
            track,
            target: target.to_owned(),
            length,
            inpoint: 0,
        };
        // A picture that a row cannot place yet becomes the one layer of an
        // artwork file of its own: an image, a movie above V1, and a movie of
        // another shape than the film.
        let mut created = None;
        let mut own = |session: &Self, tag: &str, size: [u32; 2], extra: String| {
            let stem = Path::new(leaf_name(&drop.source)).file_stem();
            let stem = stem.and_then(|stem| stem.to_str()).unwrap_or_default();
            let (name, key) = session.free_name(&folder, &plain_name(stem));
            let middle = drop
                .point
                .unwrap_or([f64::from(film[0]) / 2., f64::from(film[1]) / 2.]);
            let corner =
                [0, 1].map(|axis| written(middle[axis] - f64::from(size[axis]) / 2., 100.));
            let position = if corner == ["0", "0"] {
                String::new()
            } else {
                format!(" position=\"{} {}\"", corner[0], corner[1])
            };
            // A shot states what lies under its layers. An overlay shows the film.
            let ground = if on_v1 { " background=\"#000000\"" } else { "" };
            let text = format!(
                "<sequence{ground}>\n  <{tag} name=\"{}\" source=\"{}\"{extra}{position}/>\n</sequence>\n",
                attribute(stem),
                attribute(&target),
            );
            created = Some((key, name.clone(), text.into_bytes()));
            name
        };
        let mut rows = Vec::new();
        match source {
            Source::Sound { frames } => rows.push(row(sound_track(), &target, within(frames))),
            Source::Composition { length } => rows.push(row("V1".into(), &target, within(length))),
            Source::Artwork { shot: true } => rows.push(row("V1".into(), &target, still)),
            Source::Artwork { shot: false } => rows.push(row(above(), &target, still)),
            Source::Image { size } => {
                let name = own(self, "image", size, String::new());
                rows.push(row(picture_track(), &name, still));
            }
            Source::Movie {
                size,
                frames,
                sound,
            } => {
                let length = within(frames);
                // Let go over a sound track, a movie gives its sound alone.
                let heard_only = sound.is_some() && matches!(asked, Some(Lane::Sound(_)));
                if heard_only {
                } else if on_v1 && probe::same_shape(size, film) {
                    rows.push(row("V1".into(), &target, length));
                } else {
                    let extra = format!(
                        " start=\"0\" source-in=\"0\" duration=\"{length}\" size=\"{} {}\"",
                        size[0], size[1]
                    );
                    let name = own(self, "video", size, extra);
                    rows.push(row(picture_track(), &name, length));
                }
                if let Some(sound) = sound {
                    rows.push(row(sound_track(), &target, length.min(sound)));
                }
            }
        }
        let Some(index) = self.working.get(&site.file) else {
            return Err(EditorError::new(
                "operationFailed",
                "the index is not part of the edit",
            ));
        };
        let placed =
            place_rows(index, drop.frame, drop.edit.unwrap_or_default(), &rows).map_err(failed)?;
        let mut files = Drafts::clone(&self.working);
        files.insert(site.file.clone(), placed.bytes.into());
        let creates = created.map(|(key, name, text)| {
            files.insert(key, text.into());
            relative(self.root(), &normalize(&folder.join(name)))
        });
        let rows: Vec<LandedRow> = placed
            .rows
            .into_iter()
            .map(|(address, track, [start, end])| LandedRow {
                occurrence: under(&site.holder, &address),
                track,
                start,
                end,
            })
            .collect();
        let first = rows.first().expect("a drop adds a row").occurrence.clone();
        // Let go over the picture, a new layer is what the person goes on to move.
        let select = if creates.is_some() && drop.point.is_some() {
            Target::Layer {
                layer: LayerRef {
                    occurrence: first,
                    layers: vec![0],
                },
            }
        } else {
            Target::Placement { occurrence: first }
        };
        Ok(Landing {
            rows,
            creates,
            draft: Arc::new(files),
            renamed: site
                .uses
                .iter()
                .flat_map(|holder| {
                    placed
                        .renamed
                        .iter()
                        .map(move |(from, to)| (under(holder, from), under(holder, to)))
                })
                .collect(),
            select,
        })
    }

    /// Bring one thing into the film as one edit, and select what was added.
    pub(super) fn place_media(&mut self, drop: &Drop) -> Result<EditResult, EditorError> {
        let landing = self.landing(drop)?;
        let previous = Arc::clone(&self.working);
        let transition = self.install_move(Arc::clone(&landing.draft), &landing.renamed)?;
        self.undo.push(previous);
        self.redo.clear();
        if self.valid_target(&landing.select) {
            self.change_selection(vec![landing.select.clone()]);
        }
        let mut result = self.result(Some(transition));
        result.placed = Some(landing);
        Ok(result)
    }

    /// Make files from outside the film placeable, and give the path each is
    /// listed at. A file is copied beside the film, so the folder stays one
    /// unit, unless `link` is set: the row then names the file where it is. A
    /// file already under the opened folder is used in place.
    pub(super) fn import_media(
        &mut self,
        files: &[PathBuf],
        link: bool,
    ) -> Result<Vec<String>, EditorError> {
        let root = self.root().to_owned();
        let mut sources = Vec::with_capacity(files.len());
        for file in files {
            let invalid = |why: &str| {
                EditorError::new("invalidRequest", format!("{}: {why}", file.display()))
            };
            if !file.is_absolute() {
                return Err(invalid("an imported file is named by its full path"));
            }
            let from = file
                .canonicalize()
                .ok()
                .filter(|path| path.is_file())
                .ok_or_else(|| invalid("no such file"))?;
            if !probe::recognized(&from) {
                return Err(refused(format!(
                    "{} is not a movie, an image or a sound the engine reads",
                    file.display()
                )));
            }
            if from.starts_with(&root) || link {
                sources.push(relative(&root, &from));
                continue;
            }
            let name = from
                .file_name()
                .and_then(|name| name.to_str())
                .ok_or_else(|| invalid("its name is not text"))?
                .replace(|c: char| c == '"' || c.is_control(), "-");
            let folder = root.join(IMPORTS);
            fs::create_dir_all(&folder).map_err(|error| failed(error.into()))?;
            let (stem, extension) = name.rsplit_once('.').unwrap_or((&name, ""));
            let mut landed = None;
            for count in 1.. {
                let candidate = if count == 1 {
                    name.clone()
                } else {
                    format!("{stem}-{count}.{extension}")
                };
                let to = folder.join(&candidate);
                if !to.exists() {
                    // Copy beside it first, so a reader never sees half a file.
                    let partial = folder.join(format!(".{candidate}.importing"));
                    fs::copy(&from, &partial)
                        .and_then(|_| fs::rename(&partial, &to))
                        .map_err(|error| {
                            let _ = fs::remove_file(&partial);
                            failed(error.into())
                        })?;
                    landed = Some(to);
                    break;
                }
                // The same file brought in twice is one file.
                if same_bytes(&to, &from) {
                    landed = Some(to);
                    break;
                }
            }
            let landed = landed.expect("some count is free");
            sources.push(relative(&root, &landed));
        }
        Ok(sources)
    }

    /// A picture of one thing in the list at one of its frames, `width` pixels
    /// wide, for its poster and for skimming it. Nothing for a sound. The film
    /// is untouched: the picture comes from an index of its own that places
    /// the one thing, made in memory beside the working draft.
    pub fn media_picture(
        &mut self,
        source: &str,
        frame: u32,
        width: u32,
    ) -> Result<Option<MediaPicture>, EditorError> {
        if !(1..=PICTURE_WIDTH).contains(&width) {
            return Err(EditorError::new(
                "invalidRequest",
                format!("a media picture is 1 to {PICTURE_WIDTH} pixels wide"),
            ));
        }
        let known = self.media_preview.as_ref().is_some_and(|preview| {
            preview.source == source && Arc::ptr_eq(&preview.working, &self.working)
        });
        if !known {
            let Some((project, frames)) = self.preview_project(source)? else {
                return Ok(None);
            };
            let working = Arc::clone(&self.working);
            match &mut self.media_preview {
                // One engine serves every item, so skimming the list keeps one device.
                Some(preview) => {
                    // Forget the last item first, so a failure leaves nothing stale.
                    preview.source.clear();
                    preview.engine.replace_project(project).map_err(failed)?;
                    preview.source = source.to_owned();
                    preview.working = working;
                    preview.frames = frames;
                }
                None => {
                    self.media_preview = Some(MediaPreview {
                        source: source.to_owned(),
                        working,
                        engine: crate::Engine::new(project).map_err(failed)?,
                        frames,
                    });
                }
            }
        }
        let preview = self.media_preview.as_mut().expect("prepared above");
        let frame = frame.min(preview.frames - 1);
        let picture = preview.engine.render(frame).map_err(failed)?;
        let [w, h] = picture.size;
        let width = width.min(w);
        let height = ((u64::from(h) * u64::from(width) + u64::from(w) / 2) / u64::from(w)).max(1);
        let size = [
            width,
            u32::try_from(height).map_err(|error| failed(error.into()))?,
        ];
        let rgba = crate::preview::resample(picture, size).map_err(failed)?;
        Ok(Some(MediaPicture {
            size,
            rgba,
            frame,
            frames: preview.frames,
        }))
    }

    /// The project that shows one thing in the list, and how many frames it
    /// has. A movie and an image keep their own size. Nothing for a sound.
    fn preview_project(&mut self, source: &str) -> Result<Option<(Project, u32)>, EditorError> {
        let root = self.root().to_owned();
        let file = normalize(&root.join(source));
        let (fps, film) = (self.project().fps, self.project().size);
        let FrameRate(numerator, denominator) = fps;
        let still = (STILL_SECONDS * numerator).div_ceil(denominator).max(1);
        let mut drafts = Drafts::clone(&self.working);
        let mut artwork = |session: &Self, wanted: &str, text: String| {
            let (name, key) = session.free_name(&root, wanted);
            drafts.insert(key, text.into_bytes().into());
            name
        };
        let (size, rows, frames) = match self.drop_source(source, &file)? {
            Source::Sound { .. } => return Ok(None),
            Source::Composition { length } => (film, format!("[0,{length}) V1 {source}\n"), length),
            Source::Artwork { shot: true } => (film, format!("[0,{still}) V1 {source}\n"), still),
            // An overlay is seen over a checkerboard, the usual sign that a
            // picture is clear there, so light and dark artwork both show.
            Source::Artwork { shot: false } => {
                let ground = artwork(self, "ground", checkerboard(film));
                (
                    film,
                    format!("[0,{still}) V1 {ground}\n[0,{still}) V2 {source}\n"),
                    still,
                )
            }
            Source::Movie { size, frames, .. } => (
                size,
                format!("[0,{frames}) V1 {}\n", project::written(source)),
                frames,
            ),
            Source::Image { size } => {
                let text = format!(
                    "<sequence background=\"#000000\">\n  <image name=\"picture\" source=\"{}\"/>\n</sequence>\n",
                    attribute(source)
                );
                let name = artwork(self, "picture", text);
                (size, format!("[0,1) V1 {name}\n"), 1)
            }
        };
        let header = format!(
            "composition fps {numerator}/{denominator} size {}x{}\n",
            size[0], size[1]
        );
        drafts.insert(self.path.clone(), (header + &rows).into_bytes().into());
        let document = project::AuthoringDocument::load_observed(
            &self.path,
            None,
            Some(&drafts),
            &mut |_, _| {},
        )
        .map_err(failed)?;
        Ok(Some((document.project, frames)))
    }
}

/// Artwork of grey squares, sixteen across, for an overlay to be seen over.
fn checkerboard([width, height]: [u32; 2]) -> String {
    const DARK: &str = "#4a4a4a";
    const LIGHT: &str = "#6a6a6a";
    let cell = width.div_ceil(16).max(1);
    let mut text = format!("<sequence background=\"{DARK}\">\n");
    for row in 0..height.div_ceil(cell) {
        for column in (row % 2..width.div_ceil(cell)).step_by(2) {
            text += &format!(
                "  <rect position=\"{} {}\" width=\"{cell}\" height=\"{cell}\" fill=\"{LIGHT}\"/>\n",
                column * cell,
                row * cell
            );
        }
    }
    text + "</sequence>\n"
}

/// The widest picture of a media item the list asks for.
const PICTURE_WIDTH: u32 = 1024;

/// A picture of a media item, in RGBA rows.
pub struct MediaPicture {
    pub size: [u32; 2],
    pub rgba: Vec<u8>,
    /// The frame shown, held to the item's last.
    pub frame: u32,
    pub frames: u32,
}

/// The engine that drew the last media picture, kept while the item and the
/// draft stay the same.
pub(super) struct MediaPreview {
    source: String,
    working: Draft,
    engine: crate::Engine,
    frames: u32,
}
