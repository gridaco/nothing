//! The rows of a composition index: their grammar, the leaf files they place,
//! and the edits that rewrite a row and keep the rest of the text.
use super::{Detail, DetailFile, FrameRate};
use crate::inspect::Placement as InspectedPlacement;
use anyhow::{Context, Result, bail, ensure};
use std::{borrow::Cow, collections::HashMap, fs, path::Path};

use n4_format::index::{self, MarkerSite, MarkerSpan, MarkerTime, reference};
pub use n4_format::index::{Lane, is_media, lane, leaf_name, set_track_enabled};
pub(super) use n4_format::index::{
    Placement, composition_header, lines, placement, take_track_directives,
};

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
    markers: Vec<MarkerSite>,
    marker_ends: HashMap<usize, usize>,
    fps: (u32, u32),
}

impl<'a> IndexRows<'a> {
    fn read(bytes: &'a [u8]) -> Result<Self> {
        let source = std::str::from_utf8(bytes)?;
        let mut code = lines(source).peekable();
        let header_line = code.next().context("the index is empty")?;
        let fps = composition_header(header_line.code)
            .with_context(|| format!("line {}", header_line.number))?
            .fps;
        take_track_directives(&mut code)?;
        let markers = index::read_markers(source)?;
        let marker_ends = markers
            .iter()
            .filter_map(|site| Some((site.placement_line?, site.line)))
            .collect();
        let mut scope: Vec<String> = Vec::new();
        let mut rows = Vec::new();
        for line in code {
            if line.is_marker() {
                continue;
            }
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
            markers,
            marker_ends,
            fps,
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

    /// The exclusive line index after a row and all its attached metadata.
    fn block_end(&self, row: usize) -> usize {
        let line = self.rows[row].0.line;
        let last_child = self.rows[row + 1..]
            .iter()
            .take_while(|(child, _)| child.depth > self.rows[row].0.depth)
            .last()
            .map_or(line, |(child, _)| child.line);
        last_child.max(self.marker_ends.get(&line).copied().unwrap_or(line))
    }

    fn with_span(&self, row: usize, start: u32, end: u32) -> Result<String> {
        let (row, _) = &self.rows[row];
        index::rewrite_span(self.raws[row.line - 1], row.depth, [start, end])
    }

    fn join(&self, lines: &[&str]) -> Vec<u8> {
        index::join(self.source, lines)
    }
}

#[cfg(feature = "host-audio")]
pub(crate) struct MarkerOwner {
    occurrence: String,
    // An occurrence contains only the leaf name of a source path.
    reference: std::path::PathBuf,
}

#[cfg(feature = "host-audio")]
impl MarkerOwner {
    pub(crate) fn at_line(bytes: &[u8], line: usize) -> Result<Self> {
        let table = IndexRows::read(bytes)?;
        let (row, occurrence) = table
            .rows
            .into_iter()
            .find(|(row, _)| row.line == line && row.depth == 0)
            .with_context(|| format!("no owning placement on line {line}"))?;
        Ok(Self {
            occurrence,
            reference: super::normalize(Path::new(row.name)),
        })
    }

    pub(crate) fn resolve_line(&self, bytes: &[u8]) -> Result<usize> {
        let table = IndexRows::read(bytes)?;
        let row = &table.rows[table.find(&self.occurrence)?].0;
        ensure!(row.depth == 0, "expected an owning placement");
        ensure!(
            super::normalize(Path::new(row.name)) == self.reference,
            "owning placement {:?} now references a different source",
            self.occurrence
        );
        Ok(row.line)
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
    fn rewritten(
        &self,
        row: usize,
        span: [u32; 2],
        track: Option<&str>,
        inpoint: u32,
    ) -> Result<String> {
        let raw = self.raws[self.rows[row].0.line - 1];
        index::rewrite_row(raw, span, track, inpoint)
    }

    /// Rewrite rows and the camera cuts beneath them, take the `removed` rows
    /// out with theirs, and put the rows back in time-first order. Blocks of
    /// rows trade places; the lines between two blocks stay where they are. A
    /// row whose start changed follows the rows that already start on its new frame.
    fn arrange(&self, changes: &[Change], removed: &[usize]) -> Result<MovedPlacement> {
        self.arrange_rewriting_markers(changes, removed, HashMap::new())
    }

    fn arrange_rewriting_markers(
        &self,
        changes: &[Change],
        removed: &[usize],
        mut lines: HashMap<usize, Option<String>>,
    ) -> Result<MovedPlacement> {
        let (rows, raws) = (&self.rows, &self.raws);
        let siblings: Vec<usize> = (0..rows.len())
            .filter(|&row| rows[row].0.depth == 0)
            .collect();
        let children =
            |row: usize| (row + 1..rows.len()).take_while(|&child| rows[child].0.depth > 0);
        // A line maps to its new text, or to nothing where a camera cut is gone.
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

        let blocks: Vec<std::ops::Range<usize>> = siblings
            .iter()
            .map(|&row| self.block_start(row)..self.block_end(row))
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
        let line_text = |at: usize| match lines.get(&at) {
            Some(text) => text.as_deref(),
            None => Some(raws[at]),
        };
        let mut line = 0;
        for (slot, block) in blocks.iter().enumerate() {
            output.extend((line..block.start).filter_map(line_text));
            line = block.end;
            if removed.contains(&siblings[arranged[slot]]) {
                continue;
            }
            output.extend(blocks[arranged[slot]].clone().filter_map(line_text));
        }
        output.extend((line..raws.len()).filter_map(line_text));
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

    let block = table.block_start(index)..table.block_end(index);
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
    moved.extend(&raws[at + 1..block.end]);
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
    let blocks: Vec<std::ops::Range<usize>> = siblings
        .iter()
        .map(|&row| table.block_start(row)..table.block_end(row))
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
    let mut shots: Vec<(u32, u32)> = removed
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
    shots.sort_unstable();
    let marker_lines = if close {
        table.rewrite_ruler_markers(|marker| remove_marker_time(marker, &shots, table.fps))?
    } else {
        HashMap::new()
    };
    let arranged = table.arrange_rewriting_markers(&changes, &removed, marker_lines)?;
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
    let mut marker_lines = HashMap::new();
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
                marker_lines = table.rewrite_ruler_markers(|marker| {
                    insert_marker_time(marker, at, shot.length, table.fps).map(Some)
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
                            tail.extend(table.split_overwrite_markers(
                                row,
                                at,
                                until,
                                &mut marker_lines,
                            )?);
                        }
                    }
                }
            }
        }
    }
    let arranged = table.arrange_rewriting_markers(&changes, &removed, marker_lines)?;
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
        let line = index::write_row(0, span, &track, &row.target, row.inpoint);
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
        let head = from - row.start;
        let length = row.end - from;
        let inpoint = row.inpoint.checked_add(head).context("in-point overflow")?;
        let mut lines = vec![index::write_row_with_reference(
            0,
            [from, row.end],
            "V1",
            index::written_reference(raw)?,
            inpoint,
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
                .map(|(start, end, camera)| index::write_row(1, [start, end], "CAM", camera, 0)),
        );
        Ok(lines)
    }
}

impl IndexRows<'_> {
    fn rewrite_ruler_markers(
        &self,
        change: impl Fn(MarkerSpan) -> Result<Option<MarkerSpan>>,
    ) -> Result<HashMap<usize, Option<String>>> {
        let mut lines = HashMap::new();
        for site in self
            .markers
            .iter()
            .filter(|site| site.placement_line.is_none())
        {
            let line = site.line - 1;
            match change(site.marker.span)? {
                Some(span) if span != site.marker.span => {
                    let mut marker = site.marker.clone();
                    marker.span = span;
                    lines.insert(line, Some(index::rewrite_marker(self.raws[line], &marker)?));
                }
                None => {
                    lines.insert(line, None);
                }
                _ => {}
            }
        }
        Ok(lines)
    }

    /// Keep the metadata on both surviving sides of an overwrite. Shared source
    /// cues are evaluated from their definitions and have no lines to rewrite.
    fn split_overwrite_markers(
        &self,
        row: &Placement<'_>,
        from: u32,
        until: u32,
        left_lines: &mut HashMap<usize, Option<String>>,
    ) -> Result<Vec<String>> {
        let on_source = |frame: u32| -> Result<MarkerTime> {
            let frame = row
                .inpoint
                .checked_add(frame - row.start)
                .context("marker partition exceeds the source clock")?;
            Ok(MarkerTime::Frames { frame })
        };
        let left_end = on_source(from)?;
        let right_start = on_source(until)?;
        let before = |a: MarkerTime, b: MarkerTime| a.compare(b, self.fps).is_lt();
        let mut ids: std::collections::HashSet<String> = self
            .markers
            .iter()
            .map(|site| site.marker.id.clone())
            .collect();
        let mut right_lines = Vec::new();
        for site in self
            .markers
            .iter()
            .filter(|site| site.placement_line == Some(row.line))
        {
            let (left, right) = match site.marker.span {
                point @ MarkerSpan::Point { at } => (
                    before(at, left_end).then_some(point),
                    (!before(at, right_start)).then_some(point),
                ),
                MarkerSpan::Range { start, end } => (
                    before(start, left_end).then(|| MarkerSpan::Range {
                        start,
                        end: if before(left_end, end) { left_end } else { end },
                    }),
                    before(right_start, end).then(|| MarkerSpan::Range {
                        start: if before(start, right_start) {
                            right_start
                        } else {
                            start
                        },
                        end,
                    }),
                ),
            };
            let line = site.line - 1;
            let raw = self.raws[line];
            let mut marker = site.marker.clone();
            if let Some(span) = left {
                if span != marker.span {
                    marker.span = span;
                    left_lines.insert(line, Some(index::rewrite_marker(raw, &marker)?));
                }
            } else {
                left_lines.insert(line, None);
            }
            if let Some(span) = right {
                marker.span = span;
                if left.is_some() {
                    marker.id = (2..)
                        .map(|n| format!("{}-{n}", site.marker.id))
                        .find(|name| ids.insert(name.clone()))
                        .expect("available marker ID");
                }
                right_lines.push(index::rewrite_marker(raw, &marker)?);
            }
        }
        Ok(right_lines)
    }
}

fn shift_marker_time(time: MarkerTime, frames: i64, fps: (u32, u32)) -> Result<MarkerTime> {
    if frames == 0 {
        return Ok(time);
    }
    match time {
        MarkerTime::Frames { frame } => Ok(MarkerTime::Frames {
            frame: u32::try_from(i64::from(frame) + frames)
                .context("marker time exceeds the frame clock")?,
        }),
        MarkerTime::Seconds {
            numerator,
            denominator,
        } => {
            ensure!(fps.0 > 0 && fps.1 > 0, "invalid marker frame rate");
            let (fps_numerator, fps_denominator) = (u128::from(fps.0), u128::from(fps.1));
            let original = u128::from(numerator) * fps_numerator;
            let offset =
                u128::from(frames.unsigned_abs()) * fps_denominator * u128::from(denominator);
            let updated = if frames > 0 {
                original.checked_add(offset)
            } else {
                original.checked_sub(offset)
            }
            .context("marker time exceeds the timeline clock")?;
            let scale = u128::from(denominator) * fps_numerator;
            let (mut gcd, mut remainder) = (scale, updated % scale);
            while remainder != 0 {
                (gcd, remainder) = (remainder, gcd % remainder);
            }
            let shifted = MarkerTime::Seconds {
                numerator: u64::try_from(updated / gcd)
                    .context("marker time exceeds the supported precision")?,
                denominator: u64::try_from(scale / gcd)
                    .context("marker time exceeds the supported precision")?,
            };
            shifted.validate()?;
            Ok(shifted)
        }
    }
}

fn insert_marker_time(
    span: MarkerSpan,
    at: u32,
    frames: u32,
    fps: (u32, u32),
) -> Result<MarkerSpan> {
    let boundary = MarkerTime::Frames { frame: at };
    let shift = |time| shift_marker_time(time, i64::from(frames), fps);
    match span {
        MarkerSpan::Point { at } if !at.compare(boundary, fps).is_lt() => {
            Ok(MarkerSpan::Point { at: shift(at)? })
        }
        MarkerSpan::Range { start, end } => Ok(MarkerSpan::Range {
            start: if start.compare(boundary, fps).is_lt() {
                start
            } else {
                shift(start)?
            },
            end: if end.compare(boundary, fps).is_gt() {
                shift(end)?
            } else {
                end
            },
        }),
        _ => Ok(span),
    }
}

fn remove_marker_time(
    span: MarkerSpan,
    removed: &[(u32, u32)],
    fps: (u32, u32),
) -> Result<Option<MarkerSpan>> {
    let remap = |time: MarkerTime| -> Result<(MarkerTime, bool)> {
        let mut offset = 0u32;
        for &(start, end) in removed {
            match time.compare(MarkerTime::Frames { frame: start }, fps) {
                std::cmp::Ordering::Less => break,
                std::cmp::Ordering::Equal => {
                    return Ok((shift_marker_time(time, -i64::from(offset), fps)?, true));
                }
                std::cmp::Ordering::Greater => {}
            }
            if time.compare(MarkerTime::Frames { frame: end }, fps).is_lt() {
                return Ok((
                    MarkerTime::Frames {
                        frame: start - offset,
                    },
                    true,
                ));
            }
            offset += end - start;
        }
        Ok((shift_marker_time(time, -i64::from(offset), fps)?, false))
    };
    Ok(match span {
        MarkerSpan::Point { at } => {
            let (at, covered) = remap(at)?;
            (!covered).then_some(MarkerSpan::Point { at })
        }
        MarkerSpan::Range { start, end } => {
            let (start, _) = remap(start)?;
            let (end, _) = remap(end)?;
            start
                .compare(end, fps)
                .is_lt()
                .then_some(MarkerSpan::Range { start, end })
        }
    })
}

/// The rate, the size and the length an index states, without reading what it places.
pub fn index_extent(bytes: &[u8]) -> Result<(FrameRate, [u32; 2], u32)> {
    let table = IndexRows::read(bytes)?;
    let first = lines(table.source).next().context("the index is empty")?;
    let header = composition_header(first.code)?;
    let length = table.rows.iter().map(|(row, _)| row.end).max();
    Ok((
        FrameRate(header.fps.0, header.fps.1),
        header.size,
        length.unwrap_or(0),
    ))
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OverlayDetail {
    pub(super) graphics: Vec<crate::graphics::Graphic>,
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
        n4_format::xml::decode(&bytes)
    } else {
        serde_json::from_slice(&bytes).map_err(anyhow::Error::from)
    }
    .with_context(|| format!("parse detail {}", path.display()))?;
    Ok(DetailFile {
        path,
        source,
        kind,
        authored: authored.into(),
    })
}

pub(super) fn detail<T: serde::de::DeserializeOwned>(
    file: Option<&DetailFile>,
    placement_fields: &[(&str, u64)],
) -> Result<T> {
    let file = file.context("missing leaf definition")?;
    let path = &file.path;
    let mut value = (*file.authored).clone();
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

    #[test]
    fn a_slide_carries_placement_markers_but_leaves_the_ruler() {
        let source = concat!(
            "composition fps 24/1 size 960x540\n",
            "[0,24) V1 opening\n",
            "[4,16) V2 badge in 8\n",
            "  marker source-cue at 9f\n",
            "marker ruler-cue at 6f\n",
            "[24,48) V1 closing\n",
        );
        let (moved, _) = slide(source, "V2:badge@4", 28);
        assert_eq!(
            moved,
            concat!(
                "composition fps 24/1 size 960x540\n",
                "[0,24) V1 opening\n",
                "marker ruler-cue at 6f\n",
                "[24,48) V1 closing\n",
                "[28,40) V2 badge in 8\n",
                "  marker source-cue at 9f\n",
            )
        );
    }

    #[test]
    fn an_overwrite_partitions_markers_on_the_surviving_uses() -> anyhow::Result<()> {
        let source = concat!(
            "composition fps 24/1 size 960x540\n",
            "marker crossing-2 at 80f\n",
            "[0,100) V1 original in 10\n",
            "  marker crossing range [35f,55f) \"Review\" # same note\n",
            "  marker hidden at 45f\n",
            "  marker edge at 50f\n",
        );
        let added = super::NewRow {
            track: "V1".into(),
            target: "replacement".into(),
            length: 10,
            inpoint: 0,
        };
        let overwritten = super::place_rows(
            source.as_bytes(),
            30,
            super::PictureEdit::Overwrite,
            &[added],
        )?;
        let overwritten = String::from_utf8(overwritten.bytes)?;
        assert_eq!(
            overwritten,
            concat!(
                "composition fps 24/1 size 960x540\n",
                "marker crossing-2 at 80f\n",
                "[0,30) V1 original in 10\n",
                "  marker crossing range [35f,40f) \"Review\" # same note\n",
                "[30,40) V1 replacement\n",
                "[40,100) V1 original in 50\n",
                "  marker crossing-3 range [50f,55f) \"Review\" # same note\n",
                "  marker edge at 50f\n",
            )
        );
        Ok(())
    }

    #[test]
    fn sequence_insert_and_removal_move_ruler_markers_in_the_same_edit() -> anyhow::Result<()> {
        let source = concat!(
            "composition fps 24/1 size 960x540\n",
            "marker end range [1f,24f)\n",
            "marker start range [24f,25f)\n",
            "marker across range [23f,25f)\n",
            "marker cue at 1s\n",
            "[0,24) V1 opening\n",
            "[24,48) V1 closing\n",
        );
        let added = super::NewRow {
            track: "V1".into(),
            target: "inserted".into(),
            length: 12,
            inpoint: 0,
        };
        let inserted =
            super::place_rows(source.as_bytes(), 24, super::PictureEdit::Insert, &[added])?;
        let with_insert = std::str::from_utf8(&inserted.bytes)?;
        assert!(with_insert.contains("marker end range [1f,24f)\n"));
        assert!(with_insert.contains("marker start range [36f,37f)\n"));
        assert!(with_insert.contains("marker across range [23f,37f)\n"));
        assert!(with_insert.contains("marker cue at 3/2s\n"));

        let with_insert = with_insert.replace(
            "marker cue at 3/2s\n",
            "marker cue at 3/2s\nmarker cut-away range [24f,36f)\nmarker inside at 30f\n",
        );
        let removed = super::remove_rows(with_insert.as_bytes(), &["V1:inserted@24"], true, false)?;
        assert_eq!(removed.bytes, source.as_bytes());
        Ok(())
    }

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
                "[0,4) V1 shots/composition.timeline",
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
