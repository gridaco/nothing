//! Authored NCF path syntax and interpolation between compatible paths.
use std::borrow::Cow;
use std::fmt::Write;
use svgtypes::{PathParser, PathSegment};

#[derive(Clone)]
pub(crate) struct Command {
    pub(crate) verb: char,
    pub(crate) args: Vec<f64>,
}

impl From<PathSegment> for Command {
    fn from(segment: PathSegment) -> Self {
        use PathSegment::*;
        let (verb, args) = match segment {
            MoveTo { x, y, .. } => ('M', vec![x, y]),
            LineTo { x, y, .. } => ('L', vec![x, y]),
            HorizontalLineTo { x, .. } => ('H', vec![x]),
            VerticalLineTo { y, .. } => ('V', vec![y]),
            CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
                ..
            } => ('C', vec![x1, y1, x2, y2, x, y]),
            SmoothCurveTo { x2, y2, x, y, .. } => ('S', vec![x2, y2, x, y]),
            Quadratic { x1, y1, x, y, .. } => ('Q', vec![x1, y1, x, y]),
            SmoothQuadratic { x, y, .. } => ('T', vec![x, y]),
            EllipticalArc {
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
                ..
            } => (
                'A',
                vec![
                    rx,
                    ry,
                    x_axis_rotation,
                    u8::from(large_arc).into(),
                    u8::from(sweep).into(),
                    x,
                    y,
                ],
            ),
            ClosePath { .. } => ('Z', vec![]),
        };
        let verb = if segment.is_abs() || verb == 'Z' {
            verb
        } else {
            verb.to_ascii_lowercase()
        };
        Self { verb, args }
    }
}

#[derive(Clone)]
pub(crate) struct PathData {
    // Preserve authored spelling at Base and at a held or exact key.
    source: String,
    pub(crate) commands: Vec<Command>,
}

impl PathData {
    pub(crate) fn parse(data: &str) -> Result<Self, String> {
        // svgtypes also accepts trailing decimal points and list commas.
        for (index, byte) in data.bytes().enumerate() {
            let rest = &data.as_bytes()[index + 1..];
            if byte == b'.' && !rest.first().is_some_and(u8::is_ascii_digit) {
                return Err(format!(
                    "invalid path data: expected a digit after '.' at byte {index}"
                ));
            }
            if byte == b',' {
                let next = rest.iter().find(|b| !b.is_ascii_whitespace());
                if !next.is_some_and(|b| matches!(b, b'0'..=b'9' | b'+' | b'-' | b'.')) {
                    return Err(format!(
                        "invalid path data: expected a number after ',' at byte {index}"
                    ));
                }
            }
        }
        let input = svgtypes_input(data);
        let commands = PathParser::from(input.as_ref())
            .map(|item| {
                item.map(Command::from)
                    .map_err(|error| format!("invalid path data: {error}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if commands
            .iter()
            .flat_map(|c| &c.args)
            .any(|v| !v.is_finite())
        {
            return Err("invalid path data: non-finite path parameter".into());
        }
        Ok(Self {
            source: data.to_owned(),
            commands,
        })
    }

    pub(crate) fn compatible(a: &Self, b: &Self) -> bool {
        a.commands
            .iter()
            .map(|c| c.verb)
            .eq(b.commands.iter().map(|c| c.verb))
    }

    pub(crate) fn interpolate(a: &Self, b: &Self, u: f64) -> Self {
        debug_assert!(Self::compatible(a, b));
        let mut source = String::new();
        let mut commands = Vec::with_capacity(a.commands.len());
        for (left, right) in a.commands.iter().zip(&b.commands) {
            let mut args = Vec::with_capacity(left.args.len());
            source.push(left.verb);
            for (i, (&a, &b)) in left.args.iter().zip(&right.args).enumerate() {
                let mut n = lerp(a, b, u);
                if left.verb.eq_ignore_ascii_case(&'A') && matches!(i, 3 | 4) {
                    n = u8::from(n != 0.).into();
                }
                write!(source, " {n}").unwrap();
                args.push(n);
            }
            commands.push(Command {
                verb: left.verb,
                args,
            });
        }
        Self { source, commands }
    }

    pub(crate) fn into_source(self) -> String {
        self.source
    }
}

/// svgtypes expects a comma immediately after an arc flag. Move the comma
/// ahead of any preceding XML whitespace without changing the positions of
/// the path commands or numbers.
pub(crate) fn svgtypes_input(data: &str) -> Cow<'_, str> {
    let mut normalized = None;
    for (comma, _) in data.match_indices(',') {
        let first_separator = data[..comma]
            .trim_end_matches([' ', '\t', '\r', '\n'])
            .len();
        if first_separator != comma {
            normalized
                .get_or_insert_with(|| data.as_bytes().to_owned())
                .swap(first_separator, comma);
        }
    }
    match normalized {
        Some(bytes) => Cow::Owned(String::from_utf8(bytes).expect("only ASCII separators moved")),
        None => Cow::Borrowed(data),
    }
}

fn lerp(a: f64, b: f64, u: f64) -> f64 {
    // Opposite-signed extreme finite endpoints can overflow b - a.
    if a.is_sign_positive() == b.is_sign_positive() {
        a + (b - a) * u
    } else {
        a * (1.0 - u) + b * u
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_flags_accept_whitespace_before_commas() {
        let authored = "M0 0 A8 8 0 0 \t, 1\n, 16 16";
        let path = PathData::parse(authored).unwrap();
        let compact = PathData::parse("M0 0 A8 8 0 0116 16").unwrap();
        assert!(PathData::compatible(&path, &compact));
        assert_eq!(
            PathData::interpolate(&path, &compact, 0.5).into_source(),
            "M 0 0A 8 8 0 0 1 16 16"
        );
        assert_eq!(path.into_source(), authored);
        for invalid in ["M0 0 A8 8 0 0 , ,1 16 16", "M0 0 A8 8 0 0 , 1 ,"] {
            assert!(matches!(
                PathData::parse(invalid),
                Err(error) if error.starts_with("invalid path data:")
            ));
        }
    }
}
