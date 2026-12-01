//! Editorial annotations stored on timeline rulers and placements.
use super::{IndexLine, composition_header, id, lines, placement, take_track_directives};
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, collections::HashSet, fmt, ops::Range};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum MarkerTime {
    Frames { frame: u32 },
    Seconds { numerator: u64, denominator: u64 },
}

impl MarkerTime {
    /// Exact frame position on the clock declared by the file.
    pub fn frame_ratio(self, fps: (u32, u32)) -> (u128, u128) {
        match self {
            Self::Frames { frame } => (u128::from(frame), 1),
            Self::Seconds {
                numerator,
                denominator,
            } => (
                u128::from(numerator) * u128::from(fps.0),
                u128::from(denominator) * u128::from(fps.1),
            ),
        }
    }

    pub fn compare(self, other: Self, fps: (u32, u32)) -> Ordering {
        // Seconds share the same clock rate, so cancel it before multiplying.
        // All other pairs include a frame integer. The cross products fit u128.
        if let (
            Self::Seconds {
                numerator: a,
                denominator: b,
            },
            Self::Seconds {
                numerator: c,
                denominator: d,
            },
        ) = (self, other)
        {
            return (u128::from(a) * u128::from(d)).cmp(&(u128::from(c) * u128::from(b)));
        }
        let (a, b) = self.frame_ratio(fps);
        let (c, d) = other.frame_ratio(fps);
        (a * d).cmp(&(c * b))
    }

    pub fn validate(self) -> Result<()> {
        if let Self::Seconds {
            numerator,
            denominator,
        } = self
        {
            ensure!(
                denominator > 0,
                "a marker time needs a positive denominator"
            );
            const MAX_EXACT_WIRE_INTEGER: u64 = (1 << 53) - 1;
            ensure!(
                numerator <= MAX_EXACT_WIRE_INTEGER && denominator <= MAX_EXACT_WIRE_INTEGER,
                "marker seconds exceed the supported integer precision"
            );
        }
        Ok(())
    }

    fn parse(word: &str) -> Result<Self> {
        fn digits(value: &str) -> Result<u64> {
            ensure!(
                !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()),
                "expected nonnegative time"
            );
            Ok(value.parse()?)
        }

        let time = if let Some(frames) = word.strip_suffix('f') {
            Self::Frames {
                frame: u32::try_from(digits(frames)?)?,
            }
        } else if let Some(seconds) = word.strip_suffix('s') {
            let (numerator, denominator) = if let Some((n, d)) = seconds.split_once('/') {
                (digits(n)?, digits(d)?)
            } else if let Some((whole, decimal)) = seconds.split_once('.') {
                let scale = 10u64
                    .checked_pow(u32::try_from(decimal.len())?)
                    .context("decimal seconds exceed the supported precision")?;
                let fraction = digits(decimal)?;
                let numerator = digits(whole)?
                    .checked_mul(scale)
                    .and_then(|whole| whole.checked_add(fraction))
                    .context("invalid decimal seconds")?;
                (numerator, scale)
            } else {
                (digits(seconds)?, 1)
            };
            Self::Seconds {
                numerator,
                denominator,
            }
        } else {
            bail!("expected marker time such as 24f, 1s, or 1/48000s");
        };
        time.validate()?;
        Ok(time)
    }
}

impl fmt::Display for MarkerTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Frames { frame } => write!(f, "{frame}f"),
            Self::Seconds {
                numerator,
                denominator: 1,
            } => write!(f, "{numerator}s"),
            Self::Seconds {
                numerator,
                denominator,
            } => write!(f, "{numerator}/{denominator}s"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum MarkerSpan {
    Point { at: MarkerTime },
    Range { start: MarkerTime, end: MarkerTime },
}

impl MarkerSpan {
    fn validate(self, fps: (u32, u32)) -> Result<()> {
        match self {
            Self::Point { at } => at.validate(),
            Self::Range { start, end } => {
                start.validate()?;
                end.validate()?;
                ensure!(
                    start.compare(end, fps).is_lt(),
                    "a marker range must have positive length; use 'at' for a point"
                );
                Ok(())
            }
        }
    }
}

impl fmt::Display for MarkerSpan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Point { at } => write!(f, "at {at}"),
            Self::Range { start, end } => write!(f, "range [{start},{end})"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Marker {
    pub id: String,
    pub span: MarkerSpan,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

impl Marker {
    fn validate(&self, fps: (u32, u32)) -> Result<()> {
        id(&self.id)?;
        self.span.validate(fps)
    }

    /// Format an annotation without a line ending.
    pub fn write(&self, attached: bool) -> String {
        let indent = if attached { "  " } else { "" };
        let mut text = format!("{indent}marker {} {}", self.id, self.span);
        if let Some(label) = &self.label {
            text.push(' ');
            text.push_str(&quoted_label(label));
        }
        text
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerSite {
    pub marker: Marker,
    /// The one-based line of this marker.
    pub line: usize,
    /// The one-based line of its owning row, if attached to a placement.
    pub placement_line: Option<usize>,
}

pub(super) fn is_marker(code: &str) -> bool {
    code.split_ascii_whitespace().next() == Some("marker")
}

/// Marker labels use JSON escaping. Other index strings retain their path grammar.
pub(super) fn code_of(raw: &str) -> &str {
    let (mut quoted, mut escaped) = (false, false);
    for (at, c) in raw.char_indices() {
        if escaped {
            escaped = false;
        } else {
            match c {
                '\\' if quoted => escaped = true,
                '"' => quoted = !quoted,
                '#' if !quoted => return &raw[..at],
                _ => {}
            }
        }
    }
    raw
}

struct ParsedMarker {
    marker: Marker,
    identifier: Range<usize>,
    span: Range<usize>,
    start: Range<usize>,
    end: Option<Range<usize>>,
    label: Option<Range<usize>>,
}

impl ParsedMarker {
    fn parse(code: &str) -> Result<Self> {
        let mut rest = code;
        let mut word = || {
            let token = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
            let end = token
                .find(|c: char| c.is_ascii_whitespace())
                .unwrap_or(token.len());
            rest = &token[end..];
            &token[..end]
        };
        let (keyword, name, shape, value) = (word(), word(), word(), word());
        ensure!(keyword == "marker", "expected a marker directive");
        id(name)?;
        let site = |token: &str| {
            let start = token.as_ptr() as usize - code.as_ptr() as usize;
            start..start + token.len()
        };
        let (span, start, end) = match shape {
            "at" => (
                MarkerSpan::Point {
                    at: MarkerTime::parse(value)?,
                },
                site(value),
                None,
            ),
            "range" => {
                let (start, end) = value
                    .strip_prefix('[')
                    .and_then(|value| value.strip_suffix(')'))
                    .and_then(|value| value.split_once(','))
                    .context("expected a marker range such as [12f,24f)")?;
                (
                    MarkerSpan::Range {
                        start: MarkerTime::parse(start)?,
                        end: MarkerTime::parse(end)?,
                    },
                    site(start),
                    Some(site(end)),
                )
            }
            _ => bail!("expected 'at <time>' or 'range [start,end)' after a marker ID"),
        };
        let label = rest.trim_start_matches(|c: char| c.is_ascii_whitespace());
        Ok(Self {
            marker: Marker {
                id: name.to_owned(),
                span,
                label: (!label.is_empty())
                    .then(|| {
                        serde_json::from_str(label).context("expected a double-quoted marker label")
                    })
                    .transpose()?,
            },
            identifier: site(name),
            span: site(shape).start..site(value).end,
            start,
            end,
            label: (!label.is_empty()).then(|| site(label)),
        })
    }
}

fn quoted_label(label: &str) -> String {
    serde_json::to_string(label).expect("a string serializes to JSON")
}

fn read<'a>(
    source: &'a str,
) -> Result<(
    Vec<MarkerSite>,
    (u32, u32),
    IndexLine<'a>,
    Option<IndexLine<'a>>,
)> {
    let mut code = lines(source).peekable();
    let header = code.next().context("the index is empty")?;
    let fps = composition_header(header.code)?.fps;
    let last_switch = take_track_directives(&mut code)?
        .last()
        .map(|(line, ..)| *line);
    let mut seen = HashSet::new();
    let mut markers = Vec::new();
    let mut owner = None;
    for line in code {
        if line.is_marker() {
            let placement_line = match line.raw.len() - line.raw.trim_start_matches(' ').len() {
                0 if line.code.starts_with("marker") => {
                    owner = None;
                    None
                }
                2 if line.code.starts_with("  marker") => {
                    let owner: IndexLine<'_> = owner.with_context(|| {
                        format!(
                            "line {}: an indented marker must follow its owning placement",
                            line.number
                        )
                    })?;
                    let row = placement(owner.number, owner.code)
                        .with_context(|| format!("line {}", owner.number))?;
                    ensure!(
                        super::lane(row.track).is_some(),
                        "line {}: a marker must attach to a placement",
                        line.number
                    );
                    Some(owner.number)
                }
                _ => bail!(
                    "line {}: use two spaces for a placement marker",
                    line.number
                ),
            };
            let marker = ParsedMarker::parse(line.code)
                .with_context(|| format!("line {}", line.number))?
                .marker;
            marker
                .validate(fps)
                .with_context(|| format!("line {}: marker {}", line.number, marker.id))?;
            ensure!(
                seen.insert(marker.id.clone()),
                "line {}: duplicate marker ID {:?}",
                line.number,
                marker.id
            );
            markers.push(MarkerSite {
                marker,
                line: line.number,
                placement_line,
            });
        } else if !line.code.starts_with(char::is_whitespace) {
            owner = line.code.starts_with('[').then_some(line);
        }
    }
    Ok((markers, fps, header, last_switch))
}

/// Read and validate the editor metadata and its owning lines.
pub fn read_markers(source: &str) -> Result<Vec<MarkerSite>> {
    Ok(read(source)?.0)
}

/// Update a marker line's changed fields while preserving indentation, comments and line endings.
pub fn rewrite_marker(raw: &str, marker: &Marker) -> Result<String> {
    let code = code_of(raw).trim_end();
    let old = ParsedMarker::parse(code)?;
    let mut result = raw.to_owned();
    if old.marker.label != marker.label {
        match (old.label, &marker.label) {
            (Some(range), Some(label)) => result.replace_range(range, &quoted_label(label)),
            (Some(range), None) => result.replace_range(old.span.end..range.end, ""),
            (None, Some(label)) => {
                result.insert_str(old.span.end, &format!(" {}", quoted_label(label)))
            }
            (None, None) => {}
        }
    }
    if old.marker.span != marker.span {
        match (old.marker.span, marker.span) {
            (MarkerSpan::Point { .. }, MarkerSpan::Point { at }) => {
                result.replace_range(old.start, &at.to_string());
            }
            (
                MarkerSpan::Range {
                    start: old_start,
                    end: old_end,
                },
                MarkerSpan::Range { start, end },
            ) => {
                if old_end != end {
                    result.replace_range(old.end.expect("parsed range end"), &end.to_string());
                }
                if old_start != start {
                    result.replace_range(old.start, &start.to_string());
                }
            }
            _ => result.replace_range(old.span, &marker.span.to_string()),
        }
    }
    if old.marker.id != marker.id {
        result.replace_range(old.identifier, &marker.id);
    }
    Ok(result)
}

/// Set or delete one marker by file-local ID. Only a new marker uses the optional placement line.
pub fn edit_marker(
    bytes: &[u8],
    id: &str,
    change: Option<&Marker>,
    placement_line: Option<usize>,
) -> Result<Vec<u8>> {
    let source = std::str::from_utf8(bytes)?;
    let (markers, fps, header, last_switch) = read(source)?;
    if let Some(marker) = change {
        ensure!(marker.id == id, "the edit and marker must name the same ID");
        marker.validate(fps)?;
    }
    let mut result = source.to_owned();
    if let Some(site) = markers.iter().find(|site| site.marker.id == id) {
        let line = lines(source)
            .find(|line| line.number == site.line)
            .expect("parsed marker line");
        let replacement = change
            .map(|marker| rewrite_marker(line.raw, marker))
            .transpose()?;
        result.replace_range(
            line.offset..line.offset + line.raw.len(),
            replacement.as_deref().unwrap_or_default(),
        );
    } else if let Some(marker) = change {
        let after = if let Some(number) = placement_line {
            let mut code = lines(source);
            let line = code
                .find(|line| line.number == number)
                .with_context(|| format!("no placement on line {number}"))?;
            let row = placement(number, line.code)?;
            ensure!(
                super::lane(row.track).is_some(),
                "line {number}: expected an owning placement"
            );
            code.take_while(|line| line.code.starts_with(' '))
                .last()
                .unwrap_or(line)
        } else {
            last_switch.unwrap_or(header)
        };
        let text = marker.write(placement_line.is_some());
        let line = if after.raw.ends_with("\r\n") {
            format!("{text}\r\n")
        } else if after.raw.ends_with('\n') {
            format!("{text}\n")
        } else if source[..after.offset].ends_with("\r\n") {
            format!("\r\n{text}")
        } else {
            format!("\n{text}")
        };
        result.insert_str(after.offset + after.raw.len(), &line);
    }
    Ok(result.into_bytes())
}
