//! The rows of a composition index: their grammar, the leaf files they place,
//! and the edits that rewrite a row and keep the rest of the text.
use super::{Detail, DetailFile, FrameRate, Project, Title};
use crate::inspect::Placement as InspectedPlacement;
use anyhow::{Context, Result, bail, ensure};
use std::{borrow::Cow, fs, path::Path};

/// A row names what it places by a path relative to its index: `survey`,
/// `../shared/logo`. Each segment is a plain name or `..`.
fn reference(value: &str) -> Result<()> {
    ensure!(
        !value.is_empty()
            && value
                .split('/')
                .all(|part| part == ".." || id(part).is_ok()),
        "invalid name {value:?}; use letters, digits, '-' or '_', with '/' and '..' for a path"
    );
    Ok(())
}

/// The name a placement goes by in an address: the last segment of its reference.
pub(super) fn leaf_name(reference: &str) -> &str {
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
                code: raw.split('#').next().unwrap_or_default().trim_end(),
            };
            *offset += raw.len();
            Some(line)
        })
        .filter(|line| !line.code.is_empty())
}

pub(super) fn take_v2_directive<'a>(
    lines: &mut std::iter::Peekable<impl Iterator<Item = IndexLine<'a>>>,
) -> Result<Option<(IndexLine<'a>, bool)>> {
    let Some(line) =
        lines.next_if(|line| line.code.split_ascii_whitespace().next() == Some("track"))
    else {
        return Ok(None);
    };
    let words: Vec<_> = line.code.split_ascii_whitespace().collect();
    let enabled = match words.as_slice() {
        ["track", "V2", "on"] if line.code.starts_with("track") => true,
        ["track", "V2", "off"] if line.code.starts_with("track") => false,
        _ => bail!(
            "line {}: expected a root 'track V2 on' or 'track V2 off' directive",
            line.number
        ),
    };
    Ok(Some((line, enabled)))
}

/// Change only the root track directive, preserving the original index text.
pub fn set_v2_enabled(bytes: &[u8], enabled: bool) -> Result<Vec<u8>> {
    let mut lines = lines(std::str::from_utf8(bytes)?).peekable();
    let header_line = lines.next().context("the index is empty")?;
    composition_header(header_line.code).with_context(|| format!("line {}", header_line.number))?;
    let current = take_v2_directive(&mut lines)?;
    let mut result = bytes.to_vec();
    match current {
        Some((line, previous)) if previous != enabled => {
            let end = line.offset + line.code.len();
            let previous_len = if previous { "on".len() } else { "off".len() };
            let value = if enabled { "on" } else { "off" };
            result.splice(end - previous_len..end, value.bytes());
        }
        None if !enabled => {
            let end = header_line.offset + header_line.raw.len();
            let directive = if header_line.raw.ends_with("\r\n") {
                "track V2 off\r\n"
            } else if header_line.raw.ends_with('\n') {
                "track V2 off\n"
            } else {
                "\ntrack V2 off"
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
    /// The moved placement's address in the new index.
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
        take_v2_directive(&mut code)?;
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
        matches!(row.track, "V2" | "A1"),
        "line {}: a {} row cannot slide; move a V2 or A1 placement",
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
        matches!(row.track, "V2" | "A1"),
        "line {}: a {} row ends where the shots put it; trim a V2 or A1 placement",
        row.line,
        row.track
    );
    ensure!(
        end > row.start,
        "line {}: a placement lasts at least one frame",
        row.line
    );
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

/// Move a V1 placement to position `index` among the shots of its scope. Each shot
/// keeps its length and everything nested in it, and the shots tile the scope again
/// from its first frame. V2 and A1 rows of the scope keep their intervals. Blocks of
/// rows trade places in time-first order; the lines between two blocks stay where
/// they are. With equal starts a shot comes before an overlay or a sound.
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
    let mut order = shots.clone();
    order.remove(from);
    order.insert(index, moved);

    // Tile the shots from the scope's first frame in their new order.
    let parent = occurrence.rsplit_once('/').map_or("", |(parent, _)| parent);
    let mut cursor = rows[shots[0]].0.start;
    let mut placed = std::collections::HashMap::new();
    for &row in &order {
        let (shot, _) = &rows[row];
        let end = cursor
            .checked_add(shot.end - shot.start)
            .context("placement end exceeds the project clock")?;
        placed.insert(row, (cursor, end));
        cursor = end;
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
    pub(super) name: &'a str,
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
    let words: Vec<_> = content.split_ascii_whitespace().collect();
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
    reference(name)?;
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
    let path = if directory.join(&xml).try_exists()? {
        ensure!(
            !matches!(kind, Detail::Audio),
            "audio detail {name} requires {}",
            json.display()
        );
        ensure!(
            !directory.join(&json).try_exists()?,
            "ambiguous detail {name}: both {} and {} exist",
            xml.display(),
            json.display()
        );
        xml
    } else {
        ensure!(
            directory.join(&json).try_exists()?,
            "missing detail {name}: expected {} or {}",
            xml.display(),
            json.display()
        );
        json
    };
    let bytes = match candidate {
        Some((id, data)) if id == name => Cow::Borrowed(data),
        _ => Cow::Owned(
            fs::read(directory.join(&path))
                .with_context(|| format!("read detail {}", path.display()))?,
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
        for (occurrence, end) in [
            ("V1:survey@0", 60),
            ("A1:reprise@128", 128),
            ("A1:none@0", 4),
        ] {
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
