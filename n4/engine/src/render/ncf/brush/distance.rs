//! Arc length in the authored coordinate system for scatter. A slot at the
//! trim boundary either contributes a whole copy or none. A device-dependent
//! chord sum, even if accurate enough for painting a continuous outline, can
//! change that decision on zoom. Integrate speed on the original path.
use super::Budget;
use anyhow::{Result, ensure};
use skia_safe::{Path, PathIterRec, PathVerb, Point};

#[derive(Default)]
pub(super) struct Route<'a> {
    pub length: f64,
    pub closed: bool,
    spans: Vec<Span<'a>>,
}

struct Span<'a> {
    segment: PathIterRec<'a>,
    t: [f64; 2],
    end: f64,
}

impl<'a> Route<'a> {
    /// A close verb supplies the actual closing line. Omit zero-length
    /// contours before assigning the subpath number for seeded draws.
    pub fn measure(path: &'a Path, budget: &mut Budget) -> Result<Vec<Self>> {
        let mut routes = Vec::new();
        let mut route = Self::default();
        for segment in path.iter() {
            match segment.verb() {
                PathVerb::Move => {
                    if route.length > 0. {
                        routes.push(route);
                    }
                    route = Self::default();
                }
                PathVerb::Line | PathVerb::Close => {
                    route.closed = segment.verb() == PathVerb::Close;
                    let [_, [dx, dy]] = evaluate(&segment, 0.);
                    route.push(segment, [0., 1.], dx.hypot(dy), budget)?;
                }
                _ => {
                    let length = integral(&segment, 0., 1.);
                    route.curve(segment, [0., 1.], length, 0, budget)?;
                }
            }
        }
        if route.length > 0. {
            routes.push(route);
        }
        Ok(routes)
    }

    fn push(
        &mut self,
        segment: PathIterRec<'a>,
        t: [f64; 2],
        length: f64,
        budget: &mut Budget,
    ) -> Result<()> {
        ensure!(length.is_finite(), "nonfinite measured path length");
        if length > 0. {
            budget.spend(1., 0.)?;
            self.length += length;
            self.spans.push(Span {
                segment,
                t,
                end: self.length,
            });
        }
        Ok(())
    }

    fn curve(
        &mut self,
        segment: PathIterRec<'a>,
        [a, b]: [f64; 2],
        whole: f64,
        depth: u8,
        budget: &mut Budget,
    ) -> Result<()> {
        let mid = (a + b) * 0.5;
        let left = integral(&segment, a, mid);
        let right = integral(&segment, mid, b);
        // Subdivide only where a single quadrature step loses accuracy.
        // Cap the depth at cusps and charge every retained span.
        if depth < 16 && (left + right - whole).abs() > 1e-10 * whole {
            self.curve(segment, [a, mid], left, depth + 1, budget)?;
            self.curve(segment, [mid, b], right, depth + 1, budget)
        } else {
            self.push(segment, [a, b], left + right, budget)
        }
    }

    pub fn frame(&self, distance: f64) -> (Point, f32) {
        // A copy on a vertex takes the outgoing heading, except for the
        // physical end of an open path where only the incoming leg exists.
        let i = self
            .spans
            .partition_point(|s| s.end <= distance)
            .min(self.spans.len() - 1);
        let start = if i == 0 { 0. } else { self.spans[i - 1].end };
        let span = &self.spans[i];
        let t = span.parameter(distance - start, span.end - start);
        let [[x, y], mut delta] = evaluate(&span.segment, t);
        let mut heading = (&span.segment, t);
        // Decimal coordinates can round a shared vertex a few ulps past
        // its intended distance. Keep the center fixed. Only take the next
        // heading within that error, bounded by both neighboring spans.
        if span.t[1] == 1.
            && let Some(next) = self.spans.get(i + 1)
        {
            let error = 2. * f64::from(f32::EPSILON) * distance;
            let guard = 1e-5 * (span.end - start).min(next.end - span.end);
            if span.end - distance <= error.min(guard) {
                heading = (&next.segment, 0.);
                delta = evaluate(heading.0, 0.)[1];
            }
        }
        if delta == [0., 0.] {
            let (segment, t) = heading;
            let inside = if t == 1. {
                1. - 1e-8
            } else {
                (t + 1e-8).min(1.)
            };
            delta = evaluate(segment, inside)[1];
        }
        (
            Point::new(x as f32, y as f32),
            delta[1].atan2(delta[0]).to_degrees() as f32,
        )
    }
}

impl Span<'_> {
    fn parameter(&self, distance: f64, length: f64) -> f64 {
        let [a, b] = self.t;
        if distance <= 0. {
            return a;
        }
        if distance >= length {
            return b;
        }
        let mut t = a + (b - a) * (distance / length);
        if self.segment.points().len() == 2 {
            return t;
        }
        // Invert arc length using Newton steps within a shrinking bracket.
        let (mut lo, mut hi) = (a, b);
        for _ in 0..24 {
            let error = integral(&self.segment, a, t) - distance;
            if error.abs() <= 1e-10 * length {
                break;
            }
            if error > 0. {
                hi = t
            } else {
                lo = t
            }
            let step = t - error / speed(&self.segment, t);
            t = if step > lo && step < hi {
                step
            } else {
                (lo + hi) * 0.5
            };
        }
        t
    }
}

/// Return point and derivative. Circular and elliptical arcs are rational
/// quadratics in Skia, so both values retain the conic weight.
fn evaluate(segment: &PathIterRec<'_>, t: f64) -> [[f64; 2]; 2] {
    let u = 1. - t;
    let axis = |read: fn(&Point) -> f32| {
        let coord = |p| f64::from(read(p));
        match segment.points() {
            [a, b] => {
                let (a, b) = (coord(a), coord(b));
                [u * a + t * b, b - a]
            }
            [a, b, c] => {
                let (a, b, c) = (coord(a), coord(b), coord(c));
                let w = if segment.verb() == PathVerb::Conic {
                    f64::from(segment.conic_weight())
                } else {
                    1.
                };
                let d = u * u + 2. * w * u * t + t * t;
                [
                    (u * u * a + 2. * w * u * t * b + t * t * c) / d,
                    2. * (w * u * u * (b - a) + t * u * (c - a) + w * t * t * (c - b)) / (d * d),
                ]
            }
            [a, b, c, d] => {
                let (a, b, c, d) = (coord(a), coord(b), coord(c), coord(d));
                [
                    u * u * u * a + 3. * u * u * t * b + 3. * u * t * t * c + t * t * t * d,
                    3. * (u * u * (b - a) + 2. * u * t * (c - b) + t * t * (d - c)),
                ]
            }
            _ => unreachable!("a measured span has at least two points"),
        }
    };
    let [x, dx] = axis(|p| p.x);
    let [y, dy] = axis(|p| p.y);
    [[x, y], [dx, dy]]
}

fn speed(segment: &PathIterRec<'_>, t: f64) -> f64 {
    let [dx, dy] = evaluate(segment, t)[1];
    dx.hypot(dy)
}

/// Five-point Gauss-Legendre quadrature over [a, b].
fn integral(segment: &PathIterRec<'_>, a: f64, b: f64) -> f64 {
    let mid = (a + b) * 0.5;
    let r = (b - a) * 0.5;
    let pair = |x| speed(segment, mid - r * x) + speed(segment, mid + r * x);
    r * (0.5688888888888889 * speed(segment, mid)
        + 0.4786286704993665 * pair(0.5384693101056831)
        + 0.2369268850561891 * pair(0.906179845938664))
}
