//! What the editor asks about a scene.
use super::{
    EditorBoxedGeometry, Element, NcfEditLayout, Scene, attach,
    bounds::drawable_bounds,
    elements,
    file::picture_tokens,
    geometry, is_drawable,
    moment::{DrawableScope, LayerState, Moment},
    patch::ArtworkPatch,
    place::{output_scale, pose_values, transform},
    space_pick, text, view_rect,
};
use anyhow::Result;
use nothing_format::ncf::{self, ExactTime, Sample};
use skia_safe::{Matrix, Rect};
use std::{collections::BTreeSet, path::Path, rc::Rc};

pub(crate) struct EditorPose {
    pub bounds: Rect,
    pub boxed: Option<EditorBoxedGeometry>,
    /// The sampled map from the layer's local coordinates to the picture.
    pub matrix: Matrix,
    /// The ordinary transform's parent, including the attachment and camera.
    pub parent: Matrix,
    pub values: [f64; 8],
}

pub(crate) struct EditorText {
    pub text: String,
    pub matrix: Matrix,
    pub layout: NcfEditLayout,
}

impl Scene {
    pub(crate) fn references_artwork(&self, path: &Path) -> bool {
        let mut pending: Vec<_> = self.file.references.values().map(AsRef::as_ref).collect();
        let mut visited = BTreeSet::new();
        while let Some(file) = pending.pop() {
            let authored = file.doc.path();
            if authored == path {
                return true;
            }
            if visited.insert(authored) {
                pending.extend(file.references.values().map(AsRef::as_ref));
            }
        }
        false
    }

    pub(crate) fn retains_layer(&self, next: &Self, path: &[usize]) -> bool {
        let selectable =
            |n: Element| is_drawable(n) || n.has_tag_name("plane") || n.has_tag_name("camera");
        let before = self.document();
        let after = next.document();
        if before.path() != after.path() || path.is_empty() {
            return false;
        }
        let before_xml = before.xml();
        if before.source() == after.source() {
            return ncf::node_at(&before_xml, path).is_ok_and(selectable);
        }
        let after_xml = after.xml();
        let (mut before, mut after) = (before_xml.root_element(), after_xml.root_element());
        for &index in path {
            let (Some(old), Some(new)) = (
                elements(before).nth(index).filter(|&node| selectable(node)),
                elements(after).nth(index).filter(|&node| selectable(node)),
            ) else {
                return false;
            };
            let rig = self.file.rig.is_some() || next.file.rig.is_some();
            let authored = picture_tokens(old, rig);
            let unique = |parent| {
                elements(parent)
                    .filter(|&node| selectable(node) && picture_tokens(node, rig) == authored)
                    .take(2)
                    .count()
                    == 1
            };
            if picture_tokens(new, rig) != authored || !unique(before) || !unique(after) {
                return false;
            }
            (before, after) = (old, new);
        }
        true
    }

    pub(crate) fn editor_pose(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        elements: &[usize],
        standalone: bool,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Option<EditorPose>> {
        self.editor_scene(viewport, time, standalone, pose, |ctx, root, view| {
            let spatial = if self.file.spatial {
                let Some((&index, path)) = elements.split_first() else {
                    return Ok(None);
                };
                let Some(plane) = self::elements(root)
                    .nth(index)
                    .filter(|node| node.has_tag_name("plane"))
                else {
                    return Ok(None);
                };
                let Some(camera) = ctx.sample.perspective_camera(root, ctx.viewport)? else {
                    return Ok(None);
                };
                let Some(projection) = space_pick::Projection::new(
                    &camera,
                    ctx.viewport,
                    ctx.sample.plane_pose(plane)?,
                ) else {
                    return Ok(None);
                };
                Some((
                    plane,
                    path,
                    Matrix::concat(view, &projection.forward),
                    camera.clip_near..=camera.clip_far,
                ))
            } else {
                None
            };
            let host = attach::Host::plane();
            let plane_ctx = ctx.with_host(&host);
            let (ctx, root, elements, view) = spatial
                .as_ref()
                .map_or((ctx, root, elements, view), |(plane, path, matrix, _)| {
                    (&plane_ctx, *plane, *path, matrix)
                });
            selected(
                ctx,
                root,
                elements,
                view,
                |ctx, owner, world, matrix, source| {
                    let mapped = source.map(|time| ctx.mapped(time));
                    let inner = mapped.as_ref().unwrap_or(ctx);
                    let boxed = owner
                        .has_tag_name("shape")
                        .then(|| geometry::element(owner))
                        .transpose()?
                        .filter(|node| {
                            matches!(node.tag_name().name(), "rect" | "circle" | "ellipse")
                        })
                        .map(|node| geometry::boxed_geometry(inner, node))
                        .transpose()?;
                    if let Some((_, _, _, clip)) = spatial.as_ref() {
                        let Some(boxed) = boxed.as_ref() else {
                            return Ok(None);
                        };
                        let mut entries = [0.; 9];
                        matrix.get_9(&mut entries);
                        let [dx, dy, depth] = [entries[6], entries[7], entries[8]].map(f64::from);
                        if ![boxed.bounds.left, boxed.bounds.right]
                            .into_iter()
                            .all(|x| {
                                [boxed.bounds.top, boxed.bounds.bottom]
                                    .into_iter()
                                    .all(|y| {
                                        clip.contains(
                                            &(dx * f64::from(x) + dy * f64::from(y) + depth),
                                        )
                                    })
                            })
                        {
                            return Ok(None);
                        }
                    }
                    let Some(bounds) =
                        drawable_bounds(inner, owner)?.or_else(|| boxed.as_ref().map(|b| b.bounds))
                    else {
                        return Ok(None);
                    };
                    let attachment = attach::transform(ctx, owner, Matrix::new_identity())?;
                    Ok(Some(EditorPose {
                        bounds,
                        boxed,
                        matrix,
                        parent: Matrix::concat(world, &attachment),
                        values: pose_values(ctx, owner)?,
                    }))
                },
            )
        })
    }

    pub(crate) fn editor_text(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        elements: &[usize],
        standalone: bool,
        replacement: Option<&str>,
    ) -> Result<Option<EditorText>> {
        if self.file.spatial {
            return Ok(None);
        }
        self.editor_scene(viewport, time, standalone, None, |ctx, root, view| {
            selected(ctx, root, elements, view, |ctx, owner, _, matrix, _| {
                if !owner.has_tag_name("shape") {
                    return Ok(None);
                }
                let geometry = geometry::element(owner)?;
                if !geometry.has_tag_name("text") {
                    return Ok(None);
                }
                Ok(
                    text::editor_layout(ctx, geometry, replacement)?.map(|(text, layout)| {
                        EditorText {
                            text,
                            matrix,
                            layout,
                        }
                    }),
                )
            })
        })
    }

    fn editor_scene<T>(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        standalone: bool,
        patch: Option<&ArtworkPatch>,
        visit: impl FnOnce(&Moment<'_>, Element<'_, '_>, &Matrix) -> Result<T>,
    ) -> Result<T> {
        let xml = self.file.xml();
        let root = xml.root_element();
        let output = viewport;
        let viewport = self
            .file
            .viewport
            .unwrap_or_else(|| viewport.map(f64::from));
        let host = attach::Host::scene(view_rect(viewport)?);
        let ctx = Moment {
            skia: &crate::render::skia::Kept::default(),
            to_pixels: &skia_safe::M44::new_identity(),
            brushes: None,
            layers: LayerState::default(),
            file: &self.file,
            fonts: &self.fonts,
            sample: Sample {
                time: Some(time),
                rate: self.file.rate.as_ref(),
            },
            viewport,
            host: &host,
            reader: None,
            rig: None,
            inputs: &[],
            pose: patch,
        };
        let view = Matrix::concat(
            &output_scale(output, viewport, standalone)?,
            &ctx.camera_view(root)?,
        );
        visit(&ctx, root, &view)
    }
}

pub(super) fn selected<'a, 'input, T>(
    ctx: &Moment<'_>,
    parent: Element<'a, 'input>,
    path: &[usize],
    world: &Matrix,
    visit: impl FnOnce(
        &Moment<'_>,
        Element<'_, '_>,
        &Matrix,
        Matrix,
        Option<&ExactTime>,
    ) -> Result<Option<T>>,
) -> Result<Option<T>> {
    let mut parent = parent;
    let mut world = *world;
    let mut scope = DrawableScope::default();
    for (depth, &index) in path.iter().enumerate() {
        let ctx = &scope.context(ctx);
        let Some(node) = elements(parent).nth(index).filter(|&n| is_drawable(n)) else {
            return Ok(None);
        };
        let source = if node.has_tag_name("sequence") {
            let Some(source) = ctx.placement_time(node)? else {
                return Ok(None);
            };
            Some(source)
        } else {
            None
        };
        let Some(local) = transform(ctx, node)? else {
            return Ok(None);
        };
        if ctx.scalar(node, "opacity", 1.)? == 0. {
            return Ok(None);
        }
        let matrix = Matrix::concat(&world, &local);
        if depth + 1 == path.len() {
            return visit(ctx, node, &world, matrix, source.as_ref());
        }
        if node.has_tag_name("shape") {
            let geometry = geometry::resolve(ctx, geometry::element(node)?, false)?;
            scope.host = Some(Rc::new(attach::Host::shape(&geometry)));
        } else if let Some(source) = source {
            scope.time = Some(Rc::new(source));
        }
        parent = node;
        world = matrix;
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::graphics::SampleTime;
    use crate::project::FrameRate;
    use crate::render::ncf::{POSE_ATTRIBUTES, PickArea, TextAffinity, TextPosition};
    use anyhow::Context;
    use nothing_format::fonts::FontBindings;
    use nothing_format::ncf::NcfDocument;
    use skia_safe::Point;
    use std::cell::RefCell;
    use std::sync::Arc;

    #[test]
    fn boxed_spatial_editor_pose_matches_pick_and_scopes_patches_to_sample_time() -> Result<()> {
        let xml = r##"<scene width="100" height="100" camera="shot" frame-rate="24">
          <camera id="shot" projection="perspective" clip-near="10"/>
          <plane translate-z="-100" rotate-y="30">
            <shape translate-x="4">
              <rect width="16" height="12" anchor-u="0.5" anchor-v="0.5"/>
              <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
            </shape>
          </plane>
        </scene>"##;
        let scene = source(xml)?;
        let first = ncf::frame_time(0, 24, 1);
        let next = ncf::frame_time(1, 24, 1);
        let mut patch = ArtworkPatch::default();
        let path = scene.file.doc.path();
        let shape_byte = xml.find("<shape").unwrap();
        let rect_byte = xml.find("<rect").unwrap();
        let mut pose = [None; POSE_ATTRIBUTES.len()];
        pose[0] = Some(10.);
        patch.add(path, shape_byte, 1, pose);
        patch.add_boxed_geometry(path, rect_byte, 1, [Some(20.), None]);
        patch.scope_to_time(path, first.clone());
        let at = |time| -> Result<EditorPose> {
            scene
                .editor_pose([100, 100], time, &[1, 0], true, Some(&patch))?
                .context("missing projected pose")
        };
        let patched = at(&first)?;
        let boxed = patched.boxed.context("missing boxed geometry")?;
        assert_eq!(boxed.size, [20., 12.]);
        assert_eq!(boxed.anchor, [0.5; 2]);
        assert_eq!(boxed.offset, [0.; 2]);
        assert_eq!(patched.values[0], 10.);
        assert!(patched.matrix.has_perspective());
        let ordinary = at(&next)?;
        assert_eq!(
            ordinary.boxed.context("missing boxed geometry")?.size,
            [16., 12.]
        );
        assert_eq!(ordinary.values[0], 4.);
        let center = ordinary.matrix.map_point(Point::new(0., 0.));
        assert_eq!(
            scene.pick([100, 100], &next, true, PickArea::Point(center), false)?,
            vec![vec![1, 0]]
        );
        Ok(())
    }

    #[test]
    fn plain_edit_uses_painted_wraps_exact_timing_and_draft_glyphs() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let font = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf");
        std::fs::copy(font, folder.path().join("bound.ttf"))?;
        std::fs::write(
            folder.path().join("ncf-fonts.json"),
            r#"[{"family":"Bound","weight":400,"path":"bound.ttf"}]"#,
        )?;
        let fonts = Arc::new(FontBindings::load(folder.path(), &mut |_| {})?);
        let doc = Arc::new(NcfDocument::parse(
            folder.path().join("main.nothing"),
            r##"<scene width="160" height="150" frame-rate="24">
              <group translate-x="12" translate-y="6">
                <sequence begin="2f" dur="4f" source-start="0s" translate-x="4">
                  <shape>
                    <text x="70" y="42" font-family="Bound" font-size="22"
                      text-anchor="middle" inline-size="45" line-height="30">AB&#9;CD&#10;</text>
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                  </shape>
                </sequence>
              </group>
            </scene>"##
                .into(),
        )?);
        let prepare = |doc: Arc<NcfDocument>| {
            Scene::prepare(
                doc,
                Arc::clone(&fonts),
                &mut |_| unreachable!(),
                &mut |_| {},
            )
        };
        let scene = prepare(Arc::clone(&doc))?;
        let viewport = [160, 150];
        let layer = [0, 0, 0];
        let inactive = ncf::frame_time(1, 24, 1);
        assert!(
            scene
                .editor_text(viewport, &inactive, &layer, true, None)?
                .is_none()
        );
        let active = ncf::frame_time(2, 24, 1);
        let editor = scene
            .editor_text(viewport, &active, &layer, true, None)?
            .unwrap();
        assert_eq!(editor.text, "AB\tCD\n");
        assert_eq!(
            editor.matrix.map_point(Point::new(0., 0.)),
            Point::new(16., 6.)
        );
        assert_eq!(editor.layout.bounds()[0], 47.5);
        let first = editor.layout.caret(TextPosition::default());
        let second = editor.layout.caret(TextPosition {
            offset: 3,
            affinity: TextAffinity::Downstream,
        });
        let upstream = editor.layout.caret(TextPosition {
            offset: 3,
            affinity: TextAffinity::Upstream,
        });
        let blank = editor.layout.caret(TextPosition {
            offset: 6,
            affinity: TextAffinity::Downstream,
        });
        assert!((second[0][1] - first[0][1] - 30.).abs() < 0.01);
        assert_eq!(upstream[0][1], first[0][1]);
        assert!((blank[0][1] - second[0][1] - 30.).abs() < 0.01);
        assert_eq!(editor.layout.line_at(first[0]), 0..3);
        assert_eq!(editor.layout.line_at(second[0]), 3..6);
        let tab = editor.layout.selection(2..3);
        assert!(tab.len() == 1 && tab[0][0] < tab[0][2]);
        let replacement = "XY";
        let mut patch = ArtworkPatch::default();
        let text_path = [0, 0, 0, 0];
        let xml = doc.xml();
        let owner = ncf::node_at(&xml, &text_path)?;
        patch.add_copy(doc.path(), owner.range().start, 0, replacement.into());
        let render = |scene: &Scene, patch: Option<&ArtworkPatch>| {
            scene.paint_frame(
                viewport,
                SampleTime::at(2, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                patch,
            )
        };
        let accepted = render(&scene, None)?;
        let draft = render(&scene, Some(&patch))?;
        let committed = prepare(Arc::new(doc.edit_copy(&text_path, replacement)?))?;
        assert_ne!(accepted.rgba, draft.rgba);
        assert_eq!(draft.rgba, render(&committed, None)?.rgba);
        assert_eq!(accepted.rgba, render(&scene, None)?.rgba);
        assert!(
            scene
                .editor_text(viewport, &active, &layer, true, Some("界"))?
                .is_some()
        );
        Ok(())
    }
}
