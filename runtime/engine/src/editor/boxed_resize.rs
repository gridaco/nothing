//! Contour sizing changes local dimensions and compensates the drawable's position.
use super::{
    EditorError, EditorSession, Handle, HandleKind, LayerRef, Target, TransformPropertyValues,
    geometry,
    ncf::{boxed_dimensions, geometry_of, top_drawable_index},
    transform::Values,
};
use crate::render::ncf::{ArtworkPatch, EditorBoxedGeometry};
use nothing_editor_hud::{TransformBox, TransformCapabilities, TransformControls};
use nothing_format::ncf::{ExactTime, node_at};
use serde::{Deserialize, Serialize};
use skia_safe::Matrix;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum ResizeMode {
    #[default]
    Scale,
    GeometryAtPlayhead,
    GeometryWholeShot,
}

const CORNERS: [[i8; 2]; 4] = [[-1, -1], [1, -1], [1, 1], [-1, 1]];

pub(super) struct BoxedResize {
    pub layer: LayerRef,
    file: PathBuf,
    owner_byte: usize,
    geometry_byte: usize,
    top_drawable: usize,
    dimensions: [Option<&'static str>; 2],
    axes: [bool; 2],
    boxed: EditorBoxedGeometry,
    world: Matrix,
    pub values: Values,
    pub time: Option<ExactTime>,
    pub affected_frames: [u32; 2],
}

fn invalid() -> EditorError {
    EditorError::new(
        "invalidTransform",
        "the geometry resize needs a stable projected axis",
    )
}

fn fraction(edge: [i8; 2]) -> [f64; 2] {
    edge.map(|axis| (f64::from(axis) + 1.) / 2.)
}

fn difference(a: [f64; 2], b: [f64; 2]) -> [f64; 2] {
    std::array::from_fn(|i| a[i] - b[i])
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub(super) fn project(matrix: &Matrix, [x, y]: [f64; 2]) -> Option<[f64; 2]> {
    let mut rows = [0.; 9];
    matrix.get_9(&mut rows);
    let [a, c, e, b, d, f, g, h, i] = rows.map(f64::from);
    let w = g * x + h * y + i;
    let point = [(a * x + c * y + e) / w, (b * x + d * y + f) / w];
    (point.into_iter().all(f64::is_finite) && w.abs() > 1e-9).then_some(point)
}

fn depth(matrix: &Matrix, [x, y]: [f64; 2]) -> f64 {
    let mut rows = [0.; 9];
    matrix.get_9(&mut rows);
    let [g, h, i] = [rows[6], rows[7], rows[8]].map(f64::from);
    g * x + h * y + i
}

impl BoxedResize {
    fn local(&self, at: [f64; 2], size: [f64; 2]) -> [f64; 2] {
        std::array::from_fn(|i| self.boxed.offset[i] + (at[i] - self.boxed.anchor[i]) * size[i])
    }

    pub fn is_projected(&self) -> bool {
        self.world.has_perspective()
    }

    pub fn bounds(&self) -> TransformBox {
        let r = self.boxed.bounds;
        TransformBox::new(
            [r.left, r.top, r.right, r.bottom].map(f64::from),
            geometry::affine(&self.world).rows(),
        )
    }

    pub fn position(&self, edge: [i8; 2]) -> Option<[f64; 2]> {
        project(&self.world, self.local(fraction(edge), self.boxed.size))
    }

    pub fn corners(&self, pixel: f64) -> Option<[[f64; 2]; 4]> {
        if self.axes != [true; 2] {
            return None;
        }
        if !self.world.has_perspective() {
            return self.affine_controls(pixel)?.corner_marks();
        }
        let quad = self.quad()?;
        (self.world.invert().is_some() && self.perimeter(quad, pixel)).then_some(quad)
    }

    fn affine_controls(&self, pixel: f64) -> Option<TransformControls> {
        TransformControls::new(
            &self.bounds(),
            TransformCapabilities {
                translate: false,
                resize: self.axes,
                rotate: false,
            },
            pixel,
        )
    }

    pub fn quad(&self) -> Option<[[f64; 2]; 4]> {
        Some([
            self.position(CORNERS[0])?,
            self.position(CORNERS[1])?,
            self.position(CORNERS[2])?,
            self.position(CORNERS[3])?,
        ])
    }

    fn perimeter(&self, quad: [[f64; 2]; 4], pixel: f64) -> bool {
        let edges: [[f64; 2]; 4] = std::array::from_fn(|i| difference(quad[(i + 1) % 4], quad[i]));
        let lengths = edges.map(|edge| dot(edge, edge).sqrt());
        (0..4).all(|i| {
            let [x, y] = edges[i];
            let next = (i + 1) % 4;
            let [u, v] = edges[next];
            lengths[i] >= 12. * pixel && (x * v - y * u).abs() > 1e-4 * lengths[i] * lengths[next]
        })
    }

    pub fn handle(&self, point: [f64; 2], pixel: f64) -> Option<Handle> {
        if !self.world.has_perspective()
            && let Some(controls) = self.affine_controls(pixel)
        {
            if let Some(control) = controls.hit(point) {
                return Some(Handle {
                    kind: HandleKind::ResizeGeometry,
                    edge: control.edge,
                    angle: control.angle,
                });
            }
            if self.boxed.size.into_iter().all(|side| side > 0.) {
                return None;
            }
        }

        let quad = self.quad()?;
        if self.axes == [true; 2] && self.perimeter(quad, pixel) && self.world.invert().is_some() {
            let nearest = quad
                .into_iter()
                .zip(CORNERS)
                .filter_map(|(corner, edge)| {
                    let delta = difference(point, corner);
                    let d = dot(delta, delta);
                    (d <= (7. * pixel).powi(2)).then_some((d, edge))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, edge)) = nearest {
                return self.make_handle(edge);
            }
        }
        [[-1, 0], [1, 0], [0, -1], [0, 1]]
            .into_iter()
            .filter_map(|edge| {
                let axis = usize::from(edge[0] == 0);
                if !self.axes[axis] {
                    return None;
                }
                let mut first = edge;
                let mut last = edge;
                first[1 - axis] = -1;
                last[1 - axis] = 1;
                let start = self.position(first)?;
                let d = difference(self.position(last)?, start);
                let toward = difference(point, start);
                let length = dot(d, d);
                // A flattened edge can still present its own one-axis control.
                let t = (dot(toward, d) / length.max(1e-16)).clamp(0., 1.);
                let normal = std::array::from_fn(|i| toward[i] - t * d[i]);
                let distance = dot(normal, normal);
                let handle = self.make_handle(edge)?;
                (distance <= (4. * pixel).powi(2)).then_some((distance, handle))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|item| item.1)
    }

    fn make_handle(&self, edge: [i8; 2]) -> Option<Handle> {
        let d = difference(self.position(edge)?, self.position(edge.map(|axis| -axis))?);
        (dot(d, d) > 1e-8).then(|| Handle {
            kind: HandleKind::ResizeGeometry,
            edge,
            angle: d[1].atan2(d[0]).to_degrees(),
        })
    }

    fn along_projected_axis(
        &self,
        anchor: [f64; 2],
        held: [f64; 2],
        target: [f64; 2],
    ) -> Option<f64> {
        let start = project(&self.world, anchor)?;
        let end = project(&self.world, held)?;
        let span = difference(end, start);
        let length = dot(span, span);
        if length <= 1e-8 {
            return None;
        }
        let t = dot(difference(target, start), span) / length;
        let from = depth(&self.world, anchor);
        let to = depth(&self.world, held);
        let divisor = to - t * (to - from);
        (divisor.abs() > 1e-9 && divisor.signum() == to.signum()).then_some(t * from / divisor)
    }

    pub fn edit(
        &self,
        edge: [i8; 2],
        delta: [f64; 2],
        constrain: bool,
        centered: bool,
    ) -> Result<TransformPropertyValues, EditorError> {
        let mut edit = TransformPropertyValues {
            layer: self.layer.clone(),
            values: Default::default(),
        };
        if delta == [0.; 2] {
            return Ok(edit);
        }
        let opposite = if centered {
            [0; 2]
        } else {
            edge.map(|axis| -axis)
        };
        let fixed = fraction(opposite);
        let held = self.local(fraction(edge), self.boxed.size);
        let anchor = self.local(fixed, self.boxed.size);
        let screen = project(&self.world, held).ok_or_else(invalid)?;
        let target = std::array::from_fn(|i| screen[i] + delta[i]);

        let circle = self.dimensions[1].is_none();
        let uniform = circle || (constrain && self.axes == [true; 2]);
        let size = if uniform || edge.contains(&0) {
            let factor = self
                .along_projected_axis(anchor, held, target)
                .ok_or_else(invalid)?;
            std::array::from_fn(|i| {
                self.boxed.size[i]
                    * if uniform || edge[i] != 0 {
                        factor.max(0.)
                    } else {
                        1.
                    }
            })
        } else {
            let inverse = self.world.invert().ok_or_else(invalid)?;
            let local = project(&inverse, target).ok_or_else(invalid)?;
            if self.world.has_perspective()
                && depth(&self.world, local).signum() != depth(&self.world, anchor).signum()
            {
                return Err(invalid());
            }
            let reach = if centered { 2. } else { 1. };
            std::array::from_fn(|i| ((local[i] - anchor[i]) * f64::from(edge[i]) * reach).max(0.))
        };

        // The anchored local point moves when dimensions change. Compensate
        // through the drawable's local-to-parent linear map, before projection.
        let old = self.values.matrix();
        let new_anchor = self.local(fixed, size);
        let correction = difference(old.apply(anchor), old.apply(new_anchor));
        let old_depth = depth(&self.world, anchor);
        let valid = CORNERS.into_iter().all(|corner| {
            let p = self.local(fraction(corner), size);
            if p.into_iter()
                .any(|coordinate| !(coordinate as f32).is_finite())
            {
                return false;
            }
            let mapped = std::array::from_fn(|i| p[i] + anchor[i] - new_anchor[i]);
            let w = depth(&self.world, mapped);
            w.is_finite() && w.abs() > 1e-9 && w.signum() == old_depth.signum()
        });
        if !valid {
            return Err(invalid());
        }
        let to = self.values.position;
        let divisor = if self.dimensions[0] == Some("width") {
            1.
        } else {
            2.
        };
        for (name, prior, next) in [
            (
                self.dimensions[0],
                self.boxed.size[0] / divisor,
                size[0] / divisor,
            ),
            (
                self.dimensions[1],
                self.boxed.size[1] / divisor,
                size[1] / divisor,
            ),
            (Some("translate-x"), to[0], to[0] + correction[0]),
            (Some("translate-y"), to[1], to[1] + correction[1]),
        ] {
            if let Some(name) = name {
                if !(next as f32).is_finite() {
                    return Err(invalid());
                }
                if (prior - next).abs() > 1e-9 * prior.abs().max(1.) {
                    edit.values.insert(name, next.into());
                }
            }
        }
        Ok(edit)
    }

    pub fn patch(&self, edit: &TransformPropertyValues) -> ArtworkPatch {
        let mut patch = ArtworkPatch::default();
        if !edit.values.is_empty() {
            let value = |name| edit.values.get(name).and_then(serde_json::Value::as_f64);
            patch.add(
                &self.file,
                self.owner_byte,
                self.top_drawable,
                [
                    value("translate-x"),
                    value("translate-y"),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                ],
            );
            patch.add_boxed_geometry(
                &self.file,
                self.geometry_byte,
                self.top_drawable,
                self.dimensions.map(|name| name.and_then(value)),
            );
            if let Some(time) = &self.time {
                patch.scope_to_time(&self.file, time.clone());
            }
        }
        patch
    }
}

impl EditorSession {
    pub(super) fn boxed_resize(
        &self,
        frame: u32,
        patch: Option<&ArtworkPatch>,
    ) -> Option<BoxedResize> {
        let mode = self.resize_mode;
        if mode == ResizeMode::Scale {
            return None;
        }
        let [Target::Layer { layer }] = self.selections.as_slice() else {
            return None;
        };
        let document = self.ncf_document(&layer.occurrence)?;
        let xml = document.xml();
        let owner = node_at(&xml, &layer.layers).ok()?;
        let geometry = geometry_of(owner)?;
        let dimensions = boxed_dimensions(geometry)?;
        let placement = self.inspection().placement(&layer.occurrence)?;
        if !self.is_single_artwork_occurrence(layer, document.path()) {
            return None;
        }
        let time = match mode {
            ResizeMode::Scale => return None,
            ResizeMode::GeometryAtPlayhead => Some(self.transform_edit_time(layer, frame).ok()?),
            ResizeMode::GeometryWholeShot => None,
        };
        let can_write =
            |target, name| self.transform_field_editable(layer, owner, target, name, time.as_ref());
        if !can_write(owner, "translate-x") || !can_write(owner, "translate-y") {
            return None;
        }
        let axes = [
            can_write(geometry, dimensions[0]?),
            dimensions[1].map_or_else(
                || can_write(geometry, dimensions[0].unwrap()),
                |name| can_write(geometry, name),
            ),
        ];
        if axes == [false; 2] {
            return None;
        }
        let pose =
            geometry::ncf_pose(self.project(), self.inspection(), frame, layer, patch).ok()??;
        let [tx, ty, px, py, rotation, skew, sx, sy] = pose.values;
        let affected_frames = if time.is_some() {
            self.boxed_affected_frames(
                layer,
                owner,
                geometry,
                dimensions
                    .into_iter()
                    .zip(axes)
                    .filter_map(|(name, enabled)| enabled.then_some(name).flatten()),
                frame,
            )
            .ok()?
        } else {
            placement.project
        };
        Some(BoxedResize {
            layer: layer.clone(),
            file: document.path().to_owned(),
            owner_byte: owner.range().start,
            geometry_byte: geometry.range().start,
            top_drawable: top_drawable_index(xml.root_element(), layer.layers[0]),
            dimensions,
            axes,
            boxed: pose.boxed?,
            world: pose.matrix,
            values: Values {
                position: [tx, ty],
                pivot: [px, py],
                rotation,
                skew,
                scale: [sx, sy],
            },
            time,
            affected_frames,
        })
    }
}
