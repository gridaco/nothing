use crate::primitives::Point;

/// A positive, axis-aligned distance in picture pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurement {
    pub segment: [Point; 2],
    /// Extends the endpoint to the other box when the boxes are offset.
    pub extension: Option<[Point; 2]>,
    pub distance: f64,
}

/// Spacing from one picture-space box to another, in side order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Measurements {
    target: [f64; 4],
    sides: [Option<Measurement>; 4],
}

impl Measurements {
    /// The inputs are left, top, right and bottom in picture pixels. Disjoint
    /// boxes measure the gaps between their facing sides. Overlapping boxes
    /// measure outwards from their intersection, including containment.
    pub fn between(selection: [f64; 4], target: [f64; 4]) -> Option<Self> {
        let [left, top, right, bottom] = selection;
        let [other_left, other_top, other_right, other_bottom] = target;
        if selection.into_iter().chain(target).any(|v| !v.is_finite())
            || left > right
            || top > bottom
            || other_left > other_right
            || other_top > other_bottom
        {
            return None;
        }

        let overlap = [
            left.max(other_left),
            top.max(other_top),
            right.min(other_right),
            bottom.min(other_bottom),
        ];
        let (base, endpoints) = if overlap[0] < overlap[2] && overlap[1] < overlap[3] {
            (
                overlap,
                [
                    left.min(other_left),
                    top.min(other_top),
                    right.max(other_right),
                    bottom.max(other_bottom),
                ],
            )
        } else {
            (
                selection,
                [
                    left.min(other_right),
                    top.min(other_bottom),
                    right.max(other_left),
                    bottom.max(other_top),
                ],
            )
        };
        let center = [base[0].midpoint(base[2]), base[1].midpoint(base[3])];
        let sides = std::array::from_fn(|side| {
            let axis = side % 2;
            let cross = 1 - axis;
            let mut from = center;
            let mut to = from;
            from[axis] = base[side];
            to[axis] = endpoints[side];
            let distance = (to[axis] - from[axis]).abs();
            if distance == 0. || !distance.is_finite() {
                return None;
            }

            let mut reached = to;
            reached[cross] = to[cross].clamp(target[cross], target[cross + 2]);
            Some(Measurement {
                segment: [from, to],
                extension: (reached != to).then_some([to, reached]),
                distance,
            })
        });
        sides
            .iter()
            .any(Option::is_some)
            .then_some(Self { target, sides })
    }

    /// The secondary box that the guide measures to.
    pub fn target(&self) -> [Point; 4] {
        let [left, top, right, bottom] = self.target;
        [[left, top], [right, top], [right, bottom], [left, bottom]]
    }

    /// Nonzero distances, ordered left, top, right, bottom.
    pub fn sides(&self) -> impl Iterator<Item = &Measurement> {
        self.sides.iter().flatten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn disjoint_diagonal_boxes_measure_to_the_facing_sides() {
        let guide = Measurements::between([10., 20., 40., 50.], [60., 60., 80., 90.]).unwrap();
        assert_eq!(
            guide.sides().copied().collect::<Vec<_>>(),
            [
                Measurement {
                    segment: [[40., 35.], [60., 35.]],
                    extension: Some([[60., 35.], [60., 60.]]),
                    distance: 20.,
                },
                Measurement {
                    segment: [[25., 50.], [25., 60.]],
                    extension: Some([[25., 60.], [60., 60.]]),
                    distance: 10.,
                },
            ]
        );
    }

    #[test]
    fn the_picture_frame_reports_the_margins_around_a_contained_selection() {
        let frame = [0., 0., 1920., 1080.];
        let selection = [75., 84., 1850., 1000.];
        for (a, b) in [(selection, frame), (frame, selection)] {
            let spacing = Measurements::between(a, b).unwrap();
            assert_eq!(
                spacing
                    .sides()
                    .map(|side| side.distance)
                    .collect::<Vec<_>>(),
                [75., 84., 70., 80.]
            );
            assert!(spacing.sides().all(|side| side.extension.is_none()));
        }
    }

    #[test]
    fn overlaps_measure_from_the_shared_box() {
        let spacing = Measurements::between([0., 0., 40., 50.], [20., 10., 75., 40.]).unwrap();
        assert_eq!(
            spacing
                .sides()
                .map(|side| side.distance)
                .collect::<Vec<_>>(),
            [20., 10., 35., 10.]
        );
        assert!(spacing.sides().all(|side| side.extension.is_none()));
    }

    #[test]
    fn coincident_bounds_and_invalid_geometry_have_no_measurement() {
        let selection = [0., 0., 40., 50.];
        assert!(Measurements::between(selection, selection).is_none());
        assert!(Measurements::between(selection, [f64::NAN, 0., 80., 90.]).is_none());
        assert!(Measurements::between(selection, [5., 0., 4., 90.]).is_none());
    }
}
