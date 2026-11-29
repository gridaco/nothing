//! The rows of a composition index: their grammar, the leaf files they place,
//! and the edits that rewrite a row and keep the rest of the text.
use super::{Detail, DetailFile, FrameRate, Project, Title};
use crate::inspect::Placement as InspectedPlacement;
use anyhow::{Context, Result, bail, ensure};
use std::{borrow::Cow, collections::HashMap, fs, path::Path};

/// A row names what it places by a path relative to its index: `survey`,
/// `../shared/logo`. Each segment is a plain name or `..`. A name whose last
/// segment has an extension is a media file, named as it is on disk:
/// `assets/pings.wav`. Returns whether it is one.
fn reference(value: &str) -> Result<bool> {
    let media = is_media(value);
    if media {
        // A slip such as `intro.xml` must not turn artwork into footage.
        let extension = leaf_name(value).rsplit('.').next().unwrap_or_default();
        ensure!(
            !["xml", "json", "n4"].contains(&extension.to_ascii_lowercase().as_str()),
            "invalid name {value:?}; artwork, a detail and a composition are named without an extension"
        );
        ensure!(
            value.split('/').all(|part| part == ".." || file_name(part)),
            "invalid media path {value:?}; name the file as it is on disk, relative to this index"
        );
    } else {
        ensure!(
            !value.is_empty()
                && value
                    .split('/')
                    .all(|part| part == ".." || id(part).is_ok()),
            "invalid name {value:?}; use letters, digits, '-' or '_', with '/' and '..' for a path"
        );
    }
    Ok(media)
}

/// Whether a reference names a media file: its last segment has an extension.
pub fn is_media(reference: &str) -> bool {
    let name = leaf_name(reference);
    name != ".." && name.contains('.')
}

/// One segment of a media path.
fn file_name(part: &str) -> bool {
    !part.is_empty() && part != "." && !part.chars().any(|c| c == '"' || c.is_control())
}

/// A reference as a row writes it: in double quotes where it holds a space or a `#`.
pub fn written(reference: &str) -> String {
    if reference.contains(|c: char| c.is_whitespace() || c == '#') {
        format!("\"{reference}\"")
    } else {
        reference.to_owned()
    }
}

/// The part of a line before its comment. A `#` inside double quotes belongs to a name.
fn code_of(raw: &str) -> &str {
    let mut quoted = false;
    for (at, c) in raw.char_indices() {
        match c {
            '"' => quoted = !quoted,
            '#' if !quoted => return &raw[..at],
            _ => {}
        }
    }
    raw
}

/// The byte ranges of the words of a line. A word in double quotes may hold spaces.
fn words_of(code: &str) -> Vec<std::ops::Range<usize>> {
    let mut words = Vec::new();
    let (mut start, mut quoted) = (None, false);
    for (at, c) in code.char_indices().chain([(code.len(), ' ')]) {
        // The end of the line closes a quote that was left open, so the word is reported.
        quoted = (quoted ^ (c == '"')) && at < code.len();
        match (start, c.is_ascii_whitespace() && !quoted) {
            (None, false) => start = Some(at),
            (Some(from), true) => {
                words.push(from..at);
                start = None;
            }
            _ => {}
        }
    }
    words
}

/// The name a placement goes by in an address: the last segment of its reference.
pub fn leaf_name(reference: &str) -> &str {
    reference.rsplit('/').next().unwrap_or(reference)
}

/// One segment of a reference.
fn id(value: &str) -> Result<()> {
    ensure!(
        !value.is_empty()
            && value
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')),
        "invalid name {value:?}; use letters, digits, '-' or '_'"
    );
    Ok(())
}

/// What a track carries. `V1` is the base picture. `V2` and up are overlays,
/// painted in the order of their numbers. `A1` and up are sound, mixed together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Picture,
    Overlay(u32),
    Sound(u32),
    Camera,
}

/// The kind of a track name, or nothing for a name the format does not have.
pub fn lane(track: &str) -> Option<Lane> {
    match track {
        "V1" => return Some(Lane::Picture),
        "CAM" => return Some(Lane::Camera),
        _ => {}
    }
    let number = track.get(1..)?;
    // One spelling for each track: no sign, no leading zero.
    if number.starts_with('0') || !number.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    match (track.as_bytes()[0], number.parse().ok()?) {
        (b'V', number @ 2..) => Some(Lane::Overlay(number)),
        (b'A', number @ 1..) => Some(Lane::Sound(number)),
        _ => None,
    }
}

impl Lane {
    /// An overlay or a sound: a placement that slides and trims on its own.
    pub fn is_free(self) -> bool {
        matches!(self, Self::Overlay(_) | Self::Sound(_))
    }
}

pub(super) fn pair(value: &str, separator: char) -> Result<(u32, u32)> {
    let (a, b) = value
        .split_once(separator)
        .context("expected a pair of integers")?;
    Ok((a.parse()?, b.parse()?))
}

/// The first line of a composition index: `composition fps 24/1 size 960x540`.
pub(super) fn composition_header(line: &str) -> Result<Project> {
    let words: Vec<_> = line.split_ascii_whitespace().collect();
    let ["composition", "fps", fps, "size", size] = words.as_slice() else {
        bail!("expected 'composition fps <numerator>/<denominator> size <width>x<height>'");
    };
    let (numerator, denominator) = pair(fps, '/')?;
    let (width, height) = pair(size, 'x')?;
    Ok(Project {
        fps: FrameRate(numerator, denominator),
        size: [width, height],
        shots: vec![],
        overlays: vec![],
        title: Title::default(),
        audio: vec![],
        graphics: vec![],
        exposure: None,
    })
}

#[derive(Clone, Copy)]
pub(super) struct IndexLine<'a> {
    pub(super) number: usize,
    offset: usize,
    raw: &'a str,
    pub(super) code: &'a str,
}

pub(super) fn lines(source: &str) -> impl Iterator<Item = IndexLine<'_>> {
    source
        .split_inclusive('\n')
        .enumerate()
        .scan(0, |offset, (index, raw)| {
            let line = IndexLine {
                number: index + 1,
                offset: *offset,
                raw,
                code: code_of(raw).trim_end(),
            };
            *offset += raw.len();
            Some(line)
        })
        .filter(|line| !line.code.is_empty())
}

/// The `track <name> on|off` lines after the header. Each switches one overlay
/// or sound track of this composition. A track without a line is on.
pub(super) fn take_track_directives<'a>(
    lines: &mut std::iter::Peekable<impl Iterator<Item = IndexLine<'a>>>,
) -> Result<Vec<(IndexLine<'a>, &'a str, bool)>> {
    let mut directives: Vec<(IndexLine<'a>, &'a str, bool)> = Vec::new();
    while let Some(line) =
        lines.next_if(|line| line.code.split_ascii_whitespace().next() == Some("track"))
    {
        let words: Vec<_> = line.code.split_ascii_whitespace().collect();
        let (track, enabled) = match words.as_slice() {
            ["track", track, "on"] if line.code.starts_with("track") => (*track, true),
            ["track", track, "off"] if line.code.starts_with("track") => (*track, false),
            _ => bail!(
                "line {}: expected a directive such as 'track V2 off' or 'track A1 on'",
                line.number
            ),
        };
        ensure!(
            lane(track).is_some_and(Lane::is_free),
            "line {}: a switch names an overlay track such as V2 or a sound track such as A1, not {track}",
            line.number
        );
        ensure!(
            directives.iter().all(|(_, other, _)| *other != track),
            "line {}: track {track} is switched twice",
            line.number
        );
        directives.push((line, track, enabled));
    }
    Ok(directives)
}

/// Switch one overlay or sound track of an index, preserving the rest of its text.
pub fn set_track_enabled(bytes: &[u8], track: &str, enabled: bool) -> Result<Vec<u8>> {
    ensure!(
        lane(track).is_some_and(Lane::is_free),
        "a switch names an overlay track such as V2 or a sound track such as A1, not {track}"
    );
    let mut lines = lines(std::str::from_utf8(bytes)?).peekable();
    let header_line = lines.next().context("the index is empty")?;
    composition_header(header_line.code).with_context(|| format!("line {}", header_line.number))?;
    let directives = take_track_directives(&mut lines)?;
    let mut result = bytes.to_vec();
    match directives.iter().find(|(_, name, _)| *name == track) {
        Some((line, _, previous)) if *previous != enabled => {
            let end = line.offset + line.code.len();
            let previous_len = if *previous { "on".len() } else { "off".len() };
            let value = if enabled { "on" } else { "off" };
            result.splice(end - previous_len..end, value.bytes());
        }
        None if !enabled => {
            // After the switches already there, or else after the header.
            let last = directives.last().map_or(&header_line, |(line, ..)| line);
            let end = last.offset + last.raw.len();
            let directive = if last.raw.ends_with("\r\n") {
                format!("track {track} off\r\n")
            } else if last.raw.ends_with('\n') {
                format!("track {track} off\n")
            } else {
                format!("\ntrack {track} off")
            };
            result.splice(end..end, directive.bytes());
        }
        _ => {}
    }
    Ok(result)
}

/// A index with placement rows rewritten.
pub struct MovedPlacement {
    pub bytes: Vec<u8>,
    /// The address in the new index of the first row the edit names.
    #[cfg_attr(not(test), allow(dead_code))]
    pub path: String,
    /// The former and new address of each placement whose address the edit decides.
    pub renamed: Vec<(String, String)>,
}

/// The lines of a index and its placement rows with their addresses.
struct IndexRows<'a> {
    source: &'a str,
    raws: Vec<&'a str>,
    rows: Vec<(Placement<'a>, String)>,
}

impl<'a> IndexRows<'a> {
    fn read(bytes: &'a [u8]) -> Result<Self> {
        let source = std::str::from_utf8(bytes)?;
        let mut code = lines(source).peekable();
        let header_line = code.next().context("the index is empty")?;
        composition_header(header_line.code)
            .with_context(|| format!("line {}", header_line.number))?;
        take_track_directives(&mut code)?;
        let mut scope: Vec<String> = Vec::new();
        let mut rows = Vec::new();
        for line in code {
            let row = placement(line.number, line.code)
                .with_context(|| format!("line {}", line.number))?;
            ensure!(
                row.depth <= scope.len(),
                "line {}: unexpected indentation",
                line.number
            );
            // Only the camera cuts of a shot are indented beneath it.
            ensure!(
                row.depth == 0 || row.track == "CAM",
                "line {}: nest an edit by placing a composition folder, not by indenting rows",
                line.number
            );
            scope.truncate(row.depth);
            let parent = scope.last().map_or("", String::as_str);
            let path =
                InspectedPlacement::address(parent, row.track, leaf_name(row.name), row.start);
            scope.push(path.clone());
            rows.push((row, path));
        }
        Ok(Self {
            source,
            raws: source.split_inclusive('\n').collect(),
            rows,
        })
    }

    fn find(&self, occurrence: &str) -> Result<usize> {
        self.rows
            .iter()
            .position(|(_, path)| path == occurrence)
            .with_context(|| format!("unknown placement {occurrence:?}"))
    }

    /// The rows of the scope around a row: its siblings and everything nested in them.
    fn scope(&self, index: usize) -> std::ops::Range<usize> {
        let depth = self.rows[index].0.depth;
        let first = self.rows[..index]
            .iter()
            .rposition(|(other, _)| other.depth < depth)
            .map_or(0, |parent| parent + 1);
        let last = self.rows[index + 1..]
            .iter()
            .position(|(other, _)| other.depth < depth)
            .map_or(self.rows.len(), |next| index + 1 + next);
        first..last
    }

    /// The first line of a row's block: the comment lines directly above it travel with it.
    fn block_start(&self, row: usize) -> usize {
        let mut line = self.rows[row].0.line - 1;
        while line > 0 && self.raws[line - 1].trim_start().starts_with('#') {
            line -= 1;
        }
        line
    }

    /// A row's line with another interval and the rest of its text.
    fn with_span(&self, row: usize, start: u32, end: u32) -> Result<String> {
        let (row, _) = &self.rows[row];
        let raw = self.raws[row.line - 1];
        let indent = row.depth * 2;
        let span = raw[indent..]
            .find(|c: char| c.is_ascii_whitespace())
            .context("expected '[start,end) <track> <detail-id>'")?;
        Ok(format!(
            "{}[{start},{end}){}",
            &raw[..indent],
            &raw[indent + span..]
        ))
    }

    /// Only the last line of the file may lack a line ending, before and after.
    fn join(&self, lines: &[&str]) -> Vec<u8> {
        let newline = if self.raws[0].ends_with("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let mut result = String::with_capacity(self.source.len() + 8);
        for line in lines {
            result.push_str(line);
            if !line.ends_with('\n') {
                result.push_str(newline);
            }
        }
        if !self.source.ends_with('\n') {
            let ending = if result.ends_with("\r\n") { 2 } else { 1 };
            result.truncate(result.len() - ending);
        }
        result.into_bytes()
    }
}

/// One row with another interval or track. `head` is how many frames the edit
/// takes off the front of what the row shows: the in-point grows by it, and the
/// camera cuts of a shot move so that each still falls on the same film frame.
struct Change {
    row: usize,
    start: u32,
    end: u32,
    track: Option<String>,
    head: i64,
}

impl IndexRows<'_> {
    /// The byte ranges of a row's words in its line, before any comment.
    fn words(&self, row: usize) -> Vec<std::ops::Range<usize>> {
        words_of(code_of(self.raws[self.rows[row].0.line - 1]))
    }

    /// A row's line with other values and the rest of its text.
    fn rewritten(
        &self,
        row: usize,
        [start, end]: [u32; 2],
        track: Option<&str>,
        inpoint: u32,
    ) -> Result<String> {
        let raw = self.raws[self.rows[row].0.line - 1];
        let words = self.words(row);
        let [span, lane, name] = [&words[0], &words[1], &words[2]];
        let mut line = String::with_capacity(raw.len() + 8);
        line.push_str(&raw[..span.start]);
        line.push_str(&format!("[{start},{end})"));
        line.push_str(&raw[span.end..lane.start]);
        line.push_str(track.unwrap_or(&raw[lane.clone()]));
        line.push_str(&raw[lane.end..name.end]);
        // `in <frames>` follows the name when the row has one.
        let after = match (words.get(4), inpoint) {
            (Some(frames), 1..) => {
                line.push_str(&raw[name.end..frames.start]);
                line.push_str(&inpoint.to_string());
                frames.end
            }
            (Some(frames), 0) => frames.end,
            (None, 1..) => {
                line.push_str(&format!(" in {inpoint}"));
                name.end
            }
            (None, 0) => name.end,
        };
        line.push_str(&raw[after..]);
        Ok(line)
    }

    /// Rewrite rows and the camera cuts beneath them, take the `removed` rows
    /// out with theirs, and put the rows back in time-first order. Blocks of
    /// rows trade places; the lines between two blocks stay where they are. A
    /// row whose start changed follows the rows that already start on its new frame.
    fn arrange(&self, changes: &[Change], removed: &[usize]) -> Result<MovedPlacement> {
        let (rows, raws) = (&self.rows, &self.raws);
        let siblings: Vec<usize> = (0..rows.len())
            .filter(|&row| rows[row].0.depth == 0)
            .collect();
        let children =
            |row: usize| (row + 1..rows.len()).take_while(|&child| rows[child].0.depth > 0);
        // A line maps to its new text, or to nothing where a camera cut is gone.
        let mut lines: HashMap<usize, Option<String>> = HashMap::new();
        let mut starts: HashMap<usize, u32> = HashMap::new();
        let mut renamed = Vec::new();
        let mut path = String::new();
        for change in changes {
            let (row, old) = &rows[change.row];
            ensure!(
                row.depth == 0 && change.start < change.end,
                "line {}: a placement lasts at least one frame",
                row.line
            );
            let inpoint = u32::try_from(i64::from(row.inpoint) + change.head)
                .ok()
                .with_context(|| {
                    format!(
                        "line {}: {} has nothing before its first frame",
                        row.line, row.name
                    )
                })?;
            let track = change.track.as_deref();
            let text = self.rewritten(change.row, [change.start, change.end], track, inpoint)?;
            lines.insert(row.line - 1, Some(text));
            starts.insert(change.row, change.start);
            let address = InspectedPlacement::address(
                "",
                track.unwrap_or(row.track),
                leaf_name(row.name),
                change.start,
            );
            // The cuts cover the shot. Each keeps its film frames where the shot still plays.
            let length = i64::from(change.end - change.start);
            let mut cuts: Vec<(usize, i64, i64)> = children(change.row)
                .map(|cut| {
                    let (cut_row, _) = &rows[cut];
                    let from = (i64::from(cut_row.start) - change.head).clamp(0, length);
                    let to = (i64::from(cut_row.end) - change.head).clamp(0, length);
                    (cut, from, to)
                })
                .collect();
            for &(cut, ..) in cuts.iter().filter(|(_, from, to)| from >= to) {
                lines.insert(rows[cut].0.line - 1, None);
            }
            cuts.retain(|(_, from, to)| from < to);
            if let Some(first) = cuts.first_mut() {
                first.1 = 0;
            }
            if let Some(last) = cuts.last_mut() {
                last.2 = length;
            }
            for (cut, from, to) in cuts {
                let (cut_row, cut_path) = &rows[cut];
                let text = self.with_span(cut, from as u32, to as u32)?;
                lines.insert(cut_row.line - 1, Some(text));
                let moved = InspectedPlacement::address(&address, "CAM", cut_row.name, from as u32);
                if *cut_path != moved {
                    renamed.push((cut_path.clone(), moved));
                }
            }
            if *old != address {
                renamed.push((old.clone(), address.clone()));
            }
            if path.is_empty() {
                path = address;
            }
        }

        let last_line = |row: usize| children(row).last().map_or(row, |cut| cut);
        let blocks: Vec<std::ops::Range<usize>> = siblings
            .iter()
            .map(|&row| self.block_start(row)..rows[last_line(row)].0.line)
            .collect();
        let mut arranged: Vec<usize> = (0..siblings.len()).collect();
        // A removed row leaves the order. The slots after the last row that stays are empty.
        arranged.sort_by_key(|&slot| {
            let row = siblings[slot];
            let start = starts.get(&row).copied().unwrap_or(rows[row].0.start);
            (
                removed.contains(&row),
                start,
                start != rows[row].0.start,
                slot,
            )
        });
        let mut output: Vec<&str> = Vec::with_capacity(raws.len());
        let mut line = 0;
        for (slot, block) in blocks.iter().enumerate() {
            output.extend(&raws[line..block.start]);
            line = block.end;
            if removed.contains(&siblings[arranged[slot]]) {
                continue;
            }
            for at in blocks[arranged[slot]].clone() {
                match lines.get(&at) {
                    Some(Some(text)) => output.push(text),
                    Some(None) => {}
                    None => output.push(raws[at]),
                }
            }
        }
        output.extend(&raws[line..]);
        Ok(MovedPlacement {
            bytes: self.join(&output),
            path,
            renamed,
        })
    }

    /// The changes for the rows a ripple carries along. `moved` gives the new
    /// start of a row that moves. Rows that stay hold their tracks, and an
    /// overlay or a sound that moves onto a taken track lands on a free one.
    fn carried(
        &self,
        skip: &[usize],
        moved: impl Fn(&Placement) -> Option<i64>,
    ) -> Result<Vec<Change>> {
        let free = |row: &Placement| lane(row.track).is_some_and(Lane::is_free);
        let mut taken: Vec<(String, [u32; 2])> = Vec::new();
        let mut moving = Vec::new();
        for (at, (row, _)) in self.rows.iter().enumerate() {
            if skip.contains(&at) || row.depth > 0 {
                continue;
            }
            match moved(row).filter(|&to| to != i64::from(row.start)) {
                Some(to) => moving.push((at, to)),
                None if free(row) => taken.push((row.track.to_owned(), [row.start, row.end])),
                None => {}
            }
        }
        let mut changes = Vec::with_capacity(moving.len());
        for (at, to) in moving {
            let (row, _) = &self.rows[at];
            let to = u32::try_from(to).context("a placement starts before the film")?;
            let span = [
                to,
                to.checked_add(row.end - row.start)
                    .context("placement end exceeds the project clock")?,
            ];
            let track = if free(row) {
                let track = landing_track(row.track, span, &taken);
                taken.push((track.clone(), span));
                (track != row.track).then_some(track)
            } else {
                None
            };
            changes.push(Change {
                row: at,
                start: span[0],
                end: span[1],
                track,
                head: 0,
            });
        }
        Ok(changes)
    }
}

/// Change where a placement starts and keep where it ends. What it shows stays
/// on the same film frames: the in-point moves with the start.
pub fn trim_start(bytes: &[u8], occurrence: &str, start: u32) -> Result<MovedPlacement> {
    let table = IndexRows::read(bytes)?;
    let index = table.find(occurrence)?;
    let row = &table.rows[index].0;
    ensure!(
        lane(row.track).is_some_and(|lane| lane != Lane::Camera),
        "line {}: a camera cut is not trimmed as a placement",
        row.line
    );
    if start == row.start {
        return Ok(MovedPlacement {
            bytes: bytes.to_vec(),
            path: occurrence.to_owned(),
            renamed: vec![],
        });
    }
    table.arrange(
        &[Change {
            row: index,
            start,
            end: row.end,
            track: None,
            head: i64::from(start) - i64::from(row.start),
        }],
        &[],
    )
}

/// Move the cut between a shot and the shot that starts where it ends. One gets
/// longer and the other shorter, and both keep their pictures on the same film
/// frames. `occurrence` is the shot before the cut.
pub fn roll_cut(bytes: &[u8], occurrence: &str, frame: u32) -> Result<MovedPlacement> {
    let table = IndexRows::read(bytes)?;
    let before = table.find(occurrence)?;
    let left = &table.rows[before].0;
    ensure!(
        lane(left.track) == Some(Lane::Picture),
        "line {}: a cut is rolled between two V1 placements",
        left.line
    );
    let after = table
        .rows
        .iter()
        .position(|(row, _)| row.depth == 0 && row.track == "V1" && row.start == left.end)
        .with_context(|| {
            format!(
                "line {}: no shot starts where {} ends",
                left.line, left.name
            )
        })?;
    let right = &table.rows[after].0;
    ensure!(
        left.start < frame && frame < right.end,
        "line {}: the cut stays between the start of {} and the end of {}",
        left.line,
        left.name,
        right.name
    );
    if frame == left.end {
        return Ok(MovedPlacement {
            bytes: bytes.to_vec(),
            path: occurrence.to_owned(),
            renamed: vec![],
        });
    }
    table.arrange(
        &[
            Change {
                row: before,
                start: left.start,
                end: frame,
                track: None,
                head: 0,
            },
            Change {
                row: after,
                start: frame,
                end: right.end,
                track: None,
                head: i64::from(frame) - i64::from(left.end),
            },
        ],
        &[],
    )
}

/// One end of a placement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Start,
    End,
}

/// The track an overlay or a sound lands on when it comes to rest over
/// `[start, end)`: its own where that is free, or else the nearest free track
/// of its kind, counting up first. A track above the highest is always free,
/// so nothing is ever overwritten. Final Cut Pro moves a connected clip to
/// another lane the same way.
pub fn landing_track(own: &str, [start, end]: [u32; 2], others: &[(String, [u32; 2])]) -> String {
    let (letter, lowest, number) = match lane(own) {
        Some(Lane::Overlay(number)) => ('V', 2, number),
        Some(Lane::Sound(number)) => ('A', 1, number),
        _ => return own.to_owned(),
    };
    let free = |candidate: u32| {
        let name = format!("{letter}{candidate}");
        !others
            .iter()
            .any(|(track, [from, to])| *track == name && start < *to && *from < end)
    };
    (0..)
        .flat_map(|distance| [number.checked_add(distance), number.checked_sub(distance)])
        .flatten()
        .find(|&candidate| candidate >= lowest && free(candidate))
        .map_or_else(|| own.to_owned(), |found| format!("{letter}{found}"))
}

/// Trim one end of a shot and move the film after it by as much, so that no gap
/// opens and nothing is covered. `frame` is where the dragged edge would be if
/// nothing else moved: the new end, or the frame of the shot that becomes its first.
///
/// An overlay or a sound goes with the shot under its first frame, as a
/// connected clip does in Final Cut Pro. One that starts after the shot moves
/// with the film. One that starts inside the shot stays with the picture it
/// started on. A row that moves onto a taken track lands on a free one.
pub fn ripple_trim(
    bytes: &[u8],
    occurrence: &str,
    side: Side,
    frame: u32,
) -> Result<MovedPlacement> {
    let table = IndexRows::read(bytes)?;
    let index = table.find(occurrence)?;
    let shot = &table.rows[index].0;
    ensure!(
        lane(shot.track) == Some(Lane::Picture),
        "line {}: a ripple trims a V1 placement; {} is on {}",
        shot.line,
        shot.name,
        shot.track
    );
    let (start, end) = (shot.start, shot.end);
    // How many frames come off the head, and how far the film after the shot moves.
    let (head, shift) = match side {
        Side::End => (0, i64::from(frame) - i64::from(end)),
        Side::Start => {
            let head = i64::from(frame) - i64::from(start);
            (head, -head)
        }
    };
    let length = i64::from(end - start) + shift;
    ensure!(
        length > 0,
        "line {}: a placement lasts at least one frame",
        shot.line
    );
    if shift == 0 {
        return Ok(MovedPlacement {
            bytes: bytes.to_vec(),
            path: occurrence.to_owned(),
            renamed: vec![],
        });
    }
    let moved = |row: &Placement| -> Option<i64> {
        let at = i64::from(row.start);
        match (lane(row.track)?, side) {
            (Lane::Camera, _) => None,
            // Everything after the shot moves with the film.
            (_, _) if row.start >= end => Some(at + shift),
            // What started on a picture that moved goes with it, no earlier than the shot.
            (Lane::Overlay(_) | Lane::Sound(_), Side::Start) if row.start >= start => {
                Some((at + shift).max(i64::from(start)))
            }
            _ => None,
        }
    };
    let mut changes = vec![Change {
        row: index,
        start,
        end: start + length as u32,
        track: None,
        head,
    }];
    changes.extend(table.carried(&[index], moved)?);
    table.arrange(&changes, &[])
}

/// Slide an overlay or a sound to `start` on another track of its kind.
pub fn move_to_track(
    bytes: &[u8],
    occurrence: &str,
    start: u32,
    track: &str,
) -> Result<MovedPlacement> {
    let table = IndexRows::read(bytes)?;
    let index = table.find(occurrence)?;
    let row = &table.rows[index].0;
    let same_kind = match (lane(row.track), lane(track)) {
        (Some(Lane::Overlay(_)), Some(Lane::Overlay(_))) => true,
        (Some(Lane::Sound(_)), Some(Lane::Sound(_))) => true,
        _ => false,
    };
    ensure!(
        same_kind,
        "line {}: {} on {} does not move to {track}; an overlay moves among V2 and up, a sound among A1 and up",
        row.line,
        row.name,
        row.track
    );
    if track == row.track {
        return move_placement(bytes, occurrence, start);
    }
    let end = start
        .checked_add(row.end - row.start)
        .context("placement end exceeds the project clock")?;
    table.arrange(
        &[Change {
            row: index,
            start,
            end,
            track: Some(track.to_owned()),
            head: 0,
        }],
        &[],
    )
}

/// Slide a V2 or A1 placement to `start` in its enclosing scope, keeping its length.
/// Only that row's interval is rewritten. The row keeps its position unless the
/// time-first order of its scope requires a new one. It then takes the comment
/// lines directly above it along. The reader decides whether the result is valid.
pub fn move_placement(bytes: &[u8], occurrence: &str, start: u32) -> Result<MovedPlacement> {
    let table = IndexRows::read(bytes)?;
    let (rows, raws) = (&table.rows, &table.raws);
    let index = table.find(occurrence)?;
    let row = &rows[index].0;
    ensure!(
        lane(row.track).is_some_and(Lane::is_free),
        "line {}: a {} row cannot slide; move an overlay or a sound",
        row.line,
        row.track
    );
    if start == row.start {
        return Ok(MovedPlacement {
            bytes: bytes.to_vec(),
            path: occurrence.to_owned(),
            renamed: vec![],
        });
    }
    let end = start
        .checked_add(row.end - row.start)
        .context("placement end exceeds the project clock")?;
    let parent = occurrence.rsplit_once('/').map_or("", |(parent, _)| parent);
    let path = InspectedPlacement::address(parent, row.track, leaf_name(row.name), start);
    let at = row.line - 1;
    let rewritten = table.with_span(index, start, end)?;

    // Siblings share this row's depth between the rows that leave its scope.
    let depth = row.depth;
    let scope = table.scope(index);
    let sibling = |other: &&(Placement, String)| other.0.depth == depth;
    let before = rows[scope.start..index].iter().rev().find(sibling);
    let after = rows[index + 1..scope.end].iter().find(sibling);
    let ordered = before.is_none_or(|(other, _)| other.start <= start)
        && after.is_none_or(|(other, _)| start <= other.start);

    let block = table.block_start(index)..at + 1;
    let destination = if ordered {
        block.start
    } else {
        // Follow the last sibling that starts no later, after everything nested in it.
        let follows = scope
            .clone()
            .filter(|&other| other != index && rows[other].0.depth == depth)
            .take_while(|&other| rows[other].0.start <= start)
            .last();
        let next = match follows {
            Some(follows) => (follows + 1..rows.len())
                .find(|&other| other != index && rows[other].0.depth <= depth),
            None => scope.clone().find(|&other| other != index),
        };
        next.map_or(raws.len(), |next| table.block_start(next))
    };

    let mut moved: Vec<&str> = raws[block.start..at].to_vec();
    moved.push(&rewritten);
    let mut output: Vec<&str> = Vec::with_capacity(raws.len());
    for (line, raw) in raws.iter().enumerate() {
        if line == destination {
            output.extend(&moved);
        }
        if !block.contains(&line) {
            output.push(raw);
        }
    }
    if destination == raws.len() {
        output.extend(&moved);
    }
    Ok(MovedPlacement {
        bytes: table.join(&output),
        renamed: vec![(occurrence.to_owned(), path.clone())],
        path,
    })
}

/// Change where a V2 or A1 placement ends. Its start, its address and the rest of
/// its row stay. The reader decides whether the result is valid.
pub fn trim_placement(bytes: &[u8], occurrence: &str, end: u32) -> Result<MovedPlacement> {
    let table = IndexRows::read(bytes)?;
    let index = table.find(occurrence)?;
    let row = &table.rows[index].0;
    ensure!(
        end > row.start,
        "line {}: a placement lasts at least one frame",
        row.line
    );
    match lane(row.track) {
        Some(Lane::Overlay(_) | Lane::Sound(_)) => {}
        // A shot's camera cuts cover it, so they end where it ends.
        Some(Lane::Picture) => {
            return table.arrange(
                &[Change {
                    row: index,
                    start: row.start,
                    end,
                    track: None,
                    head: 0,
                }],
                &[],
            );
        }
        _ => bail!(
            "line {}: a camera cut is not trimmed as a placement",
            row.line
        ),
    }
    let rewritten = table.with_span(index, row.start, end)?;
    let mut output = table.raws.clone();
    output[row.line - 1] = &rewritten;
    Ok(MovedPlacement {
        bytes: if end == row.end {
            bytes.to_vec()
        } else {
            table.join(&output)
        },
        path: occurrence.to_owned(),
        renamed: vec![],
    })
}

/// Move a V1 placement to position `index` among the shots of its index. Each shot
/// keeps its length and its camera cuts. The shots and the gaps between them are
/// laid out again in their new order: the space the shot leaves closes, and it
/// lands directly before the shot that had its new position. Overlay and sound
/// rows keep their intervals. Blocks of rows trade places in time-first order;
/// the lines between two blocks stay where they are. With equal starts a shot
/// comes before an overlay or a sound.
pub fn reorder_placement(bytes: &[u8], occurrence: &str, index: usize) -> Result<MovedPlacement> {
    let table = IndexRows::read(bytes)?;
    let (rows, raws) = (&table.rows, &table.raws);
    let moved = table.find(occurrence)?;
    let depth = rows[moved].0.depth;
    ensure!(
        rows[moved].0.track == "V1",
        "line {}: only a V1 placement can be reordered",
        rows[moved].0.line
    );
    let scope = table.scope(moved);
    let siblings: Vec<usize> = scope
        .clone()
        .filter(|&row| rows[row].0.depth == depth)
        .collect();
    let shots: Vec<usize> = siblings
        .iter()
        .copied()
        .filter(|&row| rows[row].0.track == "V1")
        .collect();
    ensure!(
        index < shots.len(),
        "position {index} is outside the {} shots of this sequence",
        shots.len()
    );
    let from = shots.iter().position(|&row| row == moved).expect("a shot");
    // The shots and the gaps between them, in time order. A gap keeps its place
    // in that order, as a gap clip does in Final Cut Pro.
    enum Item {
        Gap(u32),
        Shot(usize),
    }
    let mut items = Vec::new();
    let mut cursor = 0;
    for &row in &shots {
        let (shot, _) = &rows[row];
        if shot.start > cursor {
            items.push(Item::Gap(shot.start - cursor));
        }
        items.push(Item::Shot(row));
        cursor = shot.end;
    }
    let is = |item: &Item, row: usize| matches!(item, Item::Shot(shot) if *shot == row);
    let lifted = items
        .iter()
        .position(|item| is(item, moved))
        .expect("a shot");
    items.remove(lifted);
    // It lands directly before the shot that now has its position, or at the end.
    let others: Vec<usize> = shots.iter().copied().filter(|&row| row != moved).collect();
    let landing = others.get(index).map_or(items.len(), |&next| {
        items
            .iter()
            .position(|item| is(item, next))
            .expect("a shot")
    });
    items.insert(landing, Item::Shot(moved));

    let parent = occurrence.rsplit_once('/').map_or("", |(parent, _)| parent);
    let mut cursor = 0u32;
    let mut order = Vec::with_capacity(shots.len());
    let mut placed = std::collections::HashMap::new();
    for item in &items {
        match *item {
            Item::Gap(frames) => cursor += frames,
            Item::Shot(row) => {
                let (shot, _) = &rows[row];
                let end = cursor
                    .checked_add(shot.end - shot.start)
                    .context("placement end exceeds the project clock")?;
                placed.insert(row, (cursor, end));
                order.push(row);
                cursor = end;
            }
        }
    }
    let address = |row: usize| {
        let (shot, _) = &rows[row];
        InspectedPlacement::address(parent, shot.track, leaf_name(shot.name), placed[&row].0)
    };
    let renamed = shots
        .iter()
        .map(|&row| (rows[row].1.clone(), address(row)))
        .collect();
    if index == from {
        return Ok(MovedPlacement {
            bytes: bytes.to_vec(),
            path: occurrence.to_owned(),
            renamed,
        });
    }

    // A block runs from the comments above a sibling to the last row nested in it.
    let last_line = |row: usize| {
        let next = siblings.iter().find(|&&other| other > row);
        let nested = next.map_or(scope.end, |&next| next) - 1;
        rows[nested].0.line - 1
    };
    let blocks: Vec<std::ops::Range<usize>> = siblings
        .iter()
        .map(|&row| table.block_start(row)..last_line(row) + 1)
        .collect();
    let mut rewritten = std::collections::HashMap::new();
    for &row in &shots {
        let (start, end) = placed[&row];
        rewritten.insert(rows[row].0.line - 1, table.with_span(row, start, end)?);
    }
    let start_of = |row: usize| placed.get(&row).map_or(rows[row].0.start, |span| span.0);
    let mut arranged: Vec<usize> = (0..siblings.len()).collect();
    arranged.sort_by_key(|&slot| {
        let row = siblings[slot];
        let shot_order = order.iter().position(|&shot| shot == row);
        (start_of(row), shot_order.is_none(), shot_order, slot)
    });

    let line_text = |line: usize| rewritten.get(&line).map_or(raws[line], String::as_str);
    let mut output: Vec<&str> = Vec::with_capacity(raws.len());
    let mut line = 0;
    for (slot, block) in blocks.iter().enumerate() {
        // Lines between blocks keep their place. The block in this slot may be another.
        output.extend(&raws[line..block.start]);
        output.extend(blocks[arranged[slot]].clone().map(line_text));
        line = block.end;
    }
    output.extend(&raws[line..]);
    Ok(MovedPlacement {
        bytes: table.join(&output),
        path: address(moved),
        renamed,
    })
}

/// An index with rows taken out.
pub struct Removed {
    pub bytes: Vec<u8>,
    /// The address of each row that is gone: the ones named, and what went with them.
    pub removed: Vec<String>,
    /// The former and new address of each row that moved to close a gap.
    pub renamed: Vec<(String, String)>,
}

/// Take rows out of an index, each with the comment lines directly above it
/// and, for a shot, its camera cuts.
///
/// With `attached`, an overlay or a sound that starts under a removed shot
/// goes with it, as a connected clip goes with its clip in Final Cut Pro.
/// With `close`, the film after a removed shot moves earlier by its length, as
/// a ripple moves it: a row moves by the length of every removed shot that
/// ends at or before its start. Removing an overlay or a sound moves nothing.
pub fn remove_rows(
    bytes: &[u8],
    occurrences: &[&str],
    close: bool,
    attached: bool,
) -> Result<Removed> {
    let table = IndexRows::read(bytes)?;
    let rows = &table.rows;
    let mut removed: Vec<usize> = Vec::new();
    for occurrence in occurrences {
        let index = table.find(occurrence)?;
        let row = &rows[index].0;
        ensure!(
            row.depth == 0 && row.track != "CAM",
            "line {}: a camera cut is not removed as a placement",
            row.line
        );
        if !removed.contains(&index) {
            removed.push(index);
        }
    }
    let is_shot = |index: &usize| rows[*index].0.track == "V1";
    let shots: Vec<(u32, u32)> = removed
        .iter()
        .filter(|index| is_shot(index))
        .map(|&index| (rows[index].0.start, rows[index].0.end))
        .collect();
    if attached {
        for (index, (row, _)) in rows.iter().enumerate() {
            let free = row.depth == 0 && lane(row.track).is_some_and(Lane::is_free);
            let under = shots
                .iter()
                .any(|&(start, end)| start <= row.start && row.start < end);
            if free && under && !removed.contains(&index) {
                removed.push(index);
            }
        }
    }
    ensure!(
        (0..rows.len()).any(|index| rows[index].0.depth == 0 && !removed.contains(&index)),
        "the last row of an index stays: a composition needs at least one row"
    );
    let changes = if close {
        table.carried(&removed, |row| {
            let earlier: u32 = shots
                .iter()
                .filter(|&&(_, end)| end <= row.start)
                .map(|&(start, end)| end - start)
                .sum();
            (row.depth == 0).then(|| i64::from(row.start) - i64::from(earlier))
        })?
    } else {
        Vec::new()
    };
    let arranged = table.arrange(&changes, &removed)?;
    Ok(Removed {
        bytes: arranged.bytes,
        removed: removed.iter().map(|&index| rows[index].1.clone()).collect(),
        renamed: arranged.renamed,
    })
}

/// A row to add to an index. It starts where the edit lands.
#[derive(Clone, Debug)]
pub struct NewRow {
    /// `V1` for a shot. For an overlay or a sound, the track asked for: the
    /// row lands there where it is free, or else on the nearest free track.
    pub track: String,
    /// What it places, as a row names it.
    pub target: String,
    pub length: u32,
    pub inpoint: u32,
}

/// How a new shot meets the shots already on V1. Premiere and Resolve call
/// these the insert edit and the overwrite edit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PictureEdit {
    /// The shot goes in at the nearest cut and the film after it moves later.
    #[default]
    Insert,
    /// The shot replaces what V1 shows over its frames. Nothing else moves.
    Overwrite,
}

/// An index with rows added.
pub struct Placed {
    pub bytes: Vec<u8>,
    /// The address, track and interval of each new row, in the order given.
    pub rows: Vec<(String, String, [u32; 2])>,
    /// The former and new address of each row the edit moved.
    pub renamed: Vec<(String, String)>,
}

/// Add rows at `frame`: at most one shot on V1, and overlays and sounds beside it.
///
/// A shot goes in by `edit`. An insert lands on the nearest cut where `frame`
/// is inside a shot, and on the frame itself in a gap or after the last shot.
/// Every row that starts there or later moves by the length of the shot, as a
/// ripple moves them. An overwrite cuts the shots under its frames: one is
/// shortened, removed, or split in two around it, and no other track changes.
///
/// An overlay or a sound starts where the shot lands, or on `frame` without
/// one. It never covers another: a taken track sends it to the nearest free one.
pub fn place_rows(bytes: &[u8], frame: u32, edit: PictureEdit, new: &[NewRow]) -> Result<Placed> {
    let table = IndexRows::read(bytes)?;
    let rows = &table.rows;
    for row in new {
        ensure!(row.length > 0, "a placement lasts at least one frame");
        ensure!(
            lane(&row.track).is_some_and(|lane| lane != Lane::Camera),
            "a row is added to V1, to an overlay track or to a sound track, not to {}",
            row.track
        );
        reference(&row.target)?;
    }
    let is_shot = |row: &&NewRow| row.track == "V1";
    ensure!(
        new.iter().filter(is_shot).count() <= 1,
        "one shot is added at a time"
    );
    let shots: Vec<usize> = (0..rows.len())
        .filter(|&row| rows[row].0.depth == 0 && rows[row].0.track == "V1")
        .collect();
    let mut at = frame;
    let (mut changes, mut removed) = (Vec::new(), Vec::new());
    // The second half of a shot the new one splits, with its camera cuts.
    let mut tail: Vec<String> = Vec::new();
    if let Some(shot) = new.iter().find(is_shot) {
        let end = |start: u32| {
            start
                .checked_add(shot.length)
                .context("placement end exceeds the project clock")
        };
        match edit {
            PictureEdit::Insert => {
                let inside = shots.iter().map(|&row| &rows[row].0);
                if let Some(under) = inside
                    .into_iter()
                    .find(|row| row.start < frame && frame < row.end)
                {
                    at = if frame - under.start <= under.end - frame {
                        under.start
                    } else {
                        under.end
                    };
                }
                end(at)?;
                changes = table.carried(&[], |row| {
                    (row.depth == 0 && row.start >= at)
                        .then(|| i64::from(row.start) + i64::from(shot.length))
                })?;
            }
            PictureEdit::Overwrite => {
                let until = end(at)?;
                for &index in &shots {
                    let row = &rows[index].0;
                    if row.end <= at || row.start >= until {
                        continue;
                    }
                    let keep = |start: u32, end: u32| Change {
                        row: index,
                        start,
                        end,
                        track: None,
                        head: i64::from(start) - i64::from(row.start),
                    };
                    match (row.start < at, until < row.end) {
                        (false, false) => removed.push(index),
                        (true, false) => changes.push(keep(row.start, at)),
                        (false, true) => changes.push(keep(until, row.end)),
                        (true, true) => {
                            changes.push(keep(row.start, at));
                            tail = table.tail(index, until)?;
                        }
                    }
                }
            }
        }
    }
    let arranged = table.arrange(&changes, &removed)?;
    let table = IndexRows::read(&arranged.bytes)?;
    let rows = &table.rows;
    let mut taken: Vec<(String, [u32; 2])> = rows
        .iter()
        .filter(|(row, _)| row.depth == 0 && lane(row.track).is_some_and(Lane::is_free))
        .map(|(row, _)| (row.track.to_owned(), [row.start, row.end]))
        .collect();
    // A new line goes before the first row that starts later. A shot also
    // goes before an overlay or a sound that starts with it.
    let before = |start: u32, shot: bool| {
        rows.iter()
            .position(|(row, _)| {
                row.depth == 0
                    && (row.start > start || (shot && row.start == start && row.track != "V1"))
            })
            .map_or(table.raws.len(), |row| table.block_start(row))
    };
    let mut added: Vec<(usize, String)> = Vec::new();
    let mut placed = vec![None; new.len()];
    // The shot first, so the rows that start with it follow it in the file.
    let mut order: Vec<usize> = (0..new.len()).collect();
    order.sort_by_key(|&row| new[row].track != "V1");
    for index in order {
        let row = &new[index];
        let span = [
            at,
            at.checked_add(row.length)
                .context("placement end exceeds the project clock")?,
        ];
        let shot = row.track == "V1";
        let track = if shot {
            row.track.clone()
        } else {
            let track = landing_track(&row.track, span, &taken);
            taken.push((track.clone(), span));
            track
        };
        let mut line = format!("[{},{}) {track} {}", span[0], span[1], written(&row.target));
        if row.inpoint > 0 {
            line.push_str(&format!(" in {}", row.inpoint));
        }
        added.push((before(at, shot), line));
        let address = InspectedPlacement::address("", &track, leaf_name(&row.target), at);
        placed[index] = Some((address, track, span));
    }
    // The second half of a split shot starts where the new shot ends.
    if let Some(shot) = new.iter().find(is_shot).filter(|_| !tail.is_empty()) {
        let position = before(at + shot.length, true);
        added.extend(tail.into_iter().map(|line| (position, line)));
    }
    let mut output: Vec<&str> = Vec::with_capacity(table.raws.len() + added.len());
    for line in 0..=table.raws.len() {
        output.extend(
            added
                .iter()
                .filter(|(position, _)| *position == line)
                .map(|(_, text)| text.as_str()),
        );
        if let Some(raw) = table.raws.get(line) {
            output.push(raw);
        }
    }
    Ok(Placed {
        bytes: table.join(&output),
        rows: placed.into_iter().flatten().collect(),
        renamed: arranged.renamed,
    })
}

impl IndexRows<'_> {
    /// The lines of what a shot shows from `from` on, as a row of its own: the
    /// same target read from a later in-point, and the camera cuts that remain.
    fn tail(&self, index: usize, from: u32) -> Result<Vec<String>> {
        let row = &self.rows[index].0;
        let raw = self.raws[row.line - 1];
        let words = self.words(index);
        let head = from - row.start;
        let length = row.end - from;
        let inpoint = row.inpoint.checked_add(head).context("in-point overflow")?;
        let mut lines = vec![format!(
            "[{from},{}) V1 {} in {inpoint}",
            row.end,
            &raw[words[2].clone()]
        )];
        let mut cuts: Vec<(u32, u32, &str)> = self.rows[index + 1..]
            .iter()
            .take_while(|(cut, _)| cut.depth > 0)
            .map(|(cut, _)| {
                (
                    cut.start.saturating_sub(head).min(length),
                    cut.end.saturating_sub(head).min(length),
                    cut.name,
                )
            })
            .filter(|(start, end, _)| start < end)
            .collect();
        if let Some(first) = cuts.first_mut() {
            first.0 = 0;
        }
        if let Some(last) = cuts.last_mut() {
            last.1 = length;
        }
        lines.extend(
            cuts.into_iter()
                .map(|(start, end, camera)| format!("  [{start},{end}) CAM {camera}")),
        );
        Ok(lines)
    }
}

/// The rate, the size and the length an index states, without reading what it places.
pub fn index_extent(bytes: &[u8]) -> Result<(FrameRate, [u32; 2], u32)> {
    let table = IndexRows::read(bytes)?;
    let first = lines(table.source).next().context("the index is empty")?;
    let header = composition_header(first.code)?;
    let length = table.rows.iter().map(|(row, _)| row.end).max();
    Ok((header.fps, header.size, length.unwrap_or(0)))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OverlayDetail {
    pub(super) graphics: Vec<crate::graphics::Graphic>,
}

pub(super) struct Placement<'a> {
    pub(super) line: usize,
    pub(super) depth: usize,
    pub(super) start: u32,
    pub(super) end: u32,
    pub(super) track: &'a str,
    /// What the row places, without the quotes a name with a space is written in.
    pub(super) name: &'a str,
    /// Whether the name is a media file, which has an extension.
    pub(super) media: bool,
    /// The frame of the detail's own clock shown at the placement's first frame.
    pub(super) inpoint: u32,
}

pub(super) fn placement(number: usize, line: &str) -> Result<Placement<'_>> {
    let content = line.trim_start_matches(' ');
    let indent = line.len() - content.len();
    ensure!(
        indent.is_multiple_of(2) && !content.starts_with(char::is_whitespace),
        "expected two spaces per indentation level"
    );
    let words: Vec<_> = words_of(content)
        .into_iter()
        .map(|word| &content[word])
        .collect();
    let (span, track, name, inpoint) = match words.as_slice() {
        [span, track, name] => (span, track, name, 0),
        [span, track, name, "in", frames] => {
            let frames = frames
                .parse()
                .with_context(|| format!("expected a frame count after 'in', found {frames:?}"))?;
            (span, track, name, frames)
        }
        _ => bail!("expected '[start,end) <track> <detail-id>' and an optional 'in <frames>'"),
    };
    let name = match name.strip_prefix('"') {
        Some(rest) => rest
            .strip_suffix('"')
            .filter(|inner| !inner.contains('"'))
            .with_context(|| format!("expected a closing quote in {name}"))?,
        None => name,
    };
    let media = reference(name)?;
    let (start, end) = pair(
        span.strip_prefix('[')
            .and_then(|s| s.strip_suffix(')'))
            .context("expected [start,end)")?,
        ',',
    )?;
    ensure!(start < end, "expected a positive placement duration");
    Ok(Placement {
        line: number,
        depth: indent / 2,
        start,
        end,
        track,
        name,
        media,
        inpoint,
    })
}

/// Add the values a row owns to the input of the ordinary, strict native serde
/// reader. Keeping those fields out of the detail prevents two timing authorities.
/// `stem` is the detail's path under `directory` without its extension.
pub(super) fn read_detail(
    directory: &Path,
    stem: &Path,
    name: &str,
    kind: Detail,
    candidate: Option<(&str, &[u8])>,
    drafts: Option<&super::Drafts>,
    observe: &mut dyn FnMut(&Path),
) -> Result<DetailFile> {
    // A name may hold a dot, so add the extension without replacing one.
    let with = |extension: &str| {
        let mut path = stem.as_os_str().to_owned();
        path.push(extension);
        std::path::PathBuf::from(path)
    };
    let xml = with(".xml");
    let json = with(".json");
    observe(&directory.join(&xml));
    observe(&directory.join(&json));
    // A file the working edit has created is not on disk until it is saved.
    let exists = |file: &Path| -> Result<bool> {
        let file = directory.join(file);
        Ok(drafts.is_some_and(|drafts| drafts.contains_key(&file)) || file.try_exists()?)
    };
    let path = if exists(&xml)? {
        ensure!(
            !matches!(kind, Detail::Audio),
            "audio detail {name} requires {}",
            json.display()
        );
        ensure!(
            !exists(&json)?,
            "ambiguous detail {name}: both {} and {} exist",
            xml.display(),
            json.display()
        );
        xml
    } else {
        ensure!(
            exists(&json)?,
            "missing detail {name}: expected {} or {}",
            xml.display(),
            json.display()
        );
        json
    };
    let source = directory.join(&path);
    // Unsaved text of the detail replaces the file on disk.
    let bytes = match (candidate, drafts.and_then(|drafts| drafts.get(&source))) {
        (Some((id, data)), _) if id == name => Cow::Borrowed(data),
        (_, Some(draft)) => Cow::Borrowed(&**draft),
        _ => Cow::Owned(
            fs::read(&source).with_context(|| format!("read detail {}", path.display()))?,
        ),
    };
    let authored = if path.extension().is_some_and(|ext| ext == "xml") {
        super::xml::decode(&bytes)
    } else {
        serde_json::from_slice(&bytes).map_err(anyhow::Error::from)
    }
    .with_context(|| format!("parse detail {}", path.display()))?;
    Ok(DetailFile {
        path,
        source,
        kind,
        authored,
    })
}

pub(super) fn detail<T: serde::de::DeserializeOwned>(
    file: Option<&DetailFile>,
    placement_fields: &[(&str, u64)],
) -> Result<T> {
    let file = file.context("missing leaf definition")?;
    let path = &file.path;
    let mut value = file.authored.clone();
    let fields = value.as_object_mut().context("expected a detail object")?;
    for &(field, number) in placement_fields {
        ensure!(
            !fields.contains_key(field),
            "{}: {field} belongs to the row that places it",
            path.display()
        );
        fields.insert(field.into(), number.into());
    }
    serde_json::from_value(value).with_context(|| format!("invalid detail {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::{move_placement, reorder_placement, trim_placement};

    const ATLAS: &str = concat!(
        "composition fps 24/1 size 960x540\n",
        "[0,64) V1 survey\n",
        "[0,56) V2 transmission  # badge\n",
        "[0,128) A1 score\n",
        "[64,128) V1 analysis\n",
        "[128,192) V1 survey\n",
        "  [0,12) CAM wide\n",
        "  [12,64) CAM detail\n",
        "[128,192) V2 transmission\n",
        "[128,192) A1 reprise\n",
    );

    fn slide(source: &str, occurrence: &str, start: u32) -> (String, String) {
        let moved = move_placement(source.as_bytes(), occurrence, start).unwrap();
        (String::from_utf8(moved.bytes).unwrap(), moved.path)
    }

    #[test]
    fn a_media_row_keeps_its_quotes_through_every_edit() {
        let source = concat!(
            "composition fps 24/1 size 960x540\n",
            "[0,64) V1 survey\n",
            "[8,56) A1 \"assets/take #2 final.wav\"  # \"temp\" music\n",
            "[64,128) V1 footage/harbour.mov in 12\n",
        );
        // The comment starts at the first `#` outside the quotes.
        let (text, path) = slide(source, "A1:take #2 final.wav@8", 20);
        assert_eq!(path, "A1:take #2 final.wav@20");
        assert!(text.contains("[20,68) A1 \"assets/take #2 final.wav\"  # \"temp\" music\n"));
        let trimmed = super::trim_start(source.as_bytes(), "A1:take #2 final.wav@8", 12).unwrap();
        let text = String::from_utf8(trimmed.bytes).unwrap();
        assert!(text.contains("[12,56) A1 \"assets/take #2 final.wav\" in 4  # \"temp\" music\n"));
        let moved = super::move_to_track(source.as_bytes(), "A1:take #2 final.wav@8", 8, "A3");
        let text = String::from_utf8(moved.unwrap().bytes).unwrap();
        assert!(text.contains("[8,56) A3 \"assets/take #2 final.wav\"  # \"temp\" music\n"));
        // A movie is reordered and trimmed like any shot.
        let (text, _) = reorder(source, "V1:harbour.mov@64", 0);
        assert!(text.contains("[0,64) V1 footage/harbour.mov in 12\n"));
        for (row, complaint) in [
            ("[0,4) V1 \"a.mov", "closing quote"),
            ("[0,4) V1 a\"b.mov", "invalid media path"),
            ("[0,4) V1 survey.xml", "named without an extension"),
            (
                "[0,4) V1 shots/composition.n4",
                "named without an extension",
            ),
            ("[0,4) V1 my survey", "optional 'in <frames>'"),
        ] {
            let error = super::placement(1, row).err().expect(row);
            assert!(format!("{error:#}").contains(complaint), "{row}: {error:#}");
        }
    }

    #[test]
    fn a_slide_rewrites_one_interval_and_keeps_the_rest_of_the_row() {
        let (text, path) = slide(ATLAS, "A1:reprise@128", 140);
        assert_eq!(path, "A1:reprise@140");
        assert_eq!(
            text,
            ATLAS.replace("[128,192) A1 reprise", "[140,204) A1 reprise")
        );
        // A row that names its file by a path keeps the path.
        let shared = ATLAS.replace("V2 transmission  # badge", "V2 ../shared/badge  # badge");
        let (text, path) = slide(&shared, "V2:badge@0", 0);
        assert_eq!(
            (text.as_str(), path.as_str()),
            (shared.as_str(), "V2:badge@0")
        );
        let (text, path) = slide(&shared, "V2:badge@0", 8);
        assert_eq!(path, "V2:badge@8");
        assert!(text.contains("[8,64) V2 ../shared/badge  # badge\n"));
    }

    #[test]
    fn a_slide_past_a_sibling_reorders_the_row_with_its_comment() {
        let (text, _) = slide(ATLAS, "V2:transmission@0", 4);
        assert_eq!(
            text,
            ATLAS.replace(
                "[0,56) V2 transmission  # badge\n[0,128) A1 score\n",
                "[0,128) A1 score\n[4,60) V2 transmission  # badge\n"
            )
        );
        // Past a shot and its camera cuts, to the end of the file.
        let (text, path) = slide(ATLAS, "V2:transmission@0", 130);
        assert_eq!(path, "V2:transmission@130");
        assert!(text.ends_with("[128,192) A1 reprise\n[130,186) V2 transmission  # badge\n"));
        assert!(!text.contains("[0,56)"));
        // Back to the front, leading comment included.
        let commented = ATLAS.replace(
            "[128,192) A1 reprise",
            "# reprise cue\n[128,192) A1 reprise",
        );
        let (text, _) = slide(&commented, "A1:reprise@128", 0);
        assert!(
            text.contains(
                "[0,128) A1 score\n# reprise cue\n[0,64) A1 reprise\n[64,128) V1 analysis"
            )
        );
        assert!(text.ends_with("[128,192) V2 transmission\n"));
    }

    #[test]
    fn a_slide_preserves_line_endings_and_an_unterminated_last_line() {
        let windows = ATLAS.replace('\n', "\r\n");
        let (text, _) = slide(&windows, "V2:transmission@0", 130);
        assert!(text.ends_with("[128,192) A1 reprise\r\n[130,186) V2 transmission  # badge\r\n"));
        assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
        let open = ATLAS.trim_end();
        let (text, _) = slide(open, "A1:reprise@128", 0);
        assert!(text.ends_with("[128,192) V2 transmission"));
        assert!(text.contains("[0,64) A1 reprise\n"));
        let (text, _) = slide(open, "V2:transmission@0", 130);
        assert!(text.ends_with("[128,192) A1 reprise\n[130,186) V2 transmission  # badge"));
    }

    fn reorder(source: &str, occurrence: &str, index: usize) -> (String, Vec<(String, String)>) {
        let moved = reorder_placement(source.as_bytes(), occurrence, index).unwrap();
        assert_eq!(
            moved
                .renamed
                .iter()
                .find(|(old, _)| old == occurrence)
                .unwrap()
                .1,
            moved.path
        );
        (String::from_utf8(moved.bytes).unwrap(), moved.renamed)
    }

    fn pairs(renamed: &[(&str, &str)]) -> Vec<(String, String)> {
        renamed
            .iter()
            .map(|&(old, new)| (old.to_owned(), new.to_owned()))
            .collect()
    }

    #[test]
    fn a_reordered_shot_takes_its_camera_cuts_and_the_others_keep_their_time() {
        let (text, renamed) = reorder(ATLAS, "V1:analysis@64", 0);
        assert_eq!(
            text,
            concat!(
                "composition fps 24/1 size 960x540\n",
                "[0,64) V1 analysis\n",
                "[0,56) V2 transmission  # badge\n",
                "[0,128) A1 score\n",
                "[64,128) V1 survey\n",
                "[128,192) V1 survey\n",
                "  [0,12) CAM wide\n",
                "  [12,64) CAM detail\n",
                "[128,192) V2 transmission\n",
                "[128,192) A1 reprise\n",
            )
        );
        assert_eq!(
            renamed,
            pairs(&[
                ("V1:survey@0", "V1:survey@64"),
                ("V1:analysis@64", "V1:analysis@0"),
                ("V1:survey@128", "V1:survey@128"),
            ])
        );
        // Moving it back restores the original text.
        assert_eq!(reorder(&text, "V1:analysis@0", 1).0, ATLAS);

        // Two uses of one file trade addresses, and the camera cuts follow their shot.
        let (text, renamed) = reorder(ATLAS, "V1:survey@128", 0);
        assert!(text.starts_with(concat!(
            "composition fps 24/1 size 960x540\n",
            "[0,64) V1 survey\n",
            "  [0,12) CAM wide\n",
            "  [12,64) CAM detail\n",
            "[0,56) V2 transmission  # badge\n",
            "[0,128) A1 score\n",
            "[64,128) V1 survey\n",
            "[128,192) V1 analysis\n",
        )));
        assert_eq!(
            renamed,
            pairs(&[
                ("V1:survey@0", "V1:survey@64"),
                ("V1:analysis@64", "V1:analysis@128"),
                ("V1:survey@128", "V1:survey@0"),
            ])
        );
        let (same, renamed) = reorder(ATLAS, "V1:survey@128", 2);
        assert_eq!(same, ATLAS);
        assert!(renamed.iter().all(|(old, new)| old == new));
    }

    #[test]
    fn shots_of_different_lengths_tile_the_index_and_lines_between_blocks_stay() {
        let source = concat!(
            "composition fps 30/1 size 64x36\r\n",
            "# the opener\r\n",
            "[0,10) V1 short\r\n",
            "\r\n",
            "[4,8) V2 badge\r\n",
            "[10,40) V1 long  # held\r\n",
            "  [0,30) CAM wide",
        );
        let (text, renamed) = reorder(source, "V1:long@10", 0);
        // The last line of the file keeps its missing line ending wherever it lands.
        assert_eq!(
            text,
            concat!(
                "composition fps 30/1 size 64x36\r\n",
                "[0,30) V1 long  # held\r\n",
                "  [0,30) CAM wide\r\n",
                "\r\n",
                "[4,8) V2 badge\r\n",
                "# the opener\r\n",
                "[30,40) V1 short",
            )
        );
        assert_eq!(
            renamed,
            pairs(&[("V1:short@0", "V1:short@30"), ("V1:long@10", "V1:long@0"),])
        );
        for (occurrence, index) in [("V1:long@10", 2), ("V2:badge@4", 0), ("V1:none@0", 0)] {
            assert!(reorder_placement(source.as_bytes(), occurrence, index).is_err());
        }
    }

    #[test]
    fn a_gap_keeps_its_place_among_reordered_shots() {
        // Five black frames lie between `a` and `b`, and two before `a`.
        let source = concat!(
            "composition fps 30/1 size 64x36\n",
            "[2,12) V1 a\n",
            "[17,27) V1 b\n",
            "[27,47) V1 c\n",
        );
        // `c` goes to the front: it lands before `a`, after the gap that leads the film.
        let (text, _) = reorder(source, "V1:c@27", 0);
        assert_eq!(
            text,
            concat!(
                "composition fps 30/1 size 64x36\n",
                "[2,22) V1 c\n",
                "[22,32) V1 a\n",
                "[37,47) V1 b\n",
            )
        );
        // `a` goes to the end. The space it leaves closes, and both gaps stay in order.
        let (text, _) = reorder(source, "V1:a@2", 2);
        assert_eq!(
            text,
            concat!(
                "composition fps 30/1 size 64x36\n",
                "[7,17) V1 b\n",
                "[17,37) V1 c\n",
                "[37,47) V1 a\n",
            )
        );
    }

    #[test]
    fn a_trim_rewrites_only_the_end_of_an_overlay_or_sound_row() {
        let trim = |occurrence, end| {
            let trimmed = trim_placement(ATLAS.as_bytes(), occurrence, end).unwrap();
            assert_eq!(
                (trimmed.path.as_str(), trimmed.renamed.len()),
                (occurrence, 0)
            );
            String::from_utf8(trimmed.bytes).unwrap()
        };
        assert_eq!(
            trim("V2:transmission@0", 40),
            ATLAS.replace(
                "[0,56) V2 transmission  # badge",
                "[0,40) V2 transmission  # badge"
            )
        );
        assert_eq!(trim("A1:score@0", 128), ATLAS);
        for (occurrence, end) in [("A1:reprise@128", 128), ("A1:none@0", 4)] {
            assert!(trim_placement(ATLAS.as_bytes(), occurrence, end).is_err());
        }
    }

    #[test]
    fn every_rewrite_keeps_the_in_point_of_a_row() {
        let source = concat!(
            "composition fps 30/1 size 64x36\n",
            "[0,10) V1 short in 5  # late start\n",
            "[2,8) V2 badge in 3\n",
            "[10,40) V1 long\n",
        );
        let text = |moved: super::MovedPlacement| String::from_utf8(moved.bytes).unwrap();
        assert!(
            text(move_placement(source.as_bytes(), "V2:badge@2", 20).unwrap())
                .ends_with("[10,40) V1 long\n[20,26) V2 badge in 3\n")
        );
        assert!(
            text(trim_placement(source.as_bytes(), "V2:badge@2", 6).unwrap())
                .contains("[2,6) V2 badge in 3\n")
        );
        assert_eq!(
            text(reorder_placement(source.as_bytes(), "V1:short@0", 1).unwrap()),
            concat!(
                "composition fps 30/1 size 64x36\n",
                "[0,30) V1 long\n",
                "[2,8) V2 badge in 3\n",
                "[30,40) V1 short in 5  # late start\n",
            )
        );
    }

    fn text(moved: super::MovedPlacement) -> String {
        String::from_utf8(moved.bytes).unwrap()
    }

    #[test]
    fn track_names_have_one_spelling_and_a_kind() {
        use super::{Lane, lane};
        assert_eq!(lane("V1"), Some(Lane::Picture));
        assert_eq!(lane("V2"), Some(Lane::Overlay(2)));
        assert_eq!(lane("V12"), Some(Lane::Overlay(12)));
        assert_eq!(lane("A1"), Some(Lane::Sound(1)));
        assert_eq!(lane("A3"), Some(Lane::Sound(3)));
        assert_eq!(lane("CAM"), Some(Lane::Camera));
        for name in ["V0", "V02", "A0", "V", "A", "V+2", "B1", "v2", "V2x", ""] {
            assert_eq!(lane(name), None, "{name}");
        }
    }

    #[test]
    fn a_front_trim_moves_the_start_and_the_in_point_together() {
        // Eight frames off the front: what remains plays on the same film frames.
        let moved = super::trim_start(ATLAS.as_bytes(), "V2:transmission@0", 8).unwrap();
        assert_eq!(moved.path, "V2:transmission@8");
        assert_eq!(
            moved.renamed,
            pairs(&[("V2:transmission@0", "V2:transmission@8")])
        );
        // The row now starts later than the score, so it follows it.
        let trimmed = text(moved);
        assert_eq!(
            trimmed,
            ATLAS.replace(
                "[0,56) V2 transmission  # badge\n[0,128) A1 score\n",
                "[0,128) A1 score\n[8,56) V2 transmission in 8  # badge\n"
            )
        );
        // Back out again: the in-point returns to nothing and leaves the row as it was.
        let back = super::trim_start(trimmed.as_bytes(), "V2:transmission@8", 0).unwrap();
        assert!(text(back).contains("[0,56) V2 transmission  # badge\n"));
        // A placement has nothing before its first frame.
        let error = super::trim_start(ATLAS.as_bytes(), "A1:reprise@128", 120).err();
        assert!(format!("{:#}", error.unwrap()).contains("nothing before its first frame"));
        let late = ATLAS.replace("A1 reprise", "A1 reprise in 20");
        let earlier = super::trim_start(late.as_bytes(), "A1:reprise@128", 120).unwrap();
        assert!(text(earlier).contains("[120,192) A1 reprise in 12\n"));
    }

    #[test]
    fn a_roll_moves_one_cut_and_keeps_every_picture_on_its_frame() {
        // The cut at 128 moves to 140. The analysis runs on, the survey starts later
        // into itself, and its camera cuts stay on the film frames they had.
        let moved = super::roll_cut(ATLAS.as_bytes(), "V1:analysis@64", 140).unwrap();
        assert_eq!(moved.path, "V1:analysis@64");
        assert_eq!(
            moved.renamed,
            pairs(&[
                ("V1:survey@128/CAM:detail@12", "V1:survey@140/CAM:detail@0"),
                ("V1:survey@128", "V1:survey@140"),
            ])
        );
        assert_eq!(
            text(moved),
            concat!(
                "composition fps 24/1 size 960x540\n",
                "[0,64) V1 survey\n",
                "[0,56) V2 transmission  # badge\n",
                "[0,128) A1 score\n",
                "[64,140) V1 analysis\n",
                "[128,192) V2 transmission\n",
                "[128,192) A1 reprise\n",
                "[140,192) V1 survey in 12\n",
                "  [0,52) CAM detail\n",
            )
        );
        // Earlier is possible only into frames the later shot has before its start.
        assert!(super::roll_cut(ATLAS.as_bytes(), "V1:analysis@64", 120).is_err());
        let late = ATLAS.replace("[128,192) V1 survey", "[128,192) V1 survey in 10");
        let earlier = text(super::roll_cut(late.as_bytes(), "V1:analysis@64", 120).unwrap());
        assert!(earlier.contains(concat!(
            "[64,120) V1 analysis\n",
            "[120,192) V1 survey in 2\n",
            "  [0,20) CAM wide\n",
            "  [20,72) CAM detail\n",
        )));
        // Where no shot follows, there is no cut to roll.
        assert!(super::roll_cut(ATLAS.as_bytes(), "V1:survey@128", 150).is_err());
        assert!(super::roll_cut(ATLAS.as_bytes(), "V1:analysis@64", 192).is_err());
    }

    #[test]
    fn a_shot_trims_into_a_gap_with_its_camera_cuts() {
        let shorter = trim_placement(ATLAS.as_bytes(), "V1:survey@128", 150).unwrap();
        assert!(text(shorter).ends_with(concat!(
            "[128,150) V1 survey\n",
            "  [0,12) CAM wide\n",
            "  [12,22) CAM detail\n",
            "[128,192) V2 transmission\n",
            "[128,192) A1 reprise\n",
        )));
        let gone = text(trim_placement(ATLAS.as_bytes(), "V1:survey@128", 138).unwrap());
        assert!(gone.contains("[128,138) V1 survey\n  [0,10) CAM wide\n[128,192) V2"));
        // A front trim opens a gap before the shot.
        let later = text(super::trim_start(ATLAS.as_bytes(), "V1:analysis@64", 70).unwrap());
        assert!(later.contains("[0,128) A1 score\n[70,128) V1 analysis in 6\n"));
    }

    #[test]
    fn a_ripple_trims_a_shot_and_the_film_after_it_follows() {
        use super::{Side, ripple_trim};
        // The first shot ends eight frames early. Every later shot closes up, and what
        // starts after it comes along. The score starts under the first shot and stays.
        let moved = ripple_trim(ATLAS.as_bytes(), "V1:survey@0", Side::End, 56).unwrap();
        assert_eq!(moved.path, "V1:survey@0");
        assert_eq!(
            text(moved),
            concat!(
                "composition fps 24/1 size 960x540\n",
                "[0,56) V1 survey\n",
                "[0,56) V2 transmission  # badge\n",
                "[0,128) A1 score\n",
                "[56,120) V1 analysis\n",
                "[120,184) V1 survey\n",
                "  [0,12) CAM wide\n",
                "  [12,64) CAM detail\n",
                "[120,184) V2 transmission\n",
                "[120,184) A2 reprise\n",
            )
        );
        // The reprise would have run into the score on A1, so it came to rest on A2.
        // Longer again by the same amount puts every interval back.
        let shorter = ripple_trim(ATLAS.as_bytes(), "V1:survey@0", Side::End, 56).unwrap();
        let back = text(ripple_trim(&shorter.bytes, "V1:survey@0", Side::End, 64).unwrap());
        assert_eq!(back, ATLAS.replace("A1 reprise", "A2 reprise"));

        // The middle shot loses its first ten frames. It still starts at 64, shows
        // itself from ten frames in, and the film after it moves ten frames earlier.
        let head = ripple_trim(ATLAS.as_bytes(), "V1:analysis@64", Side::Start, 74).unwrap();
        assert_eq!(
            head.renamed,
            pairs(&[
                ("V1:survey@128/CAM:wide@0", "V1:survey@118/CAM:wide@0"),
                ("V1:survey@128/CAM:detail@12", "V1:survey@118/CAM:detail@12"),
                ("V1:survey@128", "V1:survey@118"),
                ("V2:transmission@128", "V2:transmission@118"),
                ("A1:reprise@128", "A2:reprise@118"),
            ])
        );
        let head = text(head);
        assert!(head.contains("[64,118) V1 analysis in 10\n[118,182) V1 survey\n"));
        assert!(head.contains("[118,182) V2 transmission\n[118,182) A2 reprise\n"));
        // An overlay that starts inside the trimmed shot goes with its picture,
        // and no earlier than the shot.
        let inside = ATLAS.replace(
            "[128,192) V1 survey\n",
            "[70,90) V2 note\n[100,110) V3 late\n[128,192) V1 survey\n",
        );
        let trimmed =
            text(ripple_trim(inside.as_bytes(), "V1:analysis@64", Side::Start, 74).unwrap());
        assert!(
            trimmed.contains("[64,84) V2 note\n[90,100) V3 late\n"),
            "{trimmed}"
        );

        // Only a shot ripples, and it keeps at least one frame.
        assert!(ripple_trim(ATLAS.as_bytes(), "V2:transmission@0", Side::End, 40).is_err());
        assert!(ripple_trim(ATLAS.as_bytes(), "V1:survey@0", Side::End, 0).is_err());
        assert!(ripple_trim(ATLAS.as_bytes(), "V1:analysis@64", Side::Start, 128).is_err());
        // Earlier than its first frame there is nothing to show.
        assert!(ripple_trim(ATLAS.as_bytes(), "V1:analysis@64", Side::Start, 60).is_err());
    }

    #[test]
    fn an_overlay_or_a_sound_moves_to_another_track_of_its_kind() {
        let moved = super::move_to_track(ATLAS.as_bytes(), "V2:transmission@0", 100, "V3").unwrap();
        assert_eq!(moved.path, "V3:transmission@100");
        assert_eq!(
            moved.renamed,
            pairs(&[("V2:transmission@0", "V3:transmission@100")])
        );
        let hopped = text(moved);
        assert!(hopped.contains("[64,128) V1 analysis\n[100,156) V3 transmission  # badge\n"));
        // The same track is a slide, and a track of another kind is refused.
        let same = super::move_to_track(ATLAS.as_bytes(), "V2:transmission@0", 4, "V2").unwrap();
        assert_eq!(text(same), slide(ATLAS, "V2:transmission@0", 4).0);
        for track in ["A1", "V1", "CAM", "V0"] {
            assert!(super::move_to_track(ATLAS.as_bytes(), "V2:transmission@0", 4, track).is_err());
        }
        let sound = super::move_to_track(ATLAS.as_bytes(), "A1:reprise@128", 128, "A2").unwrap();
        assert!(text(sound).ends_with("[128,192) A2 reprise\n"));
    }

    #[test]
    fn only_overlay_and_sound_rows_slide_and_no_edit_is_nested_by_indenting() {
        for occurrence in ["V1:survey@0", "V1:survey@128/CAM:detail@12", "V2:missing@0"] {
            assert!(move_placement(ATLAS.as_bytes(), occurrence, 4).is_err());
        }
        assert!(move_placement(ATLAS.as_bytes(), "V2:transmission@0", u32::MAX).is_err());
        let indented = ATLAS.replace(
            "[64,128) V1 analysis\n",
            "[64,128) V1 analysis\n  [0,64) V1 sounding\n",
        );
        let Err(error) = move_placement(indented.as_bytes(), "V2:transmission@0", 4) else {
            panic!("an indented edit is not part of the grammar");
        };
        assert!(format!("{error:#}").contains("by placing a composition folder"));
    }
}
