//! Where a bend so tight that neighboring normals meet turns the artwork over.
use super::{
    contour::Section,
    fit::Fit,
    polygons::{Budget, split},
};
use anyhow::Result;
use skia_safe::Point;

/// Share of a slab over which a fold that ends at once leaves the artwork.
const RAMP: f32 = 1e-3;

/// The line in the artwork beyond which a run's bends turn the artwork
/// over, on one side of the center line. Its image is the path of the points
/// where neighboring normals meet.
pub(super) struct Fold {
    /// Artwork x where the line changes direction, each past the one before.
    edges: Vec<f32>,
    /// Artwork y of the line at each edge. Where the run does not fold on
    /// this side the line runs outside the artwork box.
    lines: Vec<f32>,
    /// Which side of the center line it lies on.
    sign: f32,
}

impl Fold {
    pub(super) fn new(sections: &[Section], fit: &Fit<'_>, sign: f32) -> Option<Self> {
        let own = |section: &Section| {
            section
                .fold
                .filter(|[first, _]| (*first > 0.) == (sign > 0.))
        };
        if !sections.iter().any(|section| own(section).is_some()) {
            return None;
        }
        let height = fit.size[1];
        let middle = height / 2.;
        let away = middle + sign * height;
        // The artwork y that lies `offset` from the contour at a distance.
        // Where the mark has no width nothing folds.
        let line = |offset: f32, distance: f32| {
            let width = fit.width(distance);
            if width > 0. {
                (middle + offset * height / width).clamp(-height, 2. * height)
            } else {
                away
            }
        };
        let (mut edges, mut lines) = (Vec::new(), Vec::new());
        for index in 0..=sections.len() {
            let before = index.checked_sub(1).map(|index| &sections[index]);
            let after = sections.get(index);
            let distance = after.map_or_else(|| sections[index - 1].to, |section| section.from);
            let at = fit.x(distance);
            let folds = (before.and_then(own), after.and_then(own));
            // Where a bend begins or ends at once, so does its fold. The
            // line leaves the artwork across a sliver of the unfolded slab.
            if let ((None, Some(_)), Some(slab)) = (folds, before) {
                edges.push(at - (fit.x(slab.to) - fit.x(slab.from)) * RAMP);
                lines.push(away);
            }
            edges.push(at);
            lines.push(match folds {
                (Some([_, before]), Some([after, _])) => line((before + after) / 2., distance),
                (Some([_, only]), None) | (None, Some([only, _])) => line(only, distance),
                (None, None) => away,
            });
            if let ((Some(_), None), Some(slab)) = (folds, after) {
                edges.push(at + (fit.x(slab.to) - fit.x(slab.from)) * RAMP);
                lines.push(away);
            }
        }
        // Far along the artwork a ramp is shorter than the spacing of the
        // values that hold it, and would have no width. Keep each edge past
        // the one before it, so the line has one value at every x.
        for index in 1..edges.len() {
            if edges[index] <= edges[index - 1] {
                edges[index] = edges[index - 1].next_up();
            }
        }
        Some(Self { edges, lines, sign })
    }

    fn at(&self, x: f32) -> f32 {
        let last = self.edges.len() - 1;
        let slab = self.edges.partition_point(|edge| *edge <= x).clamp(1, last) - 1;
        let width = self.edges[slab + 1] - self.edges[slab];
        let within = if width > 0. {
            ((x - self.edges[slab]) / width).clamp(0., 1.)
        } else {
            0.
        };
        self.lines[slab] + (self.lines[slab + 1] - self.lines[slab]) * within
    }

    /// The part of a closed polygon on the near side of the line, where the
    /// contour runs, or on the far side.
    pub(super) fn part(
        &self,
        polygon: &[Point],
        near: bool,
        budget: &mut Budget,
    ) -> Result<Vec<Point>> {
        let polygon = split(polygon, &self.edges[1..self.edges.len() - 1], budget)?;
        let facing = if near { self.sign } else { -self.sign };
        // The line is straight between its edges and so is every edge of
        // the polygon, so the side changes evenly along each one.
        let sides: Vec<f32> = polygon
            .iter()
            .map(|point| (self.at(point.x) - point.y) * facing)
            .collect();
        if sides.iter().all(|side| *side >= 0.) {
            return Ok(polygon);
        }
        let mut kept: Vec<(Point, bool)> = Vec::new();
        for (index, a) in polygon.iter().enumerate() {
            let next = (index + 1) % polygon.len();
            let (b, from, to) = (polygon[next], sides[index], sides[next]);
            if (from >= 0.) != (to >= 0.) {
                budget.spend(1., 0.)?;
                let share = from / (from - to);
                kept.push((
                    Point::new(a.x + (b.x - a.x) * share, a.y + (b.y - a.y) * share),
                    true,
                ));
            }
            if to >= 0. {
                kept.push((b, false));
            }
        }
        // Between the place where the outline leaves this side and the
        // place where it returns, the part follows the line.
        let mut out = Vec::with_capacity(kept.len());
        for (index, (point, leaves)) in kept.iter().enumerate() {
            out.push(*point);
            let (next, returns) = kept[(index + 1) % kept.len()];
            if *leaves && returns {
                let (low, high) = (point.x.min(next.x), point.x.max(next.x));
                let passed = self.edges.partition_point(|edge| *edge <= low)
                    ..self.edges.partition_point(|edge| *edge < high);
                budget.spend(passed.len() as f64, 0.)?;
                let line = passed.map(|edge| Point::new(self.edges[edge], self.lines[edge]));
                if point.x <= next.x {
                    out.extend(line);
                } else {
                    out.extend(line.rev());
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        Kind,
        tests::{BOX, artwork, covers, fitted, sampled},
    };

    #[test]
    fn folded_artwork_adds_to_what_it_lands_on() {
        // A circle of radius 10 stroked 60 wide: the inner half of the
        // artwork crosses the center and lands on the far side.
        let art = artwork(100., 20., BOX);
        let mark = fitted(
            &art,
            Kind::Stretch,
            "M60 50A10 10 0 0 1 40 50A10 10 0 0 1 60 50Z",
            60.,
        );
        // The lap's two ends lie along y = 50 to the right of the center,
        // and a point on an edge has no side. Probe beside them.
        for (x, y) in [(50., 50.), (55., 55.), (50., 65.), (88., 51.), (50., 11.)] {
            assert!(covers(&mark, x, y), "({x}, {y})");
        }
        assert!(!covers(&mark, 91., 51.) && !covers(&mark, 50., 9.));
    }

    #[test]
    fn a_tight_hook_after_a_long_lead_is_read() {
        // A lead of 550 into a hook far tighter than half the width, with a
        // small kink in it. For one slab at the kink the normals meet on the
        // other side of the route. That fold begins and ends at once, and
        // this far along the artwork its ramps are shorter than the spacing
        // of the values that hold them.
        let art = artwork(100., 20., BOX);
        let mark = fitted(
            &art,
            Kind::Stretch,
            "M0 100H550C550.12 100 550.24 99.96 550.32 99.88C550.4 99.81 550.45 99.7 550.46 99.6",
            84.,
        );
        // The lead is the plain band.
        assert!(covers(&mark, 300., 59.) && !covers(&mark, 300., 57.));
        // The outside of the hook sweeps a quarter turn about its end, and
        // nothing lies beyond the last column.
        assert!(covers(&mark, 570., 120.) && !covers(&mark, 585., 135.));
        assert!(!covers(&mark, 575., 85.));
        // No ink strays from the band and the sweep. Sample the square of
        // 200 units that has the hook at its middle.
        let fill = |canvas: &skia_safe::Canvas| {
            let mut paint = skia_safe::Paint::default();
            paint.set_anti_alias(true);
            canvas.translate((-450., 0.));
            canvas.draw_path(&mark, &paint);
        };
        let ink = sampled(4, &fill);
        for y in 0..200usize {
            for x in 0..200usize {
                let outside = !(57..143).contains(&y) || x >= 144 || (x >= 102 && y <= 97);
                assert!(
                    !outside || ink[y * 200 + x] < 8.,
                    "({}, {y}): {}",
                    x + 450,
                    ink[y * 200 + x]
                );
            }
        }
        assert!(ink[100 * 200 + 90] >= 255. && ink[120 * 200 + 120] >= 255.);
    }
}
