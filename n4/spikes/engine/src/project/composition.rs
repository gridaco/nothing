//! Read a film as a tree of compositions (RFC 0011). A composition is a folder
//! with an index. Its rows place artwork, media and other compositions on a
//! clock of its own, each by a path relative to the index. The film is the
//! composition that was opened.
use super::rows::{
    Lane, OverlayDetail, composition_header, detail, lane, leaf_name, lines, placement,
    read_detail, take_track_directives,
};
use super::{
    AuthoringDocument, Background, CompositionFile, Detail, DetailFile, Drafts, GraphicsPlacement,
    Project, Shot,
};
use crate::camera::CameraCut;
use crate::export::{AudioClip, sample_boundary};
use crate::inspect::{Layout, Placement as InspectedPlacement};
use crate::project_watch::InputOwner;
use anyhow::{Context, Result, bail, ensure};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Component, Path, PathBuf},
};

/// The fixed name of a composition's index file.
pub(crate) const INDEX: &str = "composition.n4";

enum Target {
    Composition(usize),
    /// A file beside some index, by its path under the opened folder without extension.
    Leaf(String),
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
    /// Camera cuts in the frames of this placement.
    cuts: Vec<CameraCut>,
    target: Target,
}

struct Index {
    file: PathBuf,
    /// Its folder as written from the opened folder. Empty for the opened one.
    key: String,
    /// The overlay and sound tracks this index switches off.
    off: BTreeSet<String>,
    rows: Vec<Row>,
    /// The extent of its rows on every track. Where no V1 row plays, the picture is black.
    length: u32,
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
    project: Project,
    indexes: Vec<Index>,
    loaded: HashMap<PathBuf, usize>,
    /// The compositions being read, outermost first, to name a cycle.
    open: Vec<PathBuf>,
}

impl Reader<'_> {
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
                disk = fs::read(file).context("read the index")?;
                &disk
            }
        };
        let mut code = lines(std::str::from_utf8(bytes)?).peekable();
        let first = code.next().context("the index is empty")?;
        let settings =
            composition_header(first.code).with_context(|| format!("line {}", first.number))?;
        ensure!(
            settings.fps == self.project.fps && settings.size == self.project.size,
            "line {}: a placed composition must have the frame rate and size of the film that places it",
            first.number
        );
        let off: BTreeSet<String> = take_track_directives(&mut code)?
            .into_iter()
            .filter(|(_, _, enabled)| !enabled)
            .map(|(_, track, _)| track.to_owned())
            .collect();
        let mut rows: Vec<Row> = Vec::new();
        // Where the last row on each track ends. One track holds one thing at a time.
        let mut ends: HashMap<String, u32> = HashMap::new();
        let (mut length, mut previous_start) = (0, 0);
        for line in code {
            let number = line.number;
            let row = placement(number, line.code).with_context(|| format!("line {number}"))?;
            if row.track == "CAM" {
                let shot = rows
                    .last_mut()
                    .filter(|shot| row.depth == 1 && shot.track == "V1");
                let shot = shot.with_context(|| {
                    format!("line {number}: a camera cut is indented under its V1 row")
                })?;
                ensure!(
                    row.inpoint == 0,
                    "line {number}: a camera cut does not take an in-point"
                );
                shot.cuts.push(CameraCut {
                    start: row.start,
                    end: row.end,
                    camera: row.name.to_owned(),
                });
                continue;
            }
            ensure!(
                row.depth == 0,
                "line {number}: nest an edit by placing a composition folder, not by indenting rows"
            );
            ensure!(
                row.start >= previous_start,
                "line {number}: expected time-first placement order"
            );
            previous_start = row.start;
            let Some(kind) = lane(row.track) else {
                bail!(
                    "line {number}: unsupported track {}; expected V1, an overlay track from V2 up, or a sound track from A1 up",
                    row.track
                );
            };
            let end = ends.entry(row.track.to_owned()).or_insert(0);
            ensure!(
                row.start >= *end,
                "line {number}: overlapping {} placements",
                row.track
            );
            *end = row.end;
            length = length.max(row.end);
            let base = normalize(&dir.join(row.name));
            let target = if row.media {
                (self.observe)(&base);
                ensure!(
                    base.is_file(),
                    "line {number}: no media file at {}",
                    base.display()
                );
                ensure!(
                    matches!(kind, Lane::Picture | Lane::Sound(_)),
                    "line {number}: {} is a media file on {}; a row places a movie on V1 and a sound on a sound track, and an overlay holds one as a layer of its artwork",
                    row.name,
                    row.track
                );
                Target::Media(relative(&self.root, &base))
            } else {
                self.artwork_or_composition(&base, &row, kind)?
            };
            rows.push(Row {
                line: number,
                start: row.start,
                end: row.end,
                track: row.track.to_owned(),
                lane: kind,
                name: leaf_name(row.name).to_owned(),
                inpoint: row.inpoint,
                cuts: vec![],
                target,
            });
        }
        ensure!(length > 0, "a composition needs at least one row");
        Ok(Index {
            file: file.to_path_buf(),
            key: relative(&self.root, dir),
            off,
            rows,
            length,
        })
    }

    /// What a row without an extension places: the composition in a folder of
    /// that name, or the artwork file beside the index.
    fn artwork_or_composition(
        &mut self,
        base: &Path,
        row: &super::rows::Placement,
        kind: Lane,
    ) -> Result<Target> {
        let number = row.line;
        let drafts = self.drafts;
        let nested = base.join(INDEX);
        (self.observe)(&nested);
        // A file the working edit has created is not on disk until it is saved.
        let key = relative(&self.root, base);
        let drafted = |extension: &str| {
            drafts.is_some_and(|drafts| {
                drafts.contains_key(&self.root.join(format!("{key}.{extension}")))
            })
        };
        let drafted = ["xml", "json"].map(drafted);
        let file = ["xml", "json"]
            .map(|extension| {
                let mut path = base.to_path_buf().into_os_string();
                path.push(format!(".{extension}"));
                PathBuf::from(path)
            })
            .into_iter()
            .zip(drafted)
            .inspect(|(path, _)| (self.observe)(path))
            .find(|(path, drafted)| *drafted || path.is_file())
            .map(|(path, _)| path);
        let target = if nested.is_file() {
            // One name is one thing. A folder and a file would give two definitions one key.
            if let Some(file) = file {
                bail!(
                    "line {number}: {} names both the composition {} and the file {}",
                    row.name,
                    nested.display(),
                    file.display()
                );
            }
            ensure!(
                kind == Lane::Picture,
                "line {number}: a composition is placed on V1; {} is on {}",
                row.name,
                row.track
            );
            let child = self.load(base).with_context(|| format!("line {number}"))?;
            // Checked here, so a use that some outer window hides is checked too.
            let length = self.indexes[child].length;
            let shown_to = row.inpoint.checked_add(row.end - row.start);
            ensure!(
                shown_to.is_some_and(|end| end <= length),
                "line {number}: shows frames {} to {} of a composition that is {length} long",
                row.inpoint,
                u64::from(row.inpoint) + u64::from(row.end - row.start)
            );
            Target::Composition(child)
        } else {
            ensure!(
                file.is_some(),
                "line {number}: nothing to place at {}: expected {INDEX} in that folder, or a .xml or .json file",
                base.display()
            );
            Target::Leaf(relative(&self.root, base))
        };
        Ok(target)
    }
}

/// Turns the tree of indexes into the flat film the engine renders.
struct Film<'a> {
    root: &'a Path,
    indexes: &'a [Index],
    candidate: Option<(&'a str, &'a [u8])>,
    /// Unsaved text of details, which replaces their files on disk.
    drafts: Option<&'a Drafts>,
    observe: &'a mut dyn FnMut(&Path),
    project: Project,
    details: BTreeMap<String, DetailFile>,
    /// The media files that rows name directly.
    media: BTreeSet<String>,
}

impl Film<'_> {
    /// Read a leaf once and check that every use puts it on the same kind of track.
    fn leaf(&mut self, key: &str, kind: Detail) -> Result<&DetailFile> {
        if !self.details.contains_key(key) {
            let file = read_detail(
                self.root,
                Path::new(key),
                key,
                kind,
                self.candidate,
                self.drafts,
                self.observe,
            )?;
            self.details.insert(key.to_owned(), file);
        } else {
            let known = &self.details[key].kind;
            ensure!(
                std::mem::discriminant(known) == std::mem::discriminant(&kind),
                "{key} is placed on two kinds of track"
            );
        }
        Ok(&self.details[key])
    }

    /// Read the file of a row that no use shows. It is still part of its
    /// composition: a broken file is reported, and the file can be listed and edited.
    fn hidden(&mut self, composition: &Index, row: &Row, key: &str) -> Result<()> {
        let located = || format!("{} line {}", composition.file.display(), row.line);
        let length = u64::from(row.end - row.start);
        let kind = match row.lane {
            Lane::Sound(_) => Detail::Audio,
            _ => Detail::Hidden,
        };
        let file = read_detail(
            self.root,
            Path::new(key),
            key,
            kind,
            self.candidate,
            self.drafts,
            self.observe,
        )?;
        match row.lane {
            Lane::Picture => {
                let fields = [("duration", length), ("inpoint", u64::from(row.inpoint))];
                let mut shot: Shot = detail(Some(&file), &fields).with_context(located)?;
                ensure!(
                    shot.camera_cuts.is_empty(),
                    "{}: camera cuts belong to the placement",
                    located()
                );
                shot.camera_cuts.clone_from(&row.cuts);
                shot.validate_cameras()
                    .with_context(|| format!("{}: {}", located(), row.name))?;
            }
            Lane::Overlay(_) => {
                detail::<OverlayDetail>(Some(&file), &[]).with_context(located)?;
            }
            Lane::Sound(_) | Lane::Camera => {
                let samples = sample_boundary(self.project.fps, row.end - row.start)?;
                let fields = [("start_sample", 0), ("samples", samples)];
                detail::<AudioClip>(Some(&file), &fields).with_context(located)?;
            }
        }
        self.details.insert(key.to_owned(), file);
        Ok(())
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

    /// Paths inside a leaf are written from its own folder.
    fn anchor(&self, key: &str) -> Option<PathBuf> {
        let folder = normalize(&self.root.join(key)).parent()?.to_path_buf();
        (folder != self.root).then_some(folder)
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
            match (&row.target, row.lane) {
                (Target::Composition(child), _) => {
                    let inner = &indexes[*child];
                    // The row's own window fits its composition, and this is a part of it.
                    let window = [inpoint, inpoint + length];
                    shown.definition = Some(inner.key.clone());
                    shown.children = self.place(*child, window, at, &shown.path)?;
                }
                (Target::Media(key), Lane::Picture) => {
                    ensure!(
                        row.cuts.is_empty(),
                        "{}: a camera cut needs artwork with cameras, and {} is a movie",
                        located(),
                        row.name
                    );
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
                        enabled,
                    });
                }
                (Target::Leaf(key), Lane::Picture) => {
                    let anchor = self.anchor(key);
                    let file = self.leaf(key, Detail::Shot(self.project.shots.len()))?;
                    let fields = [
                        ("duration", u64::from(length)),
                        ("inpoint", u64::from(inpoint)),
                    ];
                    let mut shot: Shot = detail(Some(file), &fields).with_context(located)?;
                    ensure!(
                        shot.camera_cuts.is_empty(),
                        "{}: camera cuts belong to the placement",
                        located()
                    );
                    // Cuts are written for the whole row. Keep what this use shows of them.
                    shot.camera_cuts = row
                        .cuts
                        .iter()
                        .filter(|cut| cut.end > cut_from_head && cut.start < cut_from_head + length)
                        .map(|cut| CameraCut {
                            start: cut.start.max(cut_from_head) - cut_from_head,
                            end: cut.end.min(cut_from_head + length) - cut_from_head,
                            camera: cut.camera.clone(),
                        })
                        .collect();
                    if !row.cuts.is_empty() && cut_from_head == 0 && length == row.end - row.start {
                        shot.camera_cuts.clone_from(&row.cuts);
                    }
                    shot.validate_cameras()
                        .with_context(|| format!("{}: {}", located(), row.name))?;
                    if let Some(folder) = anchor {
                        if let Some(source) = &mut shot.source {
                            *source = normalize(&folder.join(&*source));
                        }
                        crate::graphics::resolve(&mut shot.graphics, &mut |path| {
                            *path = normalize(&folder.join(&*path))
                        });
                    }
                    shown.definition = Some(key.clone());
                    shown.owner = Some(InputOwner::Shot(self.project.shots.len()));
                    // A cut row keeps the address its index gives it. Its film
                    // frames are the part of it this use shows.
                    let shown_to = cut_from_head + length;
                    for cut in &row.cuts {
                        if cut.end <= cut_from_head || cut.start >= shown_to {
                            continue;
                        }
                        let span = [cut.start, cut.end];
                        let mut listed = InspectedPlacement::new(
                            &shown.path,
                            0,
                            &cut.camera,
                            "CAM",
                            span,
                            None,
                        )?;
                        listed.project = [
                            at + cut.start.max(cut_from_head) - cut_from_head,
                            at + cut.end.min(shown_to) - cut_from_head,
                        ];
                        shown.children.push(listed);
                    }
                    self.project.shots.push(shot);
                }
                (Target::Leaf(key), Lane::Overlay(number)) => {
                    let anchor = self.anchor(key);
                    let file = self.leaf(key, Detail::Overlay)?;
                    let mut artwork: OverlayDetail =
                        detail(Some(file), &[]).with_context(located)?;
                    if let Some(folder) = anchor {
                        crate::graphics::resolve(&mut artwork.graphics, &mut |path| {
                            *path = normalize(&folder.join(&*path))
                        });
                    }
                    let enabled = !composition.off.contains(&row.track);
                    shown.definition = Some(key.clone());
                    shown.enabled = enabled;
                    overlays.push((
                        number,
                        placements.len(),
                        GraphicsPlacement {
                            detail: key.clone(),
                            start: at,
                            duration: length,
                            inpoint,
                            enabled,
                            graphics: artwork.graphics,
                        },
                    ));
                }
                (Target::Leaf(key), _) => {
                    let anchor = self.anchor(key);
                    let fps = self.project.fps;
                    let from = sample_boundary(fps, at)?;
                    let to = sample_boundary(fps, at + length)?;
                    let file = self.leaf(key, Detail::Audio)?;
                    let fields = [("start_sample", from), ("samples", to - from)];
                    let mut clip: AudioClip = detail(Some(file), &fields).with_context(located)?;
                    // The detail says where its source begins. The row reads on from there.
                    clip.source_in_sample = clip
                        .source_in_sample
                        .checked_add(sample_boundary(fps, inpoint)?)
                        .context("audio in-point overflow")?;
                    if let Some(folder) = anchor {
                        clip.source = normalize(&folder.join(&clip.source));
                    }
                    // A sound on a track that is off keeps its place and is left out of the mix.
                    clip.enabled = !composition.off.contains(&row.track);
                    shown.enabled = clip.enabled;
                    shown.definition = Some(key.clone());
                    shown.owner = Some(InputOwner::Audio(self.project.audio.len()));
                    self.project.audio.push(clip);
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
pub(super) fn read(
    directory: &Path,
    draft: &[u8],
    drafts: Option<&Drafts>,
    candidate: Option<(&str, &[u8])>,
    observe: &mut dyn FnMut(&Path),
) -> Result<AuthoringDocument> {
    let root = normalize(directory);
    let first = lines(std::str::from_utf8(draft)?)
        .next()
        .context("the index is empty")?;
    let project =
        composition_header(first.code).with_context(|| format!("line {}", first.number))?;
    let mut reader = Reader {
        root: root.clone(),
        draft: Some(draft),
        drafts,
        observe,
        project,
        indexes: Vec::new(),
        loaded: HashMap::new(),
        open: Vec::new(),
    };
    let opened = reader.load(&root)?;
    let Reader {
        project,
        indexes,
        observe,
        ..
    } = reader;
    let mut film = Film {
        root: &root,
        indexes: &indexes,
        candidate,
        drafts,
        observe,
        project,
        details: BTreeMap::new(),
        media: BTreeSet::new(),
    };
    let placements = film.place(opened, [0, indexes[opened].length], 0, "")?;
    for composition in &indexes {
        for row in &composition.rows {
            match &row.target {
                Target::Leaf(key) if !film.details.contains_key(key) => {
                    film.hidden(composition, row, key)?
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
    let name = root
        .file_name()
        .map_or_else(|| "film".into(), |name| name.to_string_lossy().into_owned());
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
                Target::Leaf(key) | Target::Media(key) => key.clone(),
            };
            let span = [row.start, row.end];
            let mut listed =
                InspectedPlacement::new("", 0, &row.name, &row.track, span, Some(definition))?;
            listed.inpoint = row.inpoint;
            listed.enabled = !index.off.contains(&row.track);
            listed.set_cuts(&row.cuts)?;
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
            },
        );
    }
    Ok(AuthoringDocument {
        project: film.project,
        details: film.details,
        media: film.media,
        compositions,
        layout: Layout::Film {
            name,
            placements,
            off: indexes[opened].off.clone(),
        },
    })
}
