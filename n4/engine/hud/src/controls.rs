const CORNER_REACH: f64 = 7.;
const EDGE_REACH: f64 = 4.;
const ROTATE_REACH: f64 = 22.;
const MIN_EDGE_LENGTH: f64 = 20.;
const MIN_CONTROL_SIZE: f64 = 12.;
const SMALL_BODY_SIZE: f64 = 36.;

const CORNERS: [[i8; 2]; 4] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];
const SIDES: [[i8; 2]; 4] = [[0, -1], [1, 0], [0, 1], [-1, 0]];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlKind {
    Move,
    Rotate,
    Scale,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    pub kind: ControlKind,
    /// The side or corner on the layer's own axes.
    pub edge: [i8; 2],
    /// Clockwise from screen right, in degrees.
    pub angle: f64,
}

/// The bounds and pose used by both control layout and gesture anchors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransformBox {
    bounds: [f64; 4],
    local_to_picture: [[f64; 3]; 2],
}

impl TransformBox {
    /// `bounds` are left, top, right, bottom in local pixels. The affine rows
    /// map local points into picture pixels.
    pub const fn new(bounds: [f64; 4], local_to_picture: [[f64; 3]; 2]) -> Self {
        Self {
            bounds,
            local_to_picture,
        }
    }

    pub fn local_to_picture(&self) -> [[f64; 3]; 2] {
        self.local_to_picture
    }

    pub fn local_bounds(&self) -> [f64; 4] {
        self.bounds
    }

    pub fn quad(&self) -> [[f64; 2]; 4] {
        CORNERS.map(|edge| self.picture_point(self.anchor(edge)))
    }

    /// The named side's midpoint or corner, in local pixels.
    pub fn anchor(&self, [x, y]: [i8; 2]) -> [f64; 2] {
        let [left, top, right, bottom] = self.bounds;
        [along(x, left, right), along(y, top, bottom)]
    }

    pub fn picture_point(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        self.local_to_picture
            .map(|[across, down, origin]| across * x + down * y + origin)
    }
}

/// Which gestures the editor can apply to the supplied box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransformCapabilities {
    pub translate: bool,
    /// Resize along the local x and y axes. A corner uses both axes.
    pub resize: [bool; 2],
    pub rotate: bool,
}

impl TransformCapabilities {
    pub const NONE: Self = Self {
        translate: false,
        resize: [false; 2],
        rotate: false,
    };

    pub const FULL: Self = Self {
        translate: true,
        resize: [true; 2],
        rotate: true,
    };
}

/// An editable box's projections, evaluated in logical screen pixels.
pub struct TransformControls {
    origin: [f64; 2],
    axes: [[f64; 2]; 2],
    size: [f64; 2],
    det: f64,
    pixel: f64,
    capabilities: TransformCapabilities,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Priority {
    SmallEdge,
    SmallBody,
    Corner,
    Edge,
    Body,
    Rotation,
}

fn cross([x, y]: [f64; 2], [u, v]: [f64; 2]) -> f64 {
    x * v - y * u
}

fn along(side: i8, low: f64, high: f64) -> f64 {
    match side {
        -1 => low,
        1 => high,
        _ => (low + high) / 2.,
    }
}

impl TransformControls {
    /// `pixel` is one logical screen pixel in picture pixels.
    pub fn new(
        transform: &TransformBox,
        capabilities: TransformCapabilities,
        pixel: f64,
    ) -> Option<Self> {
        if capabilities == TransformCapabilities::NONE {
            return None;
        }
        let [left, top, right, bottom] = transform.bounds;
        let [[a, c, _], [b, d, _]] = transform.local_to_picture;
        let across = a.hypot(b);
        let down = c.hypot(d);
        let axes = [[a / across, b / across], [c / down, d / down]];
        let det = cross(axes[0], axes[1]);
        let size = [
            (right - left) * across / pixel,
            (bottom - top) * down / pixel,
        ];
        let origin = transform.picture_point([left, top]);
        (pixel.is_finite()
            && pixel > 0.
            && det.is_finite()
            && det.abs() > 1e-9
            && size.iter().all(|v| v.is_finite() && *v >= 0.)
            && origin.iter().all(|v| v.is_finite()))
        .then_some(Self {
            origin,
            axes,
            size,
            det,
            pixel,
            capabilities,
        })
    }

    fn perimeter(&self) -> bool {
        self.size.into_iter().all(|side| side >= MIN_CONTROL_SIZE)
    }

    fn offset(&self, [u, v]: [f64; 2]) -> [f64; 2] {
        let [[a, b], [c, d]] = self.axes;
        [a * u + c * v, b * u + d * v]
    }

    fn anchor(&self, edge: [i8; 2]) -> [f64; 2] {
        std::array::from_fn(|axis| along(edge[axis], 0., self.size[axis]))
    }

    /// Picture-space centers for the visible corner knobs. Other controls are
    /// virtual. Tiny selections keep their body and lose their perimeter.
    pub fn corner_marks(&self) -> Option<[[f64; 2]; 4]> {
        (self.perimeter() && self.capabilities.resize == [true; 2]).then(|| {
            CORNERS.map(|edge| {
                let [u, v] = self.offset(self.anchor(edge));
                [
                    self.origin[0] + u * self.pixel,
                    self.origin[1] + v * self.pixel,
                ]
            })
        })
    }

    pub fn hit(&self, point: [f64; 2]) -> Option<Control> {
        let delta = std::array::from_fn(|axis| (point[axis] - self.origin[axis]) / self.pixel);
        let at = [
            cross(delta, self.axes[1]) / self.det,
            cross(self.axes[0], delta) / self.det,
        ];
        if !at.iter().all(|value| value.is_finite()) {
            return None;
        }
        let normal = self.det.abs();
        let altitude = self.size.map(|side| side * normal);
        let small = altitude.into_iter().any(|span| span < SMALL_BODY_SIZE);
        let inside = (0..2).all(|axis| (0. ..=self.size[axis]).contains(&at[axis]));
        let mut best = None;
        let mut offer = |priority, distance: f64, kind, edge| {
            if best.is_none_or(|(rank, nearest, _, _)| {
                priority < rank || (priority == rank && distance < nearest)
            }) {
                best = Some((priority, distance, kind, edge));
            }
        };
        if inside && self.capabilities.translate {
            let rank = if small {
                Priority::SmallBody
            } else {
                Priority::Body
            };
            offer(rank, 0., ControlKind::Move, [0, 0]);
        }
        let resize = self.capabilities.resize;
        let corners = resize == [true; 2];
        let rotate = self.capabilities.rotate;
        if self.perimeter() && (rotate || resize[0] || resize[1]) {
            // Preserve a run for edge resize before reserving room for the
            // inward part of the corner on each of its axes.
            let inset = if corners {
                self.size
                    .map(|side| ((side - MIN_EDGE_LENGTH) / 2.).clamp(0., CORNER_REACH))
            } else {
                [0.; 2]
            };
            if corners || rotate {
                for edge in CORNERS {
                    let anchor = self.anchor(edge);
                    let relative = std::array::from_fn(|axis| at[axis] - anchor[axis]);
                    let [x, y] = self.offset(relative);
                    let distance_squared = x * x + y * y;
                    if corners
                        && distance_squared <= CORNER_REACH * CORNER_REACH
                        && (0..2).all(|axis| relative[axis] * -f64::from(edge[axis]) <= inset[axis])
                    {
                        offer(Priority::Corner, distance_squared, ControlKind::Scale, edge);
                    }
                    if rotate && !inside && distance_squared <= ROTATE_REACH * ROTATE_REACH {
                        offer(
                            Priority::Rotation,
                            distance_squared,
                            ControlKind::Rotate,
                            edge,
                        );
                    }
                }
            }
            for edge in SIDES {
                let axis = usize::from(edge[0] == 0);
                if !resize[axis] {
                    continue;
                }
                let along = 1 - axis;
                let bound = self.anchor(edge)[axis];
                let distance = (at[axis] - bound).abs() * normal;
                // The inward strip leaves the center of a narrow box to move,
                // even when shear brings opposite sides close on screen.
                let reach = if inside && small {
                    EDGE_REACH.min(altitude[axis] / 4.)
                } else {
                    EDGE_REACH
                };
                if distance <= reach
                    && (inset[along]..=self.size[along] - inset[along]).contains(&at[along])
                {
                    let rank = if small {
                        Priority::SmallEdge
                    } else {
                        Priority::Edge
                    };
                    offer(rank, distance * distance, ControlKind::Scale, edge);
                }
            }
        }
        let (_, _, kind, edge) = best?;
        let [x, y] = self.offset(edge.map(f64::from));
        Some(Control {
            kind,
            edge,
            angle: y.atan2(x).to_degrees() + 0.,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDENTITY: [[f64; 3]; 2] = [[1., 0., 0.], [0., 1., 0.]];

    fn rect(width: f64, height: f64, pixel: f64) -> TransformControls {
        let geometry = TransformBox::new([0., 0., width, height], IDENTITY);
        TransformControls::new(&geometry, TransformCapabilities::FULL, pixel).unwrap()
    }

    fn hit(layout: &TransformControls, point: [f64; 2]) -> Option<(ControlKind, [i8; 2])> {
        layout
            .hit(point)
            .map(|control| (control.kind, control.edge))
    }

    #[test]
    fn tiny_selection_still_moves_after_its_corner_marks_and_hits_disappear() {
        let tiny = rect(8., 8., 1.);
        assert_eq!(hit(&tiny, [4., 4.]), Some((ControlKind::Move, [0, 0])));
        assert_eq!(hit(&tiny, [0., 0.]), Some((ControlKind::Move, [0, 0])));
        assert_eq!(hit(&tiny, [-2., -2.]), None);
        assert_eq!(hit(&tiny, [-10., -10.]), None);
        assert_eq!(tiny.corner_marks(), None);

        let zoomed = rect(8., 8., 0.5);
        assert_eq!(zoomed.corner_marks().unwrap()[0], [0., 0.]);
        assert_eq!(
            hit(&zoomed, [-2., -2.]),
            Some((ControlKind::Scale, [-1, -1]))
        );
        assert_eq!(hit(&zoomed, [4., 4.]), Some((ControlKind::Move, [0, 0])));
    }

    #[test]
    fn a_narrow_box_keeps_both_edges_and_the_body_reachable() {
        let narrow = rect(20., 100., 1.);
        assert_eq!(hit(&narrow, [10., 50.]), Some((ControlKind::Move, [0, 0])));
        assert_eq!(
            hit(&narrow, [10., -2.]),
            Some((ControlKind::Scale, [0, -1]))
        );
        assert_eq!(hit(&narrow, [1., 50.]), Some((ControlKind::Scale, [-1, 0])));
        assert_eq!(
            hit(&narrow, [-3., -3.]),
            Some((ControlKind::Scale, [-1, -1]))
        );
        assert_eq!(
            hit(&narrow, [-9., -10.]),
            Some((ControlKind::Rotate, [-1, -1]))
        );
        assert_eq!(narrow.corner_marks().unwrap()[1], [20., 0.]);
    }

    #[test]
    fn a_comfortable_corner_has_larger_reach_than_its_visible_knob() {
        let wide = rect(80., 40., 1.);
        assert_eq!(
            wide.corner_marks().unwrap(),
            [[0., 0.], [80., 0.], [80., 40.], [0., 40.]]
        );
        assert_eq!(hit(&wide, [84., 44.]), Some((ControlKind::Scale, [1, 1])));
        assert_eq!(hit(&wide, [80., 20.]), Some((ControlKind::Scale, [1, 0])));
        assert_eq!(hit(&wide, [40., 20.]), Some((ControlKind::Move, [0, 0])));
        assert_eq!(hit(&wide, [91., 51.]), Some((ControlKind::Rotate, [1, 1])));
        assert_eq!(hit(&wide, [103., 51.]), None);
        assert_eq!(wide.hit([80., 40.]).unwrap().angle, 45.);
    }

    #[test]
    fn rotation_and_reflection_keep_handles_on_the_authored_axes() {
        let bounds = [0., 0., 80., 40.];
        let rotated = TransformBox::new(bounds, [[0., -1., 100.], [1., 0., 50.]]);
        let rotated = TransformControls::new(&rotated, TransformCapabilities::FULL, 1.).unwrap();
        assert_eq!(rotated.corner_marks().unwrap()[1], [100., 130.]);
        assert_eq!(
            hit(&rotated, [101., 131.]),
            Some((ControlKind::Scale, [1, -1]))
        );
        assert_eq!(rotated.hit([101., 131.]).unwrap().angle, 45.);

        let mirrored = TransformBox::new(bounds, [[-1., 0., 100.], [0., 1., 50.]]);
        let mirrored = TransformControls::new(&mirrored, TransformCapabilities::FULL, 1.).unwrap();
        assert_eq!(mirrored.corner_marks().unwrap()[1], [20., 50.]);
        assert_eq!(
            hit(&mirrored, [19., 49.]),
            Some((ControlKind::Scale, [1, -1]))
        );
        assert_eq!(mirrored.hit([19., 49.]).unwrap().angle, -135.);
    }

    #[test]
    fn skew_controls_use_the_parallelogram_and_perpendicular_distance() {
        let skew = TransformBox::new([0., 0., 80., 70.], [[1., 0.8, 0.], [0., 0.6, 0.]]);
        let skew = TransformControls::new(&skew, TransformCapabilities::FULL, 1.).unwrap();
        assert_eq!(hit(&skew, [68., 21.]), Some((ControlKind::Move, [0, 0])));
        assert_eq!(hit(&skew, [40., -3.]), Some((ControlKind::Scale, [0, -1])));
        assert_eq!(hit(&skew, [3., 39.]), None);
    }

    #[test]
    fn grip_anchors_and_marks_use_the_same_local_bounds_and_affine() {
        let geometry = TransformBox::new([10., 20., 90., 60.], [[0., -1., 100.], [1., 0., 50.]]);
        let controls = TransformControls::new(&geometry, TransformCapabilities::FULL, 1.).unwrap();
        assert_eq!(geometry.anchor([0, -1]), [50., 20.]);
        assert_eq!(geometry.anchor([-1, 1]), [10., 60.]);
        assert_eq!(
            controls.corner_marks().unwrap(),
            CORNERS.map(|edge| geometry.picture_point(geometry.anchor(edge)))
        );
    }

    #[test]
    fn move_only_accepts_its_body_without_knobs_or_virtual_perimeter() {
        let geometry = TransformBox::new([0., 0., 80., 60.], IDENTITY);
        let capabilities = TransformCapabilities {
            translate: true,
            ..TransformCapabilities::NONE
        };
        let controls = TransformControls::new(&geometry, capabilities, 1.).unwrap();
        assert_eq!(hit(&controls, [0., 0.]), Some((ControlKind::Move, [0, 0])));
        assert_eq!(hit(&controls, [-1., -1.]), None);
        assert_eq!(hit(&controls, [-9., -9.]), None);
        assert_eq!(controls.corner_marks(), None);
    }

    #[test]
    fn one_axis_resize_keeps_its_whole_edge_without_corner_knobs() {
        let geometry = TransformBox::new([0., 0., 80., 60.], IDENTITY);
        let capabilities = TransformCapabilities {
            resize: [true, false],
            rotate: true,
            ..TransformCapabilities::NONE
        };
        let controls = TransformControls::new(&geometry, capabilities, 1.).unwrap();
        assert_eq!(
            hit(&controls, [1., 4.]),
            Some((ControlKind::Scale, [-1, 0]))
        );
        assert_eq!(hit(&controls, [20., 0.]), None);
        assert_eq!(hit(&controls, [40., 30.]), None);
        assert_eq!(
            hit(&controls, [-9., -9.]),
            Some((ControlKind::Rotate, [-1, -1]))
        );
        assert_eq!(controls.corner_marks(), None);
    }
}
