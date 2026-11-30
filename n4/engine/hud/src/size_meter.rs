use crate::primitives::Point;
use std::f64::consts::{FRAC_PI_2, PI};
use std::fmt::Write as _;

/// A selection measurement and the edge that carries its screen-space label.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizeMeter {
    /// Lengths of the selection's local axes after projection into picture pixels.
    pub size: [f64; 2],
    /// Midpoint of the chosen edge, in picture pixels.
    pub anchor: Point,
    /// Clockwise edge angle in radians, normalized to keep text upright.
    pub angle: f64,
    /// Outward unit normal. The painter offsets the label along it in screen pixels.
    pub outward: Point,
}

impl SizeMeter {
    /// Measure a single oriented box or the picture-space envelope of several.
    pub fn for_selection(quads: impl IntoIterator<Item = [Point; 4]>) -> Option<Self> {
        let mut quads = quads.into_iter().filter(finite);
        let first = quads.next()?;
        let Some(second) = quads.next() else {
            return Self::from_quad(first);
        };
        let mut low = first[0];
        let mut high = first[0];
        for point in [first, second].into_iter().chain(quads).flatten() {
            for axis in 0..2 {
                low[axis] = low[axis].min(point[axis]);
                high[axis] = high[axis].max(point[axis]);
            }
        }
        let [left, top] = low;
        let [right, bottom] = high;
        Self::from_quad([[left, top], [right, top], [right, bottom], [left, bottom]])
    }

    /// `quad` lists the projected local top-left, top-right, bottom-right,
    /// and bottom-left corners. A mirrored selection reverses their winding.
    pub fn from_quad(quad: [Point; 4]) -> Option<Self> {
        if !finite(&quad) {
            return None;
        }
        let [left, right, _, bottom] = quad;
        let difference = |from: Point, to: Point| [to[0] - from[0], to[1] - from[1]];
        let [ax, ay] = difference(left, right);
        let [bx, by] = difference(left, bottom);
        let size = [ax.hypot(ay), bx.hypot(by)];
        if !size.iter().all(|length| length.is_finite()) || size == [0.; 2] {
            return None;
        }
        let winding = if (ax / size[0]) * (by / size[1]) < (ay / size[0]) * (bx / size[1]) {
            -1.
        } else {
            1.
        };
        let mut lowest: Option<Self> = None;
        for (from, to) in quad.into_iter().zip(quad.into_iter().cycle().skip(1)) {
            let [dx, dy] = difference(from, to);
            let length = dx.hypot(dy);
            if length == 0. || !length.is_finite() {
                continue;
            }
            let outward = [winding * (dy / length), winding * (-dx / length)];
            let anchor = [from[0].midpoint(to[0]), from[1].midpoint(to[1])];
            // Prefer the edge that faces down most directly. This avoids
            // choosing a near-vertical edge just because a long box tilts.
            if lowest.is_none_or(|best| {
                (outward[1], anchor[1], outward[0])
                    > (best.outward[1], best.anchor[1], best.outward[0])
            }) {
                let mut angle = dy.atan2(dx);
                if angle > FRAC_PI_2 {
                    angle -= PI;
                } else if angle <= -FRAC_PI_2 {
                    angle += PI;
                }
                lowest = Some(Self {
                    size,
                    anchor,
                    angle,
                    outward,
                });
            }
        }
        lowest
    }

    /// Dimensions rounded to one decimal, omitting an empty fractional part.
    pub fn label(&self) -> String {
        let mut label = String::new();
        for (dimension, separator) in self.size.into_iter().zip(["", " × "]) {
            let rounded = if dimension.fract() == 0. {
                dimension
            } else {
                (dimension * 10.).round() / 10.
            };
            let precision = usize::from(rounded.fract() != 0.);
            write!(label, "{separator}{rounded:.precision$}").unwrap();
        }
        label
    }
}

fn finite(quad: &[Point; 4]) -> bool {
    quad.iter().flatten().all(|value| value.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUAD: [Point; 4] = [[0., 0.], [80., 0.], [80., 20.], [0., 20.]];

    fn near(actual: [f64; 2], expected: [f64; 2]) {
        for (actual, expected) in actual.into_iter().zip(expected) {
            assert!((actual - expected).abs() < 1e-10, "{actual} != {expected}");
        }
    }

    #[test]
    fn the_meter_centers_below_the_box() {
        let meter = SizeMeter::from_quad(QUAD).unwrap();
        assert_eq!(meter.size, [80., 20.]);
        assert_eq!(meter.anchor, [40., 20.]);
        assert_eq!(meter.angle, 0.);
        assert_eq!(meter.outward, [0., 1.]);
    }

    #[test]
    fn a_wide_tilted_box_uses_the_edge_that_faces_down() {
        let angle = PI / 6.;
        let (sin, cos) = angle.sin_cos();
        let rotate = |[x, y]: Point| [x * cos - y * sin, x * sin + y * cos];
        let meter = SizeMeter::from_quad(QUAD.map(rotate)).unwrap();
        near(meter.size, [80., 20.]);
        near(meter.anchor, rotate([40., 20.]));
        near(meter.outward, [-sin, cos]);
        assert!((meter.angle - angle).abs() < 1e-10);
    }

    #[test]
    fn a_quarter_turn_moves_the_label_to_the_new_bottom_side() {
        let meter = SizeMeter::from_quad(QUAD.map(|[x, y]| [-y, x])).unwrap();
        assert_eq!(meter.size, [80., 20.]);
        assert_eq!(meter.anchor, [-10., 80.]);
        assert_eq!(meter.angle, 0.);
        assert_eq!(meter.outward, [0., 1.]);
    }

    #[test]
    fn mirrored_and_sheared_boxes_keep_local_dimensions_and_an_outward_label() {
        let meter = SizeMeter::from_quad(QUAD.map(|[x, y]| [-2. * x + y, 2. * y])).unwrap();
        near(meter.size, [160., 20. * 5_f64.sqrt()]);
        assert_eq!(meter.anchor, [-60., 40.]);
        assert_eq!(meter.angle, 0.);
        assert_eq!(meter.outward, [0., 1.]);
    }

    #[test]
    fn a_geometry_with_only_one_nonzero_axis_can_still_show_a_size() {
        let meter = SizeMeter::from_quad(QUAD.map(|[x, _]| [x, 0.])).unwrap();
        assert_eq!(meter.size, [80., 0.]);
        assert_eq!(meter.anchor, [40., 0.]);
        assert_eq!(meter.outward, [0., 1.]);
        assert!(SizeMeter::from_quad([[1., 2.]; 4]).is_none());
        assert!(SizeMeter::from_quad([[f64::NAN, 0.]; 4]).is_none());
    }

    #[test]
    fn several_boxes_show_one_picture_space_envelope() {
        let rotated = QUAD.map(|[x, y]| [100. - y, x - 10.]);
        assert_eq!(
            SizeMeter::for_selection([rotated]),
            SizeMeter::from_quad(rotated)
        );
        let meter = SizeMeter::for_selection([QUAD, rotated]).unwrap();
        assert_eq!(meter.size, [100., 80.]);
        assert_eq!(meter.anchor, [50., 70.]);
        assert_eq!(meter.angle, 0.);
        assert_eq!(meter.outward, [0., 1.]);
        assert!(SizeMeter::for_selection([]).is_none());
    }

    #[test]
    fn the_label_rounds_to_one_decimal_and_omits_integral_fractions() {
        let meter = SizeMeter::from_quad(QUAD.map(|[x, y]| [x * 1.001, y * 1.0001])).unwrap();
        assert_eq!(meter.label(), "80.1 × 20");
    }
}
