//! Geometry keys interpolate authored coordinates before bounds or contours are measured.
use super::{Result, Sample, at, finite, lerp};
use roxmltree::Node;
use std::fmt::Write;
use svgtypes::{PathParser, PathSegment};

type Points = Vec<(f64, f64)>;

pub(super) fn points(data: &str) -> Result<Points> {
    data.split_ascii_whitespace()
        .map(|pair| {
            let (x, y) = pair.split_once(',').ok_or("expected x,y point pairs")?;
            Ok((finite(x)?, finite(y)?))
        })
        .collect()
}

#[derive(Clone)]
pub(super) struct Command {
    pub(super) verb: char,
    pub(super) args: Vec<f64>,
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
pub(super) struct PathData {
    // Preserve authored spelling at Base and at a held or exact key.
    pub(super) source: String,
    pub(super) commands: Vec<Command>,
}

impl PathData {
    pub(super) fn parse(data: &str) -> Result<Self> {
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
        let commands = PathParser::from(data)
            .map(|item| item.map(Command::from).map_err(|e| e.to_string()))
            .collect::<Result<Vec<_>>>()?;
        if commands
            .iter()
            .flat_map(|c| &c.args)
            .any(|v| !v.is_finite())
        {
            return Err("invalid non-finite path parameter".into());
        }
        Ok(Self {
            source: data.to_owned(),
            commands,
        })
    }

    fn compatible(a: &Self, b: &Self) -> bool {
        a.commands
            .iter()
            .map(|c| c.verb)
            .eq(b.commands.iter().map(|c| c.verb))
    }

    fn interpolate(a: &Self, b: &Self, u: f64) -> Self {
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
}

impl Sample {
    pub(crate) fn points(&self, owner: Node) -> Result<Points> {
        let base = points(owner.attribute("points").unwrap_or("")).map_err(|e| at(owner, e))?;
        if let Some(blended) = self.morphed_points(owner, &base)? {
            return Ok(blended);
        }
        self.property(
            owner,
            "points",
            base,
            |s, _| points(s),
            Some(|a, b, u| {
                a.iter()
                    .zip(b)
                    .map(|(&(ax, ay), &(bx, by))| (lerp(ax, bx, u), lerp(ay, by, u)))
                    .collect()
            }),
            |a, b| a.len() == b.len(),
        )
    }

    pub(crate) fn path_data(&self, owner: Node) -> Result<String> {
        let base = PathData::parse(owner.attribute("d").unwrap_or("")).map_err(|e| at(owner, e))?;
        if let Some(blended) = self.morphed_path(owner, &base)? {
            return Ok(blended);
        }
        self.property(
            owner,
            "d",
            base,
            |s, _| PathData::parse(s),
            Some(PathData::interpolate),
            PathData::compatible,
        )
        .map(|value| value.source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{rate, seconds};
    use roxmltree::Document;

    #[test]
    fn structured_keys_require_matching_parts_only_for_continuous_segments() {
        let at_half = Sample {
            time: Some(seconds("0.5s").unwrap()),
            rate: Some(rate("24").unwrap()),
            springs: Default::default(),
        };
        let xml = r#"<polyline points="0,0"><animate attributeName="points"><key frame="0" value="0,0 20,0" ease="linear"/><key frame="24" value="2,6 30,4"/></animate></polyline>"#;
        let doc = Document::parse(xml).unwrap();
        assert_eq!(
            at_half.points(doc.root_element()).unwrap(),
            [(1., 3.), (25., 2.)]
        );
        let mismatch = xml.replace("2,6 30,4", "2,6");
        let doc = Document::parse(&mismatch).unwrap();
        assert!(
            at_half
                .points(doc.root_element())
                .unwrap_err()
                .contains("matching structure")
        );
        let hold = mismatch.replace("linear", "hold");
        let doc = Document::parse(&hold).unwrap();
        assert_eq!(
            at_half.points(doc.root_element()).unwrap(),
            [(0., 0.), (20., 0.)]
        );
    }

    #[test]
    fn path_keys_expand_implicit_commands_and_interpolate_arc_flags() {
        let a = PathData::parse("M0,0 2,4a6,2 0 00 8,0z").unwrap();
        let b = PathData::parse("M2 2L4 8a8 4 30 11 4 6Z").unwrap();
        assert!(PathData::compatible(&a, &b));
        assert_eq!(
            PathData::interpolate(&a, &b, 0.5).source,
            "M 1 1L 3 6a 7 3 15 1 1 6 3Z"
        );
        let rel = PathData::parse("m2 2l4 8a8 4 30 11 4 6Z").unwrap();
        assert!(!PathData::compatible(&a, &rel));
    }
}
