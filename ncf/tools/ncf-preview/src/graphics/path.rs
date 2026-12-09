use crate::path_data::svgtypes_input;
use std::f64::consts::{FRAC_PI_2, TAU};

use kurbo::{Affine, BezPath, PathEl, Point, Vec2};
use svgtypes::{PathParser, PathSegment};

const PRECISION: &str = "path geometry exceeds preview precision";

#[derive(Clone, Copy)]
enum Control {
    Cubic(Point),
    Quadratic(Point),
    None,
}

pub(crate) fn curve(data: &str) -> Result<BezPath, String> {
    parse(data, |_| {})
}

pub(super) fn ellipse(cx: f64, cy: f64, rx: f64, ry: f64) -> Result<BezPath, String> {
    // Construct in unit coordinates. A diameter can exceed f64 even when
    // the center, both radii, and every actual point of the ellipse fit.
    let unit = curve("M1 0 A1 1 0 1 1 -1 0 A1 1 0 1 1 1 0 Z")?;
    let result = Affine::new([rx, 0., 0., ry, cx, cy]) * unit;
    result
        .is_finite()
        .then_some(result)
        .ok_or_else(|| PRECISION.into())
}

/// Each authored endpoint names a vertex. An arc may lower to many cubics or
/// none at all; its endpoint still contributes exactly one authored vertex.
pub(super) fn curve_with_vertices(data: &str) -> Result<(BezPath, Vec<usize>), String> {
    let mut vertices = Vec::new();
    let path = parse(data, |index| vertices.push(index))?;
    Ok((path, vertices))
}

fn parse(data: &str, mut vertex: impl FnMut(usize)) -> Result<BezPath, String> {
    let mut path = BezPath::new();
    let mut current = Point::ORIGIN;
    let mut start = current;
    let mut control = Control::None;
    let mut closed = false;

    let input = svgtypes_input(data);
    for segment in PathParser::from(input.as_ref()) {
        let segment = segment.map_err(|error| error.to_string())?;
        if closed && !matches!(segment, PathSegment::MoveTo { .. }) {
            path.move_to(current);
        }
        let abs = segment.is_abs();
        let at = |x, y| {
            if abs {
                Point::new(x, y)
            } else {
                current + Vec2::new(x, y)
            }
        };
        let previous_control = std::mem::replace(&mut control, Control::None);
        closed = false;

        let element = match segment {
            PathSegment::MoveTo { x, y, .. } => {
                start = at(x, y);
                PathEl::MoveTo(start)
            }
            PathSegment::LineTo { x, y, .. } => PathEl::LineTo(at(x, y)),
            PathSegment::HorizontalLineTo { x, .. } => {
                PathEl::LineTo(Point::new(at(x, 0.0).x, current.y))
            }
            PathSegment::VerticalLineTo { y, .. } => {
                PathEl::LineTo(Point::new(current.x, at(0.0, y).y))
            }
            PathSegment::CurveTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
                ..
            } => {
                let second = at(x2, y2);
                control = Control::Cubic(second);
                PathEl::CurveTo(at(x1, y1), second, at(x, y))
            }
            PathSegment::SmoothCurveTo { x2, y2, x, y, .. } => {
                let first = match previous_control {
                    Control::Cubic(previous) => current + (current - previous),
                    _ => current,
                };
                let second = at(x2, y2);
                control = Control::Cubic(second);
                PathEl::CurveTo(first, second, at(x, y))
            }
            PathSegment::Quadratic { x1, y1, x, y, .. } => {
                let first = at(x1, y1);
                control = Control::Quadratic(first);
                PathEl::QuadTo(first, at(x, y))
            }
            PathSegment::SmoothQuadratic { x, y, .. } => {
                let first = match previous_control {
                    Control::Quadratic(previous) => current + (current - previous),
                    _ => current,
                };
                control = Control::Quadratic(first);
                PathEl::QuadTo(first, at(x, y))
            }
            PathSegment::EllipticalArc {
                rx,
                ry,
                x_axis_rotation,
                large_arc,
                sweep,
                x,
                y,
                ..
            } => {
                let end = at(x, y);
                append_arc(
                    &mut path,
                    current,
                    end,
                    Vec2::new(rx.abs(), ry.abs()),
                    x_axis_rotation,
                    large_arc,
                    sweep,
                )?;
                current = end;
                vertex(path.elements().len() - 1);
                continue;
            }
            PathSegment::ClosePath { .. } => {
                closed = true;
                PathEl::ClosePath
            }
        };
        push(&mut path, element)?;
        if !closed {
            vertex(path.elements().len() - 1);
        }
        current = match element {
            PathEl::MoveTo(p)
            | PathEl::LineTo(p)
            | PathEl::QuadTo(_, p)
            | PathEl::CurveTo(_, _, p) => p,
            PathEl::ClosePath => start,
        };
    }

    Ok(path)
}

fn push(path: &mut BezPath, element: PathEl) -> Result<(), &'static str> {
    if !element.is_finite() {
        return Err(PRECISION);
    }
    path.push(element);
    Ok(())
}

fn rotate(vector: Vec2, sin: f64, cos: f64) -> Vec2 {
    Vec2::new(
        vector.x * cos - vector.y * sin,
        vector.x * sin + vector.y * cos,
    )
}

fn append_arc(
    path: &mut BezPath,
    start: Point,
    end: Point,
    mut radii: Vec2,
    rotation: f64,
    large_arc: bool,
    sweep: bool,
) -> Result<(), &'static str> {
    if !end.is_finite() || !radii.is_finite() || !rotation.is_finite() {
        return Err(PRECISION);
    }
    if start == end {
        return Ok(());
    }
    if radii.x == 0.0 || radii.y == 0.0 {
        return push(path, PathEl::LineTo(end));
    }

    // Work in unit-circle coordinates for the SVG endpoint-to-center
    // conversion. The perpendicular to the half-chord selects the center
    // according to the flags. Avoid forming the world-space center.
    let (sin, cos) = rotation.rem_euclid(360.0).to_radians().sin_cos();
    let difference = start - end;
    let half = if difference.is_finite() {
        difference * 0.5
    } else {
        start.to_vec2() * 0.5 - end.to_vec2() * 0.5
    };
    let half = rotate(half, -sin, cos);
    let chord = Vec2::new(half.x / radii.x, half.y / radii.y);
    let length = chord.x.hypot(chord.y);
    if !length.is_finite() || length == 0.0 {
        return Err(PRECISION);
    }
    let direction = Vec2::new(chord.x / length, chord.y / length);
    radii *= length.max(1.0);
    if !radii.is_finite() {
        return Err(PRECISION);
    }

    let chord = length.min(1.0);
    let height = ((1.0 - chord) * (1.0 + chord)).sqrt();
    let side = if large_arc == sweep { -1.0 } else { 1.0 };
    let initial = direction * chord + Vec2::new(-direction.y, direction.x) * (height * side);
    let minor_angle = 2.0 * chord.asin();
    let magnitude = if large_arc {
        TAU - minor_angle
    } else {
        minor_angle
    };
    let angle = if sweep { magnitude } else { -magnitude };

    // At most 64 cubics, with angular spans of at most pi/32. For this
    // standard tangent construction, unit-circle radial error is below
    // 2e-11, independent of the local-coordinate scale of the path.
    let count = (magnitude / (FRAC_PI_2 / 16.0)).ceil().clamp(1.0, 64.0) as usize;
    let step = angle / count as f64;
    let arm = 4.0 / 3.0 * (step / 4.0).tan();
    let to_world = |unit: Vec2| rotate(Vec2::new(unit.x * radii.x, unit.y * radii.y), sin, cos);
    let tangent = |unit: Vec2| to_world(Vec2::new(-unit.y * arm, unit.x * arm));
    let mut point = start;
    let mut unit = initial;
    for index in 1..=count {
        let theta = step * index as f64;
        let (sine, cosine) = theta.sin_cos();
        let next_unit = rotate(initial, sine, cosine);
        // cos(theta) - 1 in a form that retains small displacements.
        let displacement = rotate(initial, sine, -2.0 * (theta * 0.5).sin().powi(2));
        let next = if index == count {
            end
        } else {
            start + to_world(displacement)
        };
        push(
            path,
            PathEl::CurveTo(point + tangent(unit), next - tangent(next_unit), next),
        )?;
        point = next;
        unit = next_unit;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_relative_and_implicit_commands_across_close() {
        let path = curve("m2 3 4 5 h2 v-1 z l2 4").unwrap();
        assert_eq!(
            path.elements(),
            [
                PathEl::MoveTo(Point::new(2.0, 3.0)),
                PathEl::LineTo(Point::new(6.0, 8.0)),
                PathEl::LineTo(Point::new(8.0, 8.0)),
                PathEl::LineTo(Point::new(8.0, 7.0)),
                PathEl::ClosePath,
                PathEl::MoveTo(Point::new(2.0, 3.0)),
                PathEl::LineTo(Point::new(4.0, 7.0)),
            ],
        );
    }

    #[test]
    fn reflects_controls_only_from_the_matching_curve_family() {
        let path = curve("M0 0 c1 2 3 4 5 6 s2 3 4 5 t1 2 q3 4 5 6 t2 1").unwrap();
        assert_eq!(
            path.elements(),
            [
                PathEl::MoveTo(Point::ORIGIN),
                PathEl::CurveTo(
                    Point::new(1.0, 2.0),
                    Point::new(3.0, 4.0),
                    Point::new(5.0, 6.0)
                ),
                PathEl::CurveTo(
                    Point::new(7.0, 8.0),
                    Point::new(7.0, 9.0),
                    Point::new(9.0, 11.0)
                ),
                PathEl::QuadTo(Point::new(9.0, 11.0), Point::new(10.0, 13.0)),
                PathEl::QuadTo(Point::new(13.0, 17.0), Point::new(15.0, 19.0)),
                PathEl::QuadTo(Point::new(17.0, 21.0), Point::new(17.0, 20.0)),
            ],
        );
    }

    #[test]
    fn arc_degeneracies_follow_svg() {
        let path = curve("M1 2 a5 5 0 1 1 0 0 A0 5 0 1 1 3 4").unwrap();
        assert_eq!(
            path.elements(),
            [
                PathEl::MoveTo(Point::new(1.0, 2.0)),
                PathEl::LineTo(Point::new(3.0, 4.0))
            ],
        );
    }

    #[test]
    fn arc_length_scales_with_the_radii() {
        use kurbo::ParamCurveArclen;
        for scale in [1e-9, 1.0, 1e9] {
            let path = curve(&format!("M{scale} 0 A{scale} {scale} 0 0 1 0 {scale}")).unwrap();
            let length: f64 = path
                .segments()
                .map(|segment| segment.arclen(scale * 1e-12))
                .sum();
            assert!(
                (length / scale - FRAC_PI_2).abs() < 1e-10,
                "{length} at {scale}"
            );
            assert!(
                matches!(path.elements().last(), Some(PathEl::CurveTo(_, _, end)) if *end == Point::new(0.0, scale))
            );
        }
    }

    #[test]
    fn arc_flags_select_between_minor_and_major_sweeps() {
        use kurbo::{ParamCurveArclen, Shape};
        for sweep in [0, 1] {
            let minor = curve(&format!("M1 0 A1 1 0 0 {sweep} 0 1")).unwrap();
            let major = curve(&format!("M1 0 A1 1 0 1 {sweep} 0 1")).unwrap();
            let spaced = curve(&format!("M1 0 A1 1 0 0 , {sweep} \t, 0 1")).unwrap();
            assert_eq!(minor.elements(), spaced.elements());
            assert!(
                (minor.segments().map(|seg| seg.arclen(1e-12)).sum::<f64>() - FRAC_PI_2).abs()
                    < 1e-10
            );
            assert!(
                (major.segments().map(|seg| seg.arclen(1e-12)).sum::<f64>() - 3.0 * FRAC_PI_2)
                    .abs()
                    < 1e-10
            );
            let bounds = major.bounding_box();
            if sweep == 0 {
                assert!(bounds.x0 < -0.99 && bounds.y0 < -0.99);
            } else {
                assert!(bounds.x1 > 1.99 && bounds.y1 > 1.99);
            }
        }
    }

    #[test]
    fn corrects_radii_and_rotation_for_a_diameter() {
        use kurbo::Shape;
        let path = curve("M0 0 A1 2 90 0 1 10 0").unwrap();
        let bounds = path.bounding_box();
        assert!((bounds.x0 - 0.0).abs() < 1e-10);
        assert!((bounds.x1 - 10.0).abs() < 1e-10);
        assert!((bounds.y0 + 2.5).abs() < 1e-10);
        assert!(bounds.y1.abs() < 1e-10);
    }

    #[test]
    fn reports_unrepresentable_coordinates() {
        assert_eq!(curve("M1e308 0 l1e308 0"), Err(PRECISION.into()));
    }
}
