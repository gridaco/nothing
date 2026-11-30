use crate::primitives::Point;
use crate::snap::{SNAP_REACH, SnapGuide, SnapMatch, SnapTargets};

/// The resize baseline, expressed as local geometry and a map to picture pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeDrag {
    pub matrix: [[f64; 3]; 2],
    /// The local side or corner held, with zero for an axis the pointer leaves fixed.
    pub edge: [i8; 2],
    pub anchor: Point,
    pub held: Point,
    /// The local center of the box, used for symmetric resize.
    pub center: Point,
    /// Left, top, right, bottom in local pixels.
    pub bounds: [f64; 4],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResizeResult {
    pub factors: Point,
    /// The fixed point in local pixels.
    pub anchor: Point,
    pub guides: [Option<SnapGuide>; 2],
}

impl ResizeDrag {
    /// Resize from the held corner or side. The pointer retains its press
    /// offset from the control. Factors remain signed through reflection.
    pub fn resize(
        &self,
        picture_delta: Point,
        constrained: bool,
        centered: bool,
        snap: Option<(&SnapTargets, f64)>,
    ) -> Option<ResizeResult> {
        let anchor = if centered { self.center } else { self.anchor };
        let span = subtract(self.held, anchor);
        let active: [bool; 2] =
            std::array::from_fn(|axis| self.edge[axis] != 0 && span[axis] != 0.);
        if active == [false; 2] {
            return None;
        }
        let [a, b, _] = self.matrix[0];
        let [c, d, _] = self.matrix[1];
        let delta = solve([a, c], [b, d], picture_delta)?;
        let mut factors = std::array::from_fn(|axis| {
            if active[axis] {
                1. + delta[axis] / span[axis]
            } else {
                1.
            }
        });
        let mut guides = [None; 2];
        if constrained {
            let [x, y] = factors.map(|factor| (factor - 1.).abs());
            factors = [if x >= y { factors[0] } else { factors[1] }; 2];
        }
        if let Some((targets, pixel)) = snap.filter(|_| picture_delta != [0.; 2]) {
            let influence = [[a * span[0], c * span[0]], [b * span[1], d * span[1]]];
            let held = self.picture(scaled(self.held, anchor, factors));
            let matches = [0, 1].map(|axis| targets.nearest(axis, &[held[axis]], pixel));
            let corrections = if matches == [None; 2] {
                None
            } else if constrained {
                snap_along(add(influence[0], influence[1]), matches, pixel)
                    .map(|(by, matches)| ([by; 2], matches))
            } else if active == [true; 2] {
                let by = matches.map(|matched| matched.map_or(0., |matched| matched.correction));
                solve(influence[0], influence[1], by).map(|by| (by, matches))
            } else {
                let axis = usize::from(active[1]);
                snap_along(influence[axis], matches, pixel).map(|(by, matches)| {
                    let mut delta = [0.; 2];
                    delta[axis] = by;
                    (delta, matches)
                })
            };
            if let Some((by, matches)) = corrections {
                factors = add(factors, by);
                let applied = self.picture(scaled(self.held, anchor, factors));
                let bounds = self.picture_bounds(anchor, factors);
                guides = std::array::from_fn(|axis| {
                    let matched = matches[axis]?;
                    let tolerance = 1e-9 * matched.coordinate.abs().max(1.);
                    ((applied[axis] - matched.coordinate).abs() <= tolerance)
                        .then(|| matched.guide(bounds, Some(applied)))
                });
            }
        }
        factors
            .into_iter()
            .all(f64::is_finite)
            .then_some(ResizeResult {
                factors,
                anchor,
                guides,
            })
    }

    fn picture(&self, [x, y]: Point) -> Point {
        self.matrix.map(|[a, b, offset]| a * x + b * y + offset)
    }

    fn picture_bounds(&self, anchor: Point, factors: Point) -> [f64; 4] {
        let [left, top, right, bottom] = self.bounds;
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        for corner in [[left, top], [right, top], [right, bottom], [left, bottom]] {
            let point = self.picture(scaled(corner, anchor, factors));
            for axis in 0..2 {
                low[axis] = low[axis].min(point[axis]);
                high[axis] = high[axis].max(point[axis]);
            }
        }
        [low[0], low[1], high[0], high[1]]
    }
}

fn snap_along(
    direction: Point,
    matches: [Option<SnapMatch>; 2],
    pixel: f64,
) -> Option<(f64, [Option<SnapMatch>; 2])> {
    let length = direction[0].hypot(direction[1]);
    let mut best: Option<(f64, f64, usize, SnapMatch)> = None;
    for (axis, matched) in matches.into_iter().enumerate() {
        let Some(matched) = matched else { continue };
        // A snap on a nearly fixed coordinate would demand a large move along
        // the allowed line even when its per-axis correction is small.
        if direction[axis].abs() <= length * 1e-10 {
            continue;
        }
        let by = matched.correction / direction[axis];
        let distance = by.abs() * length;
        if distance <= SNAP_REACH * pixel && best.is_none_or(|best| distance < best.0) {
            best = Some((distance, by, axis, matched));
        }
    }
    best.map(|(_, by, axis, matched)| {
        let mut matches = [None; 2];
        matches[axis] = Some(matched);
        (by, matches)
    })
}

fn solve([a, c]: Point, [b, d]: Point, [x, y]: Point) -> Option<Point> {
    let determinant = a * d - b * c;
    if determinant == 0. || !determinant.is_finite() {
        return None;
    }
    let result = [(d * x - b * y) / determinant, (a * y - c * x) / determinant];
    result.into_iter().all(f64::is_finite).then_some(result)
}

fn scaled(point: Point, anchor: Point, factors: Point) -> Point {
    std::array::from_fn(|axis| anchor[axis] + (point[axis] - anchor[axis]) * factors[axis])
}

fn add(a: Point, b: Point) -> Point {
    std::array::from_fn(|axis| a[axis] + b[axis])
}

fn subtract(a: Point, b: Point) -> Point {
    std::array::from_fn(|axis| a[axis] - b[axis])
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: ResizeDrag = ResizeDrag {
        matrix: [[1., 0., 10.], [0., 1., 20.]],
        edge: [1, 1],
        anchor: [0., 0.],
        held: [40., 20.],
        center: [20., 10.],
        bounds: [0., 0., 40., 20.],
    };

    fn near(actual: Point, expected: Point) {
        for (actual, expected) in actual.into_iter().zip(expected) {
            assert!((actual - expected).abs() < 1e-10, "{actual} != {expected}");
        }
    }

    #[test]
    fn scale_from_center_keeps_the_center_and_can_flip() {
        let result = BOX.resize([-30., 15.], false, true, None).unwrap();
        assert_eq!(result.anchor, BOX.center);
        near(result.factors, [-0.5, 2.5]);
        let fixed = BOX.picture(scaled(BOX.center, result.anchor, result.factors));
        near(fixed, [30., 30.]);
        near(
            BOX.picture(scaled(BOX.held, result.anchor, result.factors)),
            [20., 55.],
        );
    }

    #[test]
    fn corner_snap_solves_both_picture_axes_of_an_affine() {
        let drag = ResizeDrag {
            matrix: [[0., -2., 90.], [1., 0.5, 10.]],
            ..BOX
        };
        let targets = SnapTargets::new([0., 0., 126., 160.], []);
        let result = drag
            .resize([11., 17.], false, false, Some((&targets, 1.)))
            .unwrap();
        assert_eq!(result.anchor, drag.anchor);
        near(
            drag.picture(scaled(drag.held, result.anchor, result.factors)),
            [63., 80.],
        );
        assert_eq!(result.guides[0].unwrap().from, [63., 0.]);
        assert_eq!(result.guides[1].unwrap().to, [126., 80.]);
        assert!(
            result
                .guides
                .into_iter()
                .flatten()
                .all(|guide| guide.anchors().any(|point| point == [63., 80.]))
        );
    }

    #[test]
    fn side_and_uniform_resizes_snap_along_the_allowed_line() {
        let drag = ResizeDrag {
            matrix: [[1., 0., 10.], [0.5, 1., 20.]],
            edge: [1, 0],
            anchor: [0., 10.],
            held: [40., 10.],
            ..BOX
        };
        let targets = SnapTargets::new([0., 0., 140., 160.], []);
        for constrained in [false, true] {
            let result = drag
                .resize([17., 8.5], constrained, false, Some((&targets, 1.)))
                .unwrap();
            near(result.factors, [1.5, if constrained { 1.5 } else { 1. }]);
            assert_eq!(result.anchor, [0., 10.]);
            assert_eq!(result.guides[0].unwrap().from, [70., 0.]);
            assert_eq!(
                result.guides[0].unwrap().anchors().collect::<Vec<_>>(),
                [[70., 0.], [70., 80.], [70., 160.], [70., 60.]]
            );
            assert_eq!(result.guides[1], None);
        }
    }

    #[test]
    fn a_side_snap_cannot_jump_far_along_its_oblique_axis() {
        let drag = ResizeDrag {
            matrix: [[0.1, 0., 20.], [1., 1., 20.]],
            edge: [1, 0],
            anchor: [0., 10.],
            held: [40., 10.],
            ..BOX
        };
        let targets = SnapTargets::new([0., 0., 54., 300.], []);
        let result = drag
            .resize([0.5, 5.], false, false, Some((&targets, 1.)))
            .unwrap();
        near(result.factors, [1.125, 1.]);
        assert_eq!(result.guides, [None; 2]);
    }

    #[test]
    fn returning_to_press_leaves_the_baseline_even_with_nearby_targets() {
        let targets = SnapTargets::new([0., 0., 98., 76.], []);
        let result = BOX
            .resize([0.; 2], true, true, Some((&targets, 1.)))
            .unwrap();
        assert_eq!(result.factors, [1.; 2]);
        assert_eq!(result.guides, [None; 2]);
    }
}
