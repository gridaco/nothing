//! Resolve NCF editing points and apply picture-preserving source edits.
use crate::editor::{
    EditResult, EditorError, EditorSession, LayerRef, PointControl, PointControls, Target,
    TransformPropertyValues,
    boxed_resize::project,
    geometry,
    ncf::{PoseWrite, boxed_dimensions, geometry_of, top_drawable_index},
    transform::{Affine, Values},
};
use crate::render::ncf::{ArtworkPatch, EditorPose, POSE_ATTRIBUTES};
use nothing_editor_hud::TransformBox;
use nothing_format::ncf::{ExactTime, UnqualifiedAttributes, node_at};
use roxmltree::Node;
use skia_safe::Matrix;
use std::path::PathBuf;

const PIVOT: [&str; 4] = ["translate-x", "translate-y", "pivot-x", "pivot-y"];
const ANCHOR: [&str; 4] = ["anchor-u", "anchor-v", "offset-x", "offset-y"];

pub(in crate::editor) struct PivotEdit {
    pub layer: LayerRef,
    pub values: Values,
    pub center: [f64; 2],
    pub world: Matrix,
    pub bounds: TransformBox,
    pub time: Option<ExactTime>,
    local_to_picture: Option<Affine>,
    file: PathBuf,
    byte: usize,
    top_drawable: usize,
}

fn values(pose: &EditorPose) -> Values {
    let [tx, ty, px, py, rotation, skew, sx, sy] = pose.values;
    Values {
        position: [tx, ty],
        pivot: [px, py],
        rotation,
        skew,
        scale: [sx, sy],
    }
}

fn invalid_point() -> EditorError {
    EditorError::new(
        "invalidPoint",
        "the point must resolve to finite local coordinates",
    )
}

fn unavailable(reason: &str) -> EditorError {
    EditorError::new("pointEditUnavailable", reason)
}

impl PivotEdit {
    pub fn drag(&self, delta: [f64; 2]) -> Result<TransformPropertyValues, EditorError> {
        let pivot = if delta == [0.; 2] {
            self.values.pivot
        } else if let Some(matrix) = self.local_to_picture {
            // Use the same sampled pose in double precision so an axis-aligned
            // drag on a quarter turn does not insert a second key for roundoff.
            let linear = Affine {
                e: 0.,
                f: 0.,
                ..matrix
            };
            let local = linear.inverse().ok_or_else(invalid_point)?.apply(delta);
            std::array::from_fn(|i| self.values.pivot[i] + local[i])
        } else {
            let at = std::array::from_fn(|i| self.center[i] + delta[i]);
            let inverse = self.world.invert().ok_or_else(invalid_point)?;
            let from = project(&inverse, self.center).ok_or_else(invalid_point)?;
            let to = project(&inverse, at).ok_or_else(invalid_point)?;
            std::array::from_fn(|i| self.values.pivot[i] + (to[i] - from[i]))
        };
        self.edit(pivot)
    }

    fn edit(&self, pivot: [f64; 2]) -> Result<TransformPropertyValues, EditorError> {
        let before = self.values;
        let held = before.matrix();
        let mut after = Values { pivot, ..before };
        let moved = after.matrix();
        after.position[0] += held.e - moved.e;
        after.position[1] += held.f - moved.f;
        point_values(
            &self.layer,
            PIVOT,
            [before.position, before.pivot],
            [after.position, after.pivot],
        )
    }

    pub fn patch(&self, edit: &TransformPropertyValues) -> ArtworkPatch {
        let mut patch = ArtworkPatch::default();
        if !edit.values.is_empty() {
            patch.add(
                &self.file,
                self.byte,
                self.top_drawable,
                POSE_ATTRIBUTES.map(|(name, _)| edit.values.get(name).and_then(|v| v.as_f64())),
            );
            if let Some(time) = &self.time {
                patch.scope_to_time(&self.file, time.clone());
            }
        }
        patch
    }
}

fn point_values(
    layer: &LayerRef,
    names: [&'static str; 4],
    before: [[f64; 2]; 2],
    after: [[f64; 2]; 2],
) -> Result<TransformPropertyValues, EditorError> {
    let mut edit = TransformPropertyValues {
        layer: layer.clone(),
        values: Default::default(),
    };
    for ((name, prior), value) in names
        .into_iter()
        .zip(before.into_iter().flatten())
        .zip(after.into_iter().flatten())
    {
        if !(value as f32).is_finite() {
            return Err(invalid_point());
        }
        if (value - prior).abs() > 1e-9 * prior.abs().max(1.) {
            edit.values.insert(name, value.into());
        }
    }
    Ok(edit)
}

impl EditorSession {
    fn point_edit_scope(
        &self,
        frame: u32,
        layer: &LayerRef,
        owner: Node<'_, '_>,
        target: Node<'_, '_>,
        fields: [&'static str; 4],
        depends_on: impl Iterator<Item = &'static str>,
    ) -> Result<Option<ExactTime>, &'static str> {
        let file = self
            .ncf_document(&layer.occurrence)
            .ok_or("Select editable artwork")?;
        if !self.is_single_artwork_occurrence(layer, file.path()) {
            return Err("This artwork is shared by multiple occurrences");
        }
        let animated = fields.into_iter().chain(depends_on).any(|name| {
            target.children().any(|child| {
                child.has_tag_name("animate")
                    && child.unqualified_attribute("attributeName") == Some(name)
            })
        });
        let time = if animated {
            Some(
                self.transform_edit_time(layer, frame)
                    .map_err(|_| "The playhead has no editable source time")?,
            )
        } else {
            None
        };
        if fields
            .into_iter()
            .any(|name| !self.transform_field_editable(layer, owner, target, name, time.as_ref()))
        {
            return Err("The current property tracks have no unambiguous edit at the playhead");
        }
        Ok(time)
    }

    pub(in crate::editor) fn point_controls(&self, frame: u32) -> Option<PointControls> {
        let [Target::Layer { layer }] = self.selections.as_slice() else {
            let point = self.shared_rotation_center(frame)?;
            return Some(PointControls {
                pivot: Some(PointControl::new(
                    point,
                    Some("The selection center is shared"),
                )),
                geometry_anchor: None,
            });
        };
        let patch = self.transform.as_ref().and_then(|held| held.pose(frame));
        let pose =
            geometry::ncf_pose(self.project(), self.inspection(), frame, layer, patch).ok()??;
        let document = self.ncf_document(&layer.occurrence)?;
        let xml = document.xml();
        let owner = node_at(&xml, &layer.layers).ok()?;
        let pivot = project(&pose.matrix, values(&pose).pivot).map(|point| {
            let reason = if pose.matrix.invert().is_none() {
                Some("The drawable does not have an invertible projection")
            } else {
                self.point_edit_scope(
                    frame,
                    layer,
                    owner,
                    owner,
                    PIVOT,
                    POSE_ATTRIBUTES[4..].iter().map(|(name, _)| *name),
                )
                .err()
            };
            PointControl::new(point, reason)
        });
        let geometry_anchor = pose.boxed.and_then(|boxed| {
            let target = geometry_of(owner)?;
            let point = project(&pose.matrix, boxed.offset)?;
            let reason = self
                .point_edit_scope(
                    frame,
                    layer,
                    owner,
                    target,
                    ANCHOR,
                    boxed_dimensions(target)?.into_iter().flatten(),
                )
                .err();
            Some(PointControl {
                anchor: Some(boxed.anchor),
                ..PointControl::new(point, reason)
            })
        });
        (pivot.is_some() || geometry_anchor.is_some()).then_some(PointControls {
            pivot,
            geometry_anchor,
        })
    }

    pub(in crate::editor) fn pivot_edit(&self, frame: u32) -> Result<PivotEdit, EditorError> {
        let missing = || unavailable("Select one editable drawable");
        let [Target::Layer { layer }] = self.selections.as_slice() else {
            return Err(missing());
        };
        let document = self.ncf_document(&layer.occurrence).ok_or_else(missing)?;
        let xml = document.xml();
        let owner = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
        let pose = geometry::ncf_pose(self.project(), self.inspection(), frame, layer, None)
            .map_err(EditorError::operation)?
            .ok_or_else(missing)?;
        let values = values(&pose);
        let world = pose.matrix;
        let local_to_picture = (!world.has_perspective())
            .then(|| geometry::affine(&pose.parent).after(values.matrix()));
        let center = project(&world, values.pivot)
            .filter(|_| world.invert().is_some())
            .ok_or_else(|| unavailable("The drawable does not have an invertible projection"))?;
        let time = self
            .point_edit_scope(
                frame,
                layer,
                owner,
                owner,
                PIVOT,
                POSE_ATTRIBUTES[4..].iter().map(|(name, _)| *name),
            )
            .map_err(unavailable)?;
        let r = pose.bounds;
        Ok(PivotEdit {
            layer: layer.clone(),
            values,
            center,
            world,
            local_to_picture,
            time,
            file: document.path().to_owned(),
            bounds: TransformBox::new(
                [r.left, r.top, r.right, r.bottom].map(f64::from),
                geometry::affine(&world).rows(),
            ),
            byte: owner.range().start,
            top_drawable: top_drawable_index(xml.root_element(), layer.layers[0]),
        })
    }

    pub(in crate::editor) fn center_pivot(&mut self) -> Result<EditResult, EditorError> {
        self.reset_viewport_input();
        let target = self.pivot_edit(self.frame)?;
        let edit = target.edit(target.bounds.anchor([0; 2]))?;
        self.commit_point_edit(edit, target.time.is_some())
    }

    pub(in crate::editor) fn set_geometry_anchor(
        &mut self,
        anchor: [f64; 2],
    ) -> Result<EditResult, EditorError> {
        self.reset_viewport_input();
        let missing = || unavailable("Select one rectangle, circle or ellipse");
        let [Target::Layer { layer }] = self.selections.as_slice() else {
            return Err(missing());
        };
        let document = self.ncf_document(&layer.occurrence).ok_or_else(missing)?;
        let xml = document.xml();
        let owner = node_at(&xml, &layer.layers).map_err(EditorError::operation)?;
        let target = geometry_of(owner).ok_or_else(missing)?;
        let dimensions = boxed_dimensions(target).ok_or_else(missing)?;
        let pose = geometry::ncf_pose(self.project(), self.inspection(), self.frame, layer, None)
            .map_err(EditorError::operation)?
            .and_then(|pose| pose.boxed)
            .ok_or_else(missing)?;
        let timed = self
            .point_edit_scope(
                self.frame,
                layer,
                owner,
                target,
                ANCHOR,
                dimensions.into_iter().flatten(),
            )
            .map_err(unavailable)?
            .is_some();
        let offset =
            std::array::from_fn(|i| pose.offset[i] + (anchor[i] - pose.anchor[i]) * pose.size[i]);
        let edit = point_values(layer, ANCHOR, [pose.anchor, pose.offset], [anchor, offset])?;
        self.commit_point_edit(edit, timed)
    }

    fn commit_point_edit(
        &mut self,
        edit: TransformPropertyValues,
        timed: bool,
    ) -> Result<EditResult, EditorError> {
        let (_, selection) = self.edit_baseline();
        let mode = if timed {
            PoseWrite::GuardedAtPlayhead
        } else {
            PoseWrite::Base
        };
        let draft = self.scoped_transform_draft(&edit, self.frame, mode)?;
        let mut result = self.commit_ncf_documents(&draft, selection)?;
        if !edit.values.is_empty() {
            result.transform_values = vec![edit];
        }
        Ok(result)
    }
}
