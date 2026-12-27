//! Read and write composition index syntax.
use anyhow::{Context, Result, bail, ensure};
use std::ops::Range;

mod markers;
pub use markers::{
    Marker, MarkerSite, MarkerSpan, MarkerTime, edit_marker, read_markers, rewrite_marker,
};

/// The fixed name of a composition index.
pub const INDEX: &str = "composition.timeline";

/// A row names what it places by a path relative to its index: `survey`,
/// `../shared/logo`. A scene or media file includes its extension, as in
/// `lower-third.nothing` or `assets/pings.wav`. Returns whether it is media.
pub fn reference(value: &str) -> Result<bool> {
    let media = is_media(value);
    if media || is_ncf(value) {
        let extension = leaf_name(value).rsplit('.').next().unwrap_or_default();
        ensure!(
            !["xml", "json", "timeline", "n4"].contains(&extension.to_ascii_lowercase().as_str()),
            "invalid scene or composition reference {value:?}; use a .nothing scene or a composition folder"
        );
        let kind = if media { "media" } else { "NCF scene" };
        ensure!(
            value.split('/').all(|part| part == ".." || file_name(part))
                && !crate::begins_elsewhere(value),
            "invalid {kind} path {value:?}; name the file as it is on disk, relative to this index"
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

/// Whether a reference names an editable Nothing scene.
pub fn is_ncf(reference: &str) -> bool {
    leaf_name(reference)
        .rsplit_once('.')
        .is_some_and(|(stem, extension)| !stem.is_empty() && extension == "nothing")
}

/// Whether a reference names a media file by its extension.
pub fn is_media(reference: &str) -> bool {
    let name = leaf_name(reference);
    name != ".." && name.contains('.') && !is_ncf(reference)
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

/// The part of a line before its comment. Header names and marker labels use JSON escapes.
fn code_of(raw: &str, json_strings: bool) -> &str {
    let mut quoted = false;
    let mut chars = raw.char_indices();
    while let Some((at, c)) = chars.next() {
        match c {
            '\\' if quoted && json_strings => {
                chars.next();
            }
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
}

/// The kind of a track name, or nothing for a name the format does not have.
pub fn lane(track: &str) -> Option<Lane> {
    if track == "V1" {
        return Some(Lane::Picture);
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

fn pair(value: &str, separator: char) -> Result<(u32, u32)> {
    let (a, b) = value
        .split_once(separator)
        .context("expected a pair of integers")?;
    Ok((a.parse()?, b.parse()?))
}

/// The authored settings at the start of a composition index.
pub struct Header {
    pub fps: (u32, u32),
    pub size: [u32; 2],
    pub name: Option<String>,
}

struct ParsedHeader {
    settings: Header,
    name_range: Option<Range<usize>>,
}

const SIGNATURE: &str = "#timeline 0.9";

/// Parse a standalone composition settings line. Use [read_header] for a complete index.
pub fn composition_header(line: &str) -> Result<Header> {
    Ok(composition_settings(code_of(line, true).trim_end(), true)?.settings)
}

fn composition_settings(line: &str, allow_inline_version: bool) -> Result<ParsedHeader> {
    let words: Vec<_> = line.split_ascii_whitespace().collect();
    let settings = match words.as_slice() {
        ["composition", "version", version, settings @ ..] if allow_inline_version => {
            ensure!(
                *version == "1",
                "unknown timeline format version {version:?}"
            );
            settings
        }
        ["composition", settings @ ..] => settings,
        _ => bail!("expected a composition header"),
    };
    let ["fps", fps, "size", size, suffix @ ..] = settings else {
        bail!("expected 'composition fps <numerator>/<denominator> size <width>x<height>'");
    };
    let (numerator, denominator) = pair(fps, '/')?;
    let (width, height) = pair(size, 'x')?;
    let (name, name_range) = match suffix {
        [] => (None, None),
        [key @ "name", ..] => {
            let key_end = key.as_ptr() as usize - line.as_ptr() as usize + key.len();
            let encoded = line[key_end..].trim_start_matches(|c: char| c.is_ascii_whitespace());
            let name: String = serde_json::from_str(encoded)
                .context("expected a double-quoted composition name")?;
            validate_name(&name)?;
            let from = line.len() - encoded.len();
            (Some(name), Some(from..line.len()))
        }
        _ => bail!("expected an optional 'name <string>' after the composition size"),
    };
    Ok(ParsedHeader {
        settings: Header {
            fps: (numerator, denominator),
            size: [width, height],
            name,
        },
        name_range,
    })
}

fn validate_name(name: &str) -> Result<()> {
    ensure!(
        !name.trim().is_empty() && !name.chars().any(char::is_control),
        "a composition name must be nonblank and free of control characters"
    );
    Ok(())
}

/// Validate the first-line signature, then read the composition settings and remaining lines.
pub fn read_header(
    source: &str,
) -> Result<(IndexLine<'_>, Header, impl Iterator<Item = IndexLine<'_>>)> {
    let (line, header, content) = read_parsed_header(source)?;
    Ok((line, header.settings, content))
}

fn read_parsed_header(
    source: &str,
) -> Result<(
    IndexLine<'_>,
    ParsedHeader,
    impl Iterator<Item = IndexLine<'_>>,
)> {
    let first = source.split_inclusive('\n').next().unwrap_or_default();
    let body = first
        .strip_suffix("\r\n")
        .or_else(|| first.strip_suffix('\n'));
    let signed = first
        .trim_start_matches([' ', '\t'])
        .strip_prefix("#timeline")
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(|c: char| c.is_ascii_whitespace()));
    if signed && body != Some(SIGNATURE) {
        if let Some(version) = body.and_then(|line| line.strip_prefix("#timeline "))
            && let Some((major, minor)) = version.split_once('.')
            && [major, minor]
                .iter()
                .all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()))
        {
            bail!("line 1: unknown timeline format version {version:?}");
        }
        bail!("line 1: expected '{SIGNATURE}'");
    }
    let mut content = lines(source);
    let line = content.next().context("the index is empty")?;
    let settings = composition_settings(line.code, !signed)
        .with_context(|| format!("line {}", line.number))?;
    Ok((line, settings, content))
}

#[derive(Clone, Copy)]
pub struct IndexLine<'a> {
    pub number: usize,
    offset: usize,
    raw: &'a str,
    pub code: &'a str,
}

impl IndexLine<'_> {
    pub fn is_marker(self) -> bool {
        markers::is_marker(self.code)
    }
}

pub fn lines(source: &str) -> impl Iterator<Item = IndexLine<'_>> {
    source
        .split_inclusive('\n')
        .enumerate()
        .scan(0, |offset, (index, raw)| {
            let json_strings = matches!(
                raw.split_ascii_whitespace().next(),
                Some("composition" | "marker")
            );
            let line = IndexLine {
                number: index + 1,
                offset: *offset,
                raw,
                code: code_of(raw, json_strings).trim_end(),
            };
            *offset += raw.len();
            Some(line)
        })
        .filter(|line| !line.code.is_empty())
}

/// Set the composition name without rewriting other header fields or placement rows.
pub fn rename_timeline(bytes: &[u8], name: &str) -> Result<Vec<u8>> {
    validate_name(name)?;
    let source = std::str::from_utf8(bytes)?;
    let (line, header, _) = read_parsed_header(source)?;
    if header.settings.name.as_deref() == Some(name) {
        return Ok(bytes.to_vec());
    }
    let mut encoded = serde_json::to_string(name)?;
    let span = header.name_range.unwrap_or_else(|| {
        encoded.insert_str(0, " name ");
        line.code.len()..line.code.len()
    });
    let mut updated = source.to_owned();
    updated.replace_range(line.offset + span.start..line.offset + span.end, &encoded);
    Ok(updated.into_bytes())
}

/// The `track <name> on|off` lines after the header. Each switches one overlay
/// or sound track of this composition. A track without a line is on.
pub fn take_track_directives<'a>(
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
    let (header_line, _, lines) = read_header(std::str::from_utf8(bytes)?)?;
    let directives = take_track_directives(&mut lines.peekable())?;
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

pub struct Placement<'a> {
    pub line: usize,
    pub start: u32,
    pub end: u32,
    pub track: &'a str,
    /// What the row places, without the quotes a name with a space is written in.
    pub name: &'a str,
    /// Whether the name names a media file.
    pub media: bool,
    /// Offset into the source in frames of the composition placing it.
    pub inpoint: u32,
}

pub fn placement(number: usize, line: &str) -> Result<Placement<'_>> {
    ensure!(
        !line.starts_with(char::is_whitespace),
        "nest an edit by placing a composition folder, not by indenting rows"
    );
    let words: Vec<_> = words_of(line).into_iter().map(|word| &line[word]).collect();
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
        start,
        end,
        track,
        name,
        media,
        inpoint,
    })
}

/// A placed reference and its track kind.
pub struct TrackPlacement<'a> {
    pub row: Placement<'a>,
    pub kind: Lane,
}

/// Read the placement section and check its local track structure. Read the
/// editorial marker lines separately with [read_markers].
pub fn placements<'a>(
    code: impl Iterator<Item = IndexLine<'a>>,
) -> Result<(Vec<TrackPlacement<'a>>, u32)> {
    let mut rows: Vec<TrackPlacement<'_>> = Vec::new();
    // Where the last row on each track ends. One track holds one thing at a time.
    let mut ends: std::collections::HashMap<&str, u32> = std::collections::HashMap::new();
    let (mut length, mut previous_start) = (0, 0);
    for line in code {
        if line.is_marker() {
            continue;
        }
        let number = line.number;
        let row = placement(number, line.code).with_context(|| format!("line {number}"))?;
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
        let end = ends.entry(row.track).or_insert(0);
        ensure!(
            row.start >= *end,
            "line {number}: overlapping {} placements",
            row.track
        );
        *end = row.end;
        length = length.max(row.end);
        if row.media {
            ensure!(
                matches!(kind, Lane::Picture | Lane::Sound(_)),
                "line {number}: {} is a media file on {}; a row places a movie on V1 and a sound on a sound track, and an overlay holds one as a layer of its artwork",
                row.name,
                row.track
            );
        }
        if is_ncf(row.name) {
            ensure!(
                matches!(kind, Lane::Picture | Lane::Overlay(_)),
                "line {number}: {} is an editable scene; place it on a picture track",
                row.name
            );
        } else if !row.media {
            ensure!(
                kind == Lane::Picture,
                "line {number}: {} names a composition folder; place it on V1",
                row.name
            );
        }
        rows.push(TrackPlacement { row, kind });
    }
    ensure!(length > 0, "a composition needs at least one row");
    Ok((rows, length))
}

/// Spell the signature and settings of a new index without a trailing line ending.
pub fn write_header((numerator, denominator): (u32, u32), [width, height]: [u32; 2]) -> String {
    format!("{SIGNATURE}\ncomposition fps {numerator}/{denominator} size {width}x{height}")
}

/// Spell a new placement without a line ending.
pub fn write_row(span: [u32; 2], track: &str, target: &str, inpoint: u32) -> String {
    write_row_with_reference(span, track, &written(target), inpoint)
}

/// Spell a new placement with an already quoted target copied from another row.
pub fn write_row_with_reference(
    [start, end]: [u32; 2],
    track: &str,
    target: &str,
    inpoint: u32,
) -> String {
    let mut row = format!("[{start},{end}) {track} {target}");
    if inpoint > 0 {
        row.push_str(&format!(" in {inpoint}"));
    }
    row
}

/// The original spelling of the target, including any quotes.
pub fn written_reference(raw: &str) -> Result<&str> {
    let words = words_of(code_of(raw, false));
    let target = words.get(2).context("expected a placement target")?;
    Ok(&raw[target.clone()])
}

/// A row's line with another interval and the rest of its text.
pub fn rewrite_span(raw: &str, [start, end]: [u32; 2]) -> Result<String> {
    let span = raw
        .find(|c: char| c.is_ascii_whitespace())
        .context("expected '[start,end) <track> <detail-id>'")?;
    Ok(format!("[{start},{end}){}", &raw[span..]))
}

/// A row's line with other values and the rest of its text.
pub fn rewrite_row(
    raw: &str,
    [start, end]: [u32; 2],
    track: Option<&str>,
    inpoint: u32,
) -> Result<String> {
    let words = words_of(code_of(raw, false));
    let [span, lane, name, ..] = words.as_slice() else {
        bail!("expected '[start,end) <track> <detail-id>'");
    };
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

/// Join edited rows with the first line's newline style and the original trailing newline.
pub fn join(source: &str, lines: &[&str]) -> Vec<u8> {
    let newline = if source
        .split_inclusive('\n')
        .next()
        .is_some_and(|line| line.ends_with("\r\n"))
    {
        "\r\n"
    } else {
        "\n"
    };
    let mut result = String::with_capacity(source.len() + 8);
    for line in lines {
        result.push_str(line);
        if !line.ends_with('\n') {
            result.push_str(newline);
        }
    }
    if !source.ends_with('\n') {
        if result.ends_with("\r\n") {
            result.truncate(result.len() - 2);
        } else if result.ends_with('\n') {
            result.pop();
        }
    }
    result.into_bytes()
}
