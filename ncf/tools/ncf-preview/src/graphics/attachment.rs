//! The local, unpainted geometry against which an attached drawable is placed.
//! The host is a snapshot: a sequence can resolve its own keys at a different
//! time without resampling the geometry to which its children are attached.
use super::{Boundary, Contour, boolean, contour, path, rounded_rect::RoundedRect, trim};
use crate::Context;
use kurbo::{Affine, BezPath, ParamCurve, PathEl, PathSeg, Point, Rect, Shape, Vec2};
use roxmltree::Node;

pub(crate) struct Host {
    bounds: Option<Rect>,
    outline: Outline,
}

enum Outline {
    Empty,
    Unavailable,
    Rounded(RoundedRect),
    Directed(Result<Directed, &'static str>),
}

struct Directed {
    first: Point,
    closed: bool,
    measure: trim::MeasuredContour,
    /// Positions of authored vertices in the shared distance measure.
    vertices: Vec<f64>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Placement {
    pub(crate) point: Point,
    pub(crate) degrees: f64,
    pub(crate) clamped: bool,
}

const NONFINITE: &str = "the point is not finite";

impl Host {
    pub(crate) fn empty() -> Self {
        Self {
            bounds: None,
            outline: Outline::Empty,
        }
    }

    pub(crate) fn bounds_only(bounds: Option<Rect>) -> Self {
        Self {
            bounds,
            outline: Outline::Unavailable,
        }
    }

    pub(crate) fn scene(width: f64, height: f64) -> Self {
        Self::square_rect(Rect::new(0.0, 0.0, width, height))
    }

    fn square_rect(rect: Rect) -> Self {
        // Unlike its filled region, the perimeter survives a zero extent.
        let mut path = BezPath::new();
        path.move_to((rect.x0, rect.y0));
        path.line_to((rect.x1, rect.y0));
        path.line_to((rect.x1, rect.y1));
        path.line_to((rect.x0, rect.y1));
        path.close_path();
        Self::from_curve(path, &[], Some(rect))
    }

    pub(crate) fn geometry(ctx: &mut Context, source: Node) -> Result<Self, String> {
        if source.has_tag_name("boolean") {
            let region = boolean::region(ctx, source)?;
            return Ok(Self::bounds_only(curve_bounds(&region)));
        }
        if source.has_tag_name("path") {
            let data = ctx
                .sample
                .path_data(source)
                .map_err(|e| ctx.error(source, &e))?;
            let (curve, vertices) =
                path::curve_with_vertices(&data).map_err(|e| ctx.error(source, &e))?;
            return Ok(Self::from_curve(curve, &vertices, None));
        }
        let geometry = contour(ctx, source)?;
        if let Some(boundary) = geometry.boundary {
            let (x0, y0, x1, y1) = boundary.bbox();
            let rect = Rect::new(x0, y0, x1, y1);
            return Ok(match boundary {
                Boundary::Rect(..) => Self::square_rect(rect),
                Boundary::RoundedRect(rounded) => Self {
                    bounds: Some(rect),
                    outline: Outline::Rounded(rounded),
                },
                Boundary::Oval(cx, cy, rx, ry) => {
                    // In the limit, a collapsed ellipse still visits each
                    // extremum in clockwise order from its rightmost point.
                    let curve = if rx == 0.0 || ry == 0.0 {
                        let mut curve = BezPath::new();
                        curve.move_to((cx + rx, cy));
                        curve.line_to((cx, cy + ry));
                        curve.line_to((cx - rx, cy));
                        curve.line_to((cx, cy - ry));
                        curve.close_path();
                        curve
                    } else {
                        match path::ellipse(cx, cy, rx, ry) {
                            Ok(curve) => curve,
                            Err(_) => {
                                return Ok(Self {
                                    bounds: Some(rect),
                                    outline: Outline::Directed(Err(NONFINITE)),
                                });
                            }
                        }
                    };
                    Self::from_curve(curve, &[], Some(rect))
                }
            });
        }
        let Contour {
            trim_curve: Some(curve),
            ..
        } = geometry
        else {
            return Err(ctx.error(source, "geometry has no attachment measure"));
        };
        let vertices: Vec<_> = curve
            .iter()
            .enumerate()
            .filter_map(|(i, element)| (!matches!(element, PathEl::ClosePath)).then_some(i))
            .collect();
        Ok(Self::from_curve(curve, &vertices, None))
    }

    fn from_curve(curve: BezPath, vertices: &[usize], bounds: Option<Rect>) -> Self {
        let Some(PathEl::MoveTo(first)) = curve.elements().first() else {
            return Self::empty();
        };
        let bounds = bounds.or_else(|| curve_bounds(&curve));
        if trim::has_multiple_subpaths(&curve) {
            return Self::bounds_only(bounds);
        }
        let closed = matches!(curve.elements().last(), Some(PathEl::ClosePath));
        let directed = trim::MeasuredContour::new(&curve).map(|measure| {
            let vertices = vertices
                .iter()
                .map(|&element| {
                    let count = measure
                        .segments
                        .partition_point(|seg| seg.element <= element);
                    if count == 0 {
                        0.0
                    } else {
                        let previous = &measure.segments[count - 1];
                        previous.offset + previous.length
                    }
                })
                .collect();
            Directed {
                first: *first,
                closed,
                vertices,
                measure,
            }
        });
        Self {
            bounds,
            outline: Outline::Directed(directed),
        }
    }

    pub(crate) fn bounds(&self) -> Option<Rect> {
        self.bounds
    }

    pub(crate) fn uv(&self, u: Option<f64>, v: Option<f64>) -> Result<Placement, &'static str> {
        let Some(bounds) = self.bounds() else {
            return Ok(Placement::default());
        };
        let point = Point::new(
            u.map_or(0., |u| bound_share(bounds.x0, bounds.x1, u)),
            v.map_or(0., |v| bound_share(bounds.y0, bounds.y1, v)),
        );
        if !point.is_finite() {
            return Err(NONFINITE);
        }
        Ok(Placement {
            point,
            ..Placement::default()
        })
    }

    pub(crate) fn along(&self, value: f64) -> Result<Placement, &'static str> {
        if !value.is_finite() {
            return Err(NONFINITE);
        }
        match &self.outline {
            Outline::Empty => Ok(Placement::default()),
            Outline::Unavailable => Err("along needs a host with one contour"),
            Outline::Rounded(rect) => {
                let ((x, y), degrees) = rect.attachment(value.rem_euclid(1.0))?;
                Placement::checked(Point::new(x, y), degrees, false)
            }
            Outline::Directed(directed) => {
                let contour = directed.as_ref().map_err(|reason| *reason)?;
                let (share, clamped) = normalize(value, 1.0, contour.closed);
                contour.at(share * contour.measure.length, false, clamped)
            }
        }
    }

    pub(crate) fn vertex(&self, value: f64) -> Result<Placement, &'static str> {
        if !value.is_finite() {
            return Err(NONFINITE);
        }
        let contour = match &self.outline {
            Outline::Empty => return Ok(Placement::default()),
            Outline::Unavailable => return Err("vertex needs a host with one contour"),
            Outline::Rounded(_) => return Err("the host has no vertices"),
            Outline::Directed(directed) => directed.as_ref().map_err(|reason| *reason)?,
        };
        if contour.vertices.is_empty() {
            return Err("the host has no vertices");
        }
        let last = if contour.closed {
            contour.vertices.len()
        } else {
            contour.vertices.len() - 1
        };
        let value = if (value.round() - value).abs() <= 1e-6 {
            value.round()
        } else {
            value
        };
        let (index, clamped) = normalize(value, last as f64, contour.closed);
        let i = index.floor() as usize;
        let start = contour.vertices[i];
        let end = contour
            .vertices
            .get(i + 1)
            .copied()
            .unwrap_or(contour.measure.length);
        let distance = start + index.fract() * (end - start);
        contour.at(distance, index.fract() == 0.0, clamped)
    }
}

fn curve_bounds(curve: &BezPath) -> Option<Rect> {
    // Include a subpath consisting of just a move, alongside drawn segments.
    let mut bounds = curve
        .iter()
        .filter_map(|el| match el {
            PathEl::MoveTo(p) => Some(Rect::from_points(p, p)),
            _ => None,
        })
        .reduce(|a, b| a.union(b))?;
    if !curve.is_empty() {
        // Control coordinates, differences and the derivative's coefficients
        // can have very different magnitudes on the two axes. Solve extrema
        // in independently scaled axes, then return to local coordinates.
        let control = curve.control_box();
        let sx = trim::numerical_scale(control.x0.abs().max(control.x1.abs()));
        let sy = trim::numerical_scale(control.y0.abs().max(control.y1.abs()));
        let tight = if sx == 1.0 && sy == 1.0 {
            curve.bounding_box()
        } else {
            let normalized = Affine::scale_non_uniform(sx, sy) * curve;
            let rect = normalized.bounding_box();
            Rect::new(rect.x0 / sx, rect.y0 / sy, rect.x1 / sx, rect.y1 / sy)
        };
        bounds = bounds.union(tight);
    }
    Some(bounds)
}

fn bound_share(start: f64, end: f64, share: f64) -> f64 {
    let extent = end - start;
    if extent.is_finite() {
        extent.mul_add(share, start)
    } else {
        // Opposite-signed finite bounds can have an unrepresentably large
        // difference, even while the requested point fits.
        (end * 0.5 - start * 0.5).mul_add(share, start * 0.5) * 2.0
    }
}

fn normalize(value: f64, end: f64, closed: bool) -> (f64, bool) {
    if closed {
        let wrapped = value.rem_euclid(end);
        // A tiny negative may round back to exactly the upper endpoint.
        (if wrapped == end { 0.0 } else { wrapped }, false)
    } else {
        let clamped = value.clamp(0.0, end);
        (clamped, clamped != value)
    }
}

impl Directed {
    fn at(&self, distance: f64, bisect: bool, clamped: bool) -> Result<Placement, &'static str> {
        let runs = &self.measure.segments;
        let Some(last) = runs.last() else {
            return Placement::checked(self.first, 0., clamped);
        };
        // Exact joints use the outgoing run, including at the seam.
        let distance = if self.closed && distance == self.measure.length {
            0.0
        } else {
            distance
        };
        let following = runs.partition_point(|seg| seg.offset + seg.length <= distance);
        let segment = runs.get(following).unwrap_or(last);
        let t = segment.parameter(distance);
        let point = self.measure.to_local * segment.curve.eval(t);
        let mut degrees = direction(segment.curve, t);
        if bisect && distance == segment.offset {
            let before = following
                .checked_sub(1)
                .and_then(|i| runs.get(i))
                .or_else(|| self.closed.then_some(last));
            if let Some(before) = before {
                let arriving = direction(before.curve, 1.0);
                let turn = (degrees - arriving + 180.0).rem_euclid(360.0) - 180.0;
                if turn.abs() != 180.0 {
                    degrees = arriving + turn * 0.5;
                }
            }
        }
        Placement::checked(point, degrees, clamped)
    }
}

impl Placement {
    fn checked(point: Point, degrees: f64, clamped: bool) -> Result<Self, &'static str> {
        if point.is_finite() && degrees.is_finite() {
            Ok(Self {
                point,
                degrees,
                clamped,
            })
        } else {
            Err(NONFINITE)
        }
    }
}

/// The first distinct control of the outgoing subcurve gives its tangent.
/// At the open end, inspect the incoming controls in reverse. This also
/// handles a stationary endpoint (e.g. C0 0 0 0 80 0) without sampling epsilon.
fn direction(curve: PathSeg, t: f64) -> f64 {
    let vector = heading(curve, t);
    vector.y.atan2(vector.x).to_degrees()
}

/// The same rule as a vector: outgoing before the end of the curve and
/// incoming at its end. Zero when every control coincides.
pub(super) fn heading(curve: PathSeg, t: f64) -> Vec2 {
    // Wherever the derivative does not vanish it is the direction of travel.
    // It stays exact next to the end of the curve, where the part that
    // remains is too short to measure.
    let derivative = match curve {
        PathSeg::Line(line) => line.p1 - line.p0,
        PathSeg::Quad(q) => (q.p1 - q.p0) * (1.0 - t) + (q.p2 - q.p1) * t,
        PathSeg::Cubic(c) => {
            let s = 1.0 - t;
            (c.p1 - c.p0) * (s * s) + (c.p2 - c.p1) * (2.0 * s * t) + (c.p3 - c.p2) * (t * t)
        }
    };
    if derivative != Vec2::ZERO {
        return derivative;
    }
    let incoming = t == 1.0;
    let segment = if t > 0.0 && !incoming {
        curve.subsegment(t..1.0)
    } else {
        curve
    };
    let origin = if incoming {
        segment.end()
    } else {
        segment.start()
    };
    let controls = match (segment, incoming) {
        (PathSeg::Line(line), false) => [line.p1; 3],
        (PathSeg::Line(line), true) => [line.p0; 3],
        (PathSeg::Quad(q), false) => [q.p1, q.p2, q.p2],
        (PathSeg::Quad(q), true) => [q.p1, q.p0, q.p0],
        (PathSeg::Cubic(c), false) => [c.p1, c.p2, c.p3],
        (PathSeg::Cubic(c), true) => [c.p2, c.p1, c.p0],
    };
    controls
        .into_iter()
        .find(|p| *p != origin)
        .map_or(
            Vec2::ZERO,
            |p| if incoming { origin - p } else { p - origin },
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::ParamCurve;

    fn path_host(data: &str) -> Host {
        let (path, vertices) = path::curve_with_vertices(data).unwrap();
        Host::from_curve(path, &vertices, None)
    }
    fn near(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-7, "{a} != {b}");
    }

    #[test]
    fn arc_lowering_does_not_invent_vertices() {
        // A null arc still ends an authored segment. Its vertex duplicates
        // the preceding point. The curved arc that follows supplies one more.
        let host = path_host("M10 0 A1 1 0 0 1 10 0 A10 10 0 0 1 0 10 L0 20");
        let duplicated = host.vertex(1.).unwrap();
        assert_eq!(duplicated.point, Point::new(10., 0.));
        let half = host.vertex(1.5).unwrap();
        near(half.point.x, 5. * 2_f64.sqrt());
        near(half.point.y, 5. * 2_f64.sqrt());
        near(half.degrees, 135.);
        let joint = host.vertex(2.).unwrap();
        near(joint.degrees, 135.);
        assert_eq!(host.vertex(3.).unwrap().point, Point::new(0., 20.));
        assert!(host.vertex(4.).unwrap().clamped);
    }

    #[test]
    fn vertex_bisects_while_along_leaves_the_corner() {
        let host = path_host("M0 0 H10 H10 V10 H0 Z");
        near(host.along(0.25).unwrap().degrees, 90.);
        for share in [1., 2., 2.0000004] {
            near(host.vertex(share).unwrap().degrees, 45.);
        }
        near(host.vertex(-5.).unwrap().degrees, -45.);
        let turnback = path_host("M0 0 C0 0 0 0 10 0 C10 0 10 0 4 0");
        near(turnback.vertex(1.).unwrap().degrees.abs(), 180.);
        near(turnback.vertex(2.).unwrap().degrees.abs(), 180.);
    }

    #[test]
    fn geometry_bounds_and_collapsed_contours_remain_locatable() {
        let host = path_host("M0 30 Q50 -10 100 30 M50 60 L70 60");
        assert!(matches!(
            host.vertex(0.),
            Err("vertex needs a host with one contour")
        ));
        assert_eq!(
            host.uv(Some(0.5), Some(0.)).unwrap().point,
            Point::new(50., 10.)
        );
        assert_eq!(host.uv(None, Some(1.)).unwrap().point, Point::new(0., 60.));
        let rect = Host::square_rect(Rect::new(20., 30., 20., 80.));
        assert_eq!(rect.along(0.25).unwrap().point, Point::new(20., 55.));
        near(rect.along(0.5).unwrap().degrees, -90.);
        let singleton = path_host("M20 4");
        assert_eq!(singleton.along(0.5).unwrap().point, Point::new(20., 4.));
        assert_eq!(
            singleton.uv(Some(1.), None).unwrap().point,
            Point::new(20., 0.)
        );
        assert_eq!(singleton.vertex(0.).unwrap().degrees, 0.);
        assert_eq!(Host::empty().along(1.).unwrap().point, Point::ORIGIN);
    }

    #[test]
    fn ellipse_trim_and_attachment_use_the_same_distance() {
        let oval = Contour::simple(Boundary::Oval(50., 70., 40., 15.));
        let curve = path::curve(&oval.path).unwrap();
        let point = trim::extract(&curve, 0., 0.37)
            .unwrap()
            .segments()
            .last()
            .unwrap()
            .end();
        let host = Host::from_curve(curve, &[], None);
        let attached = host.along(0.37).unwrap();
        near(point.x, attached.point.x);
        near(point.y, attached.point.y);
        assert!(matches!(host.vertex(0.), Err("the host has no vertices")));
    }

    #[test]
    fn per_corner_radius_uses_the_same_arc_as_trim() {
        let rect = RoundedRect::new(0., 0., 100., 80., [0., 20., 0., 0.]).unwrap();
        let perimeter = 320. + std::f64::consts::PI * 10.;
        let fraction = (80. + std::f64::consts::PI * 5.) / perimeter;
        let (point, degrees) = rect.attachment(fraction).unwrap();
        near(point.0, 80. + 10. * 2_f64.sqrt());
        near(point.1, 20. - 10. * 2_f64.sqrt());
        near(degrees, 45.);
        let cut = rect.trim(&rect.path(), 0., fraction).unwrap();
        let end = path::curve(&cut).unwrap().segments().last().unwrap().end();
        near(point.0, end.x);
        near(point.1, end.y);
    }

    #[test]
    fn bounds_and_distance_survive_extreme_scales() {
        for magnitude in [1e-175, 1e308] {
            // The cubic hump is symmetric, with its maximum 3/4 of the height.
            let curve = path_host(&format!(
                "M0 0 C0 {magnitude} {magnitude} {magnitude} {magnitude} 0"
            ));
            near(curve.uv(None, Some(1.)).unwrap().point.y / magnitude, 0.75);
            let half = curve.along(0.5).unwrap();
            near(half.point.x / magnitude, 0.5);
            near(half.point.y / magnitude, 0.75);
            near(half.degrees, 0.0);
            let ellipse = path::ellipse(0., 0., magnitude, magnitude * 0.5).unwrap();
            let ellipse = Host::from_curve(ellipse, &[], None);
            let bottom = ellipse.along(0.25).unwrap();
            near(bottom.point.x / magnitude, 0.0);
            near(bottom.point.y / magnitude, 0.5);
        }
        let line = path_host("M-1e308 5 L1e308 5");
        assert_eq!(line.uv(Some(0.5), None).unwrap().point, Point::ORIGIN);
        assert_eq!(line.uv(Some(1.), None).unwrap().point.x, 1e308);
        assert!(matches!(line.uv(Some(2.), None), Err(NONFINITE)));
        // The one-unit last stretch cannot occupy a distinct distance after
        // 1e20 units. Its bounds still resolve independently.
        let mixed = path_host("M0 0 H1e20 V1");
        assert!(matches!(
            mixed.along(1.),
            Err("contour stretches exceed preview precision")
        ));
        assert_eq!(mixed.uv(None, Some(1.)).unwrap().point.y, 1.);
    }

    #[test]
    fn isolated_move_contributes_to_multi_subpath_bounds() {
        let host = path_host("M0 0L10 0M50 70");
        assert_eq!(
            host.uv(Some(1.), Some(1.)).unwrap().point,
            Point::new(50., 70.)
        );
        assert!(host.along(0.).is_err());
    }

    #[test]
    fn repeated_relative_arcs_keep_authored_vertices_and_rotated_ellipse_extrema() {
        // Semiaxes 5 and 2.5, rotated by atan2(3,4). The principal
        // axis endpoint is (4,3). Two opposite half-arcs span the ellipse.
        let turn = 3.0_f64.atan2(4.).to_degrees();
        let expanded = path_host(&format!(
            "M4 3 A5 2.5 {turn} 0 1 -4 -3 A5 2.5 {turn} 0 1 4 3 Z"
        ));
        let implicit = path_host(&format!("m4,3 a5,2.5 {turn} 01-8-6 5,2.5 {turn} 01 8,6z"));
        for host in [&expanded, &implicit] {
            let maximum = host.uv(Some(1.), Some(1.)).unwrap().point;
            near(maximum.x, 4.0_f64.hypot(1.5));
            near(maximum.y, 3.0_f64.hypot(2.0));
            assert_eq!(host.vertex(1.).unwrap().point, Point::new(-4., -3.));
            assert_eq!(host.vertex(2.).unwrap().point, Point::new(4., 3.));
        }
        let a = expanded.vertex(1.75).unwrap();
        let b = implicit.vertex(1.75).unwrap();
        near(a.point.x, b.point.x);
        near(a.point.y, b.point.y);
        near(a.degrees, b.degrees);
    }

    #[test]
    fn heading_holds_next_to_the_end_of_a_curve() {
        // A step short of the end, the part that remains is a point in
        // floating point. The direction of travel is still known.
        let curve = PathSeg::Cubic(kurbo::CubicBez::new(
            (100., 100.),
            (100., 140.),
            (160., 140.),
            (160., 100.),
        ));
        for t in [1.0 - f64::EPSILON / 2.0, 1.0 - 1e-13, 1.0] {
            let heading = heading(curve, t);
            near(heading.x / heading.hypot(), 0.);
            near(heading.y / heading.hypot(), -1.);
        }
        // A retracted handle leaves the next control to give the direction.
        let stalled = PathSeg::Cubic(kurbo::CubicBez::new(
            (0., 0.),
            (0., 0.),
            (40., 30.),
            (40., 30.),
        ));
        for t in [0.0, 1.0] {
            let heading = heading(stalled, t);
            near(heading.x / heading.hypot(), 0.8);
            near(heading.y / heading.hypot(), 0.6);
        }
    }
}
