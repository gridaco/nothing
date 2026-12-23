//! Arc length in the authored coordinate system for scatter. A slot at the
//! trim boundary either contributes a whole copy or none. A device-dependent
//! chord sum, even if accurate enough for painting a continuous outline, can
//! change that decision on zoom. Integrate speed on the original path.
use super::polygons::Budget;
use anyhow::{Result, ensure};
use kurbo::{BezPath, ParamCurve, ParamCurveDeriv, PathEl, PathSeg};
use nothing_format::ncf::curve::heading;
use skia_safe::Point;

#[derive(Default)]
pub(super) struct Route {
    pub length: f64,
    pub closed: bool,
    spans: Vec<Span>,
}

struct Span {
    segment: PathSeg,
    t: [f64; 2],
    end: f64,
}

impl Route {
    /// A close verb supplies the actual closing line. Omit zero-length
    /// contours before assigning the subpath number for seeded draws.
    pub fn measure(path: &BezPath, budget: &mut Budget) -> Result<Vec<Self>> {
        let mut routes = Vec::new();
        for piece in path
            .elements()
            .chunk_by(|_, next| !matches!(next, PathEl::MoveTo(_)))
        {
            let mut route = Self {
                closed: matches!(piece.last(), Some(PathEl::ClosePath)),
                ..Self::default()
            };
            for segment in kurbo::segments(piece.iter().copied()) {
                if let PathSeg::Line(line) = segment {
                    route.push(segment, [0., 1.], (line.p1 - line.p0).hypot(), budget)?;
                } else {
                    let length = integral(&segment, 0., 1.);
                    route.curve(segment, [0., 1.], length, 0, budget)?;
                }
            }
            if route.length > 0. {
                routes.push(route);
            }
        }
        Ok(routes)
    }

    fn push(
        &mut self,
        segment: PathSeg,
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
        segment: PathSeg,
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
        let at = span.segment.eval(t);
        let mut delta = heading(span.segment, t);
        // Decimal coordinates can round a shared vertex a few ulps past
        // its intended distance. Keep the center fixed. Only take the next
        // heading within that error, bounded by both neighboring spans.
        if span.t[1] == 1.
            && let Some(next) = self.spans.get(i + 1)
        {
            let error = 2. * f64::EPSILON * distance.max(at.x.abs()).max(at.y.abs());
            let guard = 1e-5 * (span.end - start).min(next.end - span.end);
            if span.end - distance <= error.min(guard) {
                delta = heading(next.segment, 0.);
            }
        }
        (
            Point::new(at.x as f32, at.y as f32),
            delta.y.atan2(delta.x).to_degrees() as f32,
        )
    }
}

impl Span {
    fn parameter(&self, distance: f64, length: f64) -> f64 {
        let [a, b] = self.t;
        if distance <= 0. {
            return a;
        }
        if distance >= length {
            return b;
        }
        let mut t = a + (b - a) * (distance / length);
        if matches!(self.segment, PathSeg::Line(_)) {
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

fn speed(segment: &PathSeg, t: f64) -> f64 {
    match segment {
        PathSeg::Line(line) => (line.p1 - line.p0).hypot(),
        PathSeg::Quad(q) => q.deriv().eval(t).to_vec2().hypot(),
        PathSeg::Cubic(c) => c.deriv().eval(t).to_vec2().hypot(),
    }
}

/// Five-point Gauss-Legendre quadrature over [a, b].
fn integral(segment: &PathSeg, a: f64, b: f64) -> f64 {
    let mid = (a + b) * 0.5;
    let r = (b - a) * 0.5;
    let pair = |x| speed(segment, mid - r * x) + speed(segment, mid + r * x);
    r * (0.5688888888888889 * speed(segment, mid)
        + 0.4786286704993665 * pair(0.5384693101056831)
        + 0.2369268850561891 * pair(0.906179845938664))
}
