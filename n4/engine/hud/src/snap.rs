use crate::primitives::Point;

/// Grida's alignment reach, in logical screen pixels.
pub(crate) const SNAP_REACH: f64 = 6.;

/// A decorative alignment line and its participating anchors in picture pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapGuide {
    pub from: Point,
    pub to: Point,
    anchors: [Point; 6],
}

impl SnapGuide {
    pub fn anchors(&self) -> impl Iterator<Item = Point> + '_ {
        self.anchors
            .iter()
            .copied()
            .enumerate()
            .filter_map(|(index, point)| (!self.anchors[..index].contains(&point)).then_some(point))
    }
}

/// An alignment in one picture axis. Apply the correction before showing its guide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapMatch {
    pub correction: f64,
    pub coordinate: f64,
    axis: usize,
    target: SnapTarget,
}

impl SnapMatch {
    /// `bounds` are the corrected selection envelope. Resize supplies the
    /// actual held point instead of using anchors along the envelope.
    pub(crate) fn guide(self, bounds: [f64; 4], held: Option<Point>) -> SnapGuide {
        let perpendicular = 1 - self.axis;
        let [mut start, mut end] = self.target.span;
        let moving = [bounds[perpendicular], bounds[perpendicular + 2]];
        if !self.target.frame {
            start = start.min(moving[0]);
            end = end.max(moving[1]);
        }
        let point = |along| {
            let mut point = [self.coordinate; 2];
            point[perpendicular] = along;
            point
        };
        let [a, b, c] = span_coordinates(self.target.span).map(point);
        let [d, e, f] = held
            .map_or_else(|| span_coordinates(moving), |held| [held[perpendicular]; 3])
            .map(point);
        SnapGuide {
            from: point(start),
            to: point(end),
            anchors: [a, b, c, d, e, f],
        }
    }
}

/// The corrected total translation and the guides for its two picture axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapResult {
    pub delta: Point,
    pub guides: [Option<SnapGuide>; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct SnapTarget {
    coordinate: f64,
    span: [f64; 2],
    frame: bool,
}

/// Edges and centers from one sampled gesture baseline. The editor supplies
/// eligible neighbors at the held frame and excludes the layers being edited.
#[derive(Debug)]
pub struct SnapTargets {
    axes: [Vec<SnapTarget>; 2],
}

impl SnapTargets {
    /// Each box is left, top, right, bottom in picture pixels. A line can
    /// provide snap targets along either axis. Empty boxes are ignored.
    pub fn new(frame: [f64; 4], neighbors: impl IntoIterator<Item = [f64; 4]>) -> Self {
        let mut axes = [Vec::new(), Vec::new()];
        for (bounds, frame) in std::iter::once((frame, true))
            .chain(neighbors.into_iter().map(|bounds| (bounds, false)))
            .filter(|(bounds, _)| valid(*bounds))
        {
            for (axis, targets) in axes.iter_mut().enumerate() {
                let other = 1 - axis;
                let span = [bounds[other], bounds[other + 2]];
                for coordinate in alignment_coordinates(bounds, axis) {
                    targets.push(SnapTarget {
                        coordinate,
                        span,
                        frame,
                    });
                }
            }
        }
        for targets in &mut axes {
            targets.sort_unstable_by(|a, b| {
                (a.coordinate, !a.frame, a.span)
                    .partial_cmp(&(b.coordinate, !b.frame, b.span))
                    .expect("snap targets are finite")
            });
            // Coincident lines always rank the frame first and then choose
            // by span. Keep that winner once so aligned scenes stay cheap.
            targets.dedup_by(|a, b| a.coordinate == b.coordinate);
        }
        Self { axes }
    }

    /// Align a box's moving edges or centers on one picture axis. `pixel`
    /// is the size of one logical screen pixel in picture pixels.
    pub fn nearest(&self, axis: usize, coordinates: &[f64], pixel: f64) -> Option<SnapMatch> {
        let threshold = SNAP_REACH * pixel;
        if !threshold.is_finite() || pixel <= 0. {
            return None;
        }
        let targets = self.axes.get(axis)?;
        let mut best: Option<SnapMatch> = None;
        for &coordinate in coordinates.iter().filter(|value| value.is_finite()) {
            let upper = targets.partition_point(|target| target.coordinate < coordinate);
            let lower = upper.checked_sub(1).and_then(|lower| targets.get(lower));
            for &target in [lower, targets.get(upper)].into_iter().flatten() {
                let correction = target.coordinate - coordinate;
                if correction.abs() > threshold {
                    continue;
                }
                let candidate = SnapMatch {
                    correction,
                    coordinate: target.coordinate,
                    axis,
                    target,
                };
                // Closest movement wins. Ties prefer the frame and then use
                // geometric order so scene traversal cannot change the guide.
                if best.is_none_or(|best| rank(candidate) < rank(best)) {
                    best = Some(candidate);
                }
            }
        }
        best
    }

    /// Snap the picture-space selection envelope as one body. Disabled axes
    /// keep their requested delta, allowing the caller to apply an axis lock.
    pub fn translate(
        &self,
        bounds: [f64; 4],
        mut delta: Point,
        axes: [bool; 2],
        pixel: f64,
    ) -> SnapResult {
        let moved = offset(bounds, delta);
        if !valid(moved) {
            return SnapResult {
                delta,
                guides: [None; 2],
            };
        }
        let matches = std::array::from_fn(|axis| {
            axes[axis]
                .then(|| self.nearest(axis, &alignment_coordinates(moved, axis), pixel))
                .flatten()
        });
        for (step, matched) in delta.iter_mut().zip(matches) {
            if let Some(matched) = matched {
                *step += matched.correction;
            }
        }
        let corrected = offset(bounds, delta);
        let guides = matches.map(|matched| matched.map(|matched| matched.guide(corrected, None)));
        SnapResult { delta, guides }
    }
}

fn valid([left, top, right, bottom]: [f64; 4]) -> bool {
    [left, top, right, bottom].into_iter().all(f64::is_finite)
        && left <= right
        && top <= bottom
        && (left < right || top < bottom)
}

fn alignment_coordinates(bounds: [f64; 4], axis: usize) -> [f64; 3] {
    span_coordinates([bounds[axis], bounds[axis + 2]])
}

fn span_coordinates([low, high]: [f64; 2]) -> [f64; 3] {
    [low, low.midpoint(high), high]
}

fn offset([left, top, right, bottom]: [f64; 4], [x, y]: Point) -> [f64; 4] {
    [left + x, top + y, right + x, bottom + y]
}

fn rank(matched: SnapMatch) -> (f64, bool, f64) {
    (
        matched.correction.abs(),
        !matched.target.frame,
        matched.coordinate,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: [f64; 4] = [0., 0., 200., 160.];

    #[test]
    fn translates_the_selection_envelope_to_the_frame_center_on_both_axes() {
        let targets = SnapTargets::new(FRAME, []);
        let result = targets.translate([12., 10., 32., 30.], [81., 56.], [true; 2], 1.);
        assert_eq!(result.delta, [78., 60.]);
        assert_eq!(
            result.guides,
            [
                Some(SnapGuide {
                    from: [100., 0.],
                    to: [100., 160.],
                    anchors: [
                        [100., 0.],
                        [100., 80.],
                        [100., 160.],
                        [100., 70.],
                        [100., 80.],
                        [100., 90.]
                    ],
                }),
                Some(SnapGuide {
                    from: [0., 80.],
                    to: [200., 80.],
                    anchors: [
                        [0., 80.],
                        [100., 80.],
                        [200., 80.],
                        [90., 80.],
                        [100., 80.],
                        [110., 80.]
                    ],
                }),
            ]
        );
    }

    #[test]
    fn snaps_to_neighbor_edges_and_spans_the_selection_and_neighbor() {
        let targets = SnapTargets::new(FRAME, [[64., 12., 75., 31.]]);
        let result = targets.translate([13., 44., 27., 54.], [35., 10.], [true; 2], 1.);
        assert_eq!(result.delta, [37., 10.]);
        assert_eq!(
            result.guides,
            [
                Some(SnapGuide {
                    from: [64., 12.],
                    to: [64., 64.],
                    anchors: [
                        [64., 12.],
                        [64., 21.5],
                        [64., 31.],
                        [64., 54.],
                        [64., 59.],
                        [64., 64.]
                    ],
                }),
                None,
            ]
        );
    }

    #[test]
    fn axis_lock_prevents_an_orthogonal_snap() {
        let targets = SnapTargets::new(FRAME, []);
        let result = targets.translate([12., 58., 32., 76.], [81., 0.], [true, false], 1.);
        assert_eq!(result.delta, [78., 0.]);
        assert_eq!(result.guides[1], None);
    }

    #[test]
    fn reach_scales_with_logical_screen_pixels() {
        let targets = SnapTargets::new(FRAME, []);
        assert!(targets.nearest(0, &[103.], 0.49).is_none());
        assert_eq!(targets.nearest(0, &[103.], 0.5).unwrap().correction, -3.);
        assert!(targets.nearest(0, &[113.], 2.).is_none());
        assert_eq!(targets.nearest(0, &[112.], 2.).unwrap().correction, -12.);
    }

    #[test]
    fn closest_alignment_wins_and_ties_are_independent_of_input_order() {
        let a = [96., 40., 116., 61.];
        let b = [96., 64., 114., 70.];
        let first = SnapTargets::new(FRAME, [a, b]);
        let reversed = SnapTargets::new(FRAME, [b, a]);
        assert_eq!(first.nearest(0, &[98.], 1.).unwrap().coordinate, 100.);
        assert_eq!(first.nearest(0, &[97.], 1.).unwrap().coordinate, 96.);
        assert_eq!(
            first.nearest(0, &[97.], 1.),
            reversed.nearest(0, &[97.], 1.)
        );
        assert_eq!(first.nearest(0, &[96., 99.], 1.).unwrap().correction, 0.);
    }

    #[test]
    fn ignores_empty_and_invalid_boxes_but_keeps_lines_and_fractional_targets() {
        let targets = SnapTargets::new(
            FRAME,
            [
                [20., 20., 20., 20.],
                [66., 80., f64::NAN, 100.],
                [31.75, 48., 70., 48.],
            ],
        );
        assert!(targets.nearest(0, &[20.], 1.).is_none());
        assert!(targets.nearest(1, &[f64::INFINITY], 1.).is_none());
        assert_eq!(targets.nearest(0, &[32.], 1.).unwrap().coordinate, 31.75);
        assert_eq!(
            targets.nearest(1, &[48.125], 1.).unwrap().correction,
            -0.125
        );
    }
}
