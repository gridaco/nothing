//! What is under the pointer.
use super::{
    Element, Kept, Scene, attach, child, describe, elements,
    file::SceneFile,
    filter, fonts, geometry, is_drawable,
    moment::{DrawableScope, Moment, Present},
    pixel_grid::PixelGrid,
    place::output_scale,
    space_pick, stroke, view_rect,
};
use anyhow::{Context, Result};
use nothing_format::ncf::{ExactTime, UnqualifiedAttributes};
use nothing_picture::{Blend, Bounds, Color, Drawing, Fill, Ink, Outline, Picture, Shape, Shared};
use skia_safe::{Matrix, Path, PathOp, Point};
use std::rc::Rc;

impl Scene {
    pub(crate) fn pick(
        &self,
        viewport: [u32; 2],
        time: &ExactTime,
        standalone: bool,
        area: PickArea,
        front_only: bool,
    ) -> Result<Vec<Vec<usize>>> {
        let output = viewport;
        let viewport = self.file.viewport.unwrap_or_else(|| output.map(f64::from));
        let mut picker = Picker {
            hits: vec![],
            path: vec![],
            front_only,
        };
        let inverse = output_scale(output, viewport, standalone)?
            .invert()
            .context("NCF output scale cannot be inverted")?;
        let area = area.mapped(&inverse)?;
        picker.scene(&self.file, &self.fonts, time, viewport, area)?;
        Ok(picker.hits)
    }
}

#[derive(Clone)]
pub(crate) enum PickArea {
    Point(Point),
    Region(Path),
}

impl PickArea {
    pub(super) fn mapped(self, matrix: &Matrix) -> Result<Self> {
        Ok(match self {
            Self::Point(point) => Self::Point(matrix.map_point(point)),
            Self::Region(region) => Self::Region(
                region
                    .try_make_transform(matrix)
                    .context("pick region exceeds native coordinates")?,
            ),
        })
    }

    pub(super) fn clipped(&self, clip: &Path) -> Option<Self> {
        match self {
            Self::Point(point) => clip.contains(*point).then_some(Self::Point(*point)),
            Self::Region(region) => region
                .op(clip, PathOp::Intersect)
                .filter(|intersection| !intersection.is_empty())
                .map(Self::Region),
        }
    }
}

pub(super) struct Picker {
    hits: Vec<Vec<usize>>,
    pub(super) path: Vec<usize>,
    front_only: bool,
}

enum Pick<'a, 'input> {
    Owner(usize),
    Geometry(Element<'a, 'input>, geometry::Geometry<'a, 'input>),
    Backdrop(Element<'a, 'input>, Path),
}

struct PickStep<'a, 'input> {
    action: Pick<'a, 'input>,
    node: Element<'a, 'input>,
    depth: usize,
    area: PickArea,
    scope: DrawableScope,
}

impl Picker {
    pub(super) fn finished(&self) -> bool {
        self.front_only && !self.hits.is_empty()
    }

    /// Return whether the scene background covers the query, independently of
    /// its drawable hits. A referenced scene can be picked as one occurrence.
    pub(super) fn scene(
        &mut self,
        file: &SceneFile,
        fonts: &fonts::FontEnvironment,
        time: &ExactTime,
        viewport: [f64; 2],
        area: PickArea,
    ) -> Result<bool> {
        let bounds = view_rect(viewport)?;
        let Some(area) = area.clipped(&Path::rect(bounds, None)) else {
            return Ok(false);
        };
        let host = attach::Host::scene(bounds);
        let ctx = Moment::asked(file, fonts, Some(time), viewport, &host);
        let xml = file.xml();
        let root = xml.root_element();
        if file.spatial {
            space_pick::pick(self, &ctx, root, &area)?;
            return Ok(ctx.color(root, "background")?.alpha > 0.);
        }
        let inverse = ctx
            .camera_view(root)?
            .invert()
            .context("camera view cannot be inverted")?;
        self.children(&ctx, root, &area.mapped(&inverse)?, |_| true)?;
        Ok(ctx.color(root, "background")?.alpha > 0.)
    }

    pub(super) fn children(
        &mut self,
        ctx: &Moment<'_>,
        parent: Element<'_, '_>,
        area: &PickArea,
        include: impl Fn(Element<'_, '_>) -> bool,
    ) -> Result<()> {
        let start = self.path.len();
        let mut pending = elements(parent)
            .enumerate()
            .filter(|&(_, n)| is_drawable(n) && include(n))
            .map(|(index, node)| PickStep {
                action: Pick::Owner(index),
                node,
                depth: start,
                area: area.clone(),
                scope: DrawableScope::default(),
            })
            .collect::<Vec<_>>();
        while let Some(step) = pending.pop() {
            self.path.truncate(step.depth);
            self.visit(ctx, step, &mut pending)?;
            if self.finished() {
                break;
            }
        }
        self.path.truncate(start);
        Ok(())
    }

    fn visit<'a, 'input>(
        &mut self,
        root: &Moment<'_>,
        step: PickStep<'a, 'input>,
        pending: &mut Vec<PickStep<'a, 'input>>,
    ) -> Result<()> {
        let PickStep {
            action,
            node,
            area,
            mut scope,
            ..
        } = step;
        let ctx = &scope.context(root);
        match action {
            Pick::Owner(index) => self.path.push(index),
            Pick::Backdrop(adjustment, path) => {
                if filter::backdrop_sigma(ctx, adjustment)? > 0. && area.clipped(&path).is_some() {
                    self.hits.push(self.path.clone());
                }
                return Ok(());
            }
            Pick::Geometry(element, geometry) => {
                let mut covered = if element.has_tag_name("text") {
                    geometry
                        .fills
                        .iter()
                        .any(|(region, _)| area.clipped(&region.path).is_some())
                } else {
                    child(node, "fill").is_some() && area.clipped(&geometry.region.path).is_some()
                };
                for stroke in elements(node).filter(|n| n.has_tag_name("stroke")) {
                    if covered {
                        break;
                    }
                    covered = area
                        .clipped(&stroke::region(ctx, stroke, &geometry)?)
                        .is_some();
                }
                if covered {
                    self.hits.push(self.path.clone());
                } else if let Some(adjustment) = child(node, "backdrop-filter") {
                    // The backdrop lies behind even the attachments below the geometry.
                    pending.push(PickStep {
                        action: Pick::Backdrop(adjustment, geometry.region.path),
                        node,
                        depth: self.path.len(),
                        area: area.clone(),
                        scope: scope.clone(),
                    });
                }
                for (index, child) in elements(node)
                    .take_while(|&n| n != element)
                    .enumerate()
                    .filter(|&(_, n)| is_drawable(n))
                {
                    pending.push(PickStep {
                        action: Pick::Owner(index),
                        node: child,
                        depth: self.path.len(),
                        area: area.clone(),
                        scope: scope.clone(),
                    });
                }
                return Ok(());
            }
        }
        let Some(Present { matrix, source, .. }) = ctx.visible(node)? else {
            return Ok(());
        };
        let Some(inverse) = matrix.invert() else {
            return Ok(());
        };
        let mut area = area.mapped(&inverse)?;
        let shape = node
            .has_tag_name("shape")
            .then(|| {
                let element = geometry::element(node)?;
                Ok::<_, anyhow::Error>((element, geometry::resolve(ctx, element, true)?))
            })
            .transpose()?;
        if let Some((_, geometry)) = &shape {
            scope.host = Some(Rc::new(attach::Host::shape(geometry)));
        }
        let ctx = &scope.context(root);
        if let Some(mask) = child(node, "mask") {
            match &area {
                PickArea::Point(point) if !mask_covers(ctx, mask, *point)? => return Ok(()),
                PickArea::Point(_) => {}
                PickArea::Region(_) => {
                    if ctx.string(mask, "type", "")? != "geometry" {
                        return Ok(());
                    }
                    let source = child(mask, "shape").context("geometry mask needs a shape")?;
                    let Some(clipped) = area.clipped(&mask_path(ctx, source)?) else {
                        return Ok(());
                    };
                    area = clipped;
                }
            }
        }
        if let Some(source) = source {
            if let Some(href) = node.unqualified_attribute("href") {
                let covered = if let Some(file) = ctx.file.references.get(href) {
                    let mut referenced = Picker {
                        hits: vec![],
                        path: vec![],
                        front_only: true,
                    };
                    let viewport = file.viewport.unwrap_or(ctx.viewport);
                    let background = referenced.scene(file, ctx.fonts, &source, viewport, area)?;
                    background || !referenced.hits.is_empty()
                } else if let Some(index) =
                    ctx.file.media.get(href).and_then(|picture| picture.index())
                {
                    let bounds = view_rect(index.size().map(f64::from))?;
                    area.clipped(&Path::rect(bounds, None)).is_some()
                } else {
                    false
                };
                if covered {
                    self.hits.push(self.path.clone());
                }
                return Ok(());
            }
            scope.time = Some(Rc::new(source));
        }
        // The stack pops in reverse paint order. Child addresses count all
        // elements, including non-drawables such as masks and paints.
        let mut children = elements(node).enumerate();
        if let Some((element, geometry)) = shape {
            children.find(|&(_, n)| n == element);
            pending.push(PickStep {
                action: Pick::Geometry(element, geometry),
                node,
                depth: self.path.len(),
                area: area.clone(),
                scope: scope.clone(),
            });
        }
        for (index, child) in children.filter(|&(_, n)| is_drawable(n)) {
            pending.push(PickStep {
                action: Pick::Owner(index),
                node: child,
                depth: self.path.len(),
                area: area.clone(),
                scope: scope.clone(),
            });
        }
        Ok(())
    }
}

/// Where a geometry mask shows what it masks, in the units of that.
fn mask_path(ctx: &Moment<'_>, source: Element<'_, '_>) -> Result<Path> {
    let (place, region) = describe::mask_region(ctx, source)?;
    Ok(region.path.make_transform(&place))
}

fn mask_covers(ctx: &Moment<'_>, mask: Element<'_, '_>, point: Point) -> Result<bool> {
    if ctx.string(mask, "type", "")? == "geometry" {
        let source =
            child(mask, "shape").with_context(|| ctx.error(mask, "mask needs one shape"))?;
        return Ok(mask_path(ctx, source)?.contains(point));
    }
    // Something white behind the mask shows how much gets through.
    let place = Matrix::translate((0.5 - point.x, 0.5 - point.y));
    let ctx = &Moment {
        kept: Some(&Kept::default()),
        ..*ctx
    };
    let white = Drawing {
        shape: Shape::Outline(Shared::new(Outline::Box {
            bounds: Bounds {
                min: [point.x - 1., point.y - 1.].map(f64::from),
                max: [point.x + 1., point.y + 1.].map(f64::from),
            },
            radii: [[0.; 2]; 4],
        })),
        inks: vec![Ink {
            fill: Fill::Color(Color {
                red: 1.,
                green: 1.,
                blue: 1.,
                alpha: 1.,
            }),
            blend: Blend::Normal,
        }],
    };
    let pixels = PixelGrid::new([1; 2], [1.; 2]);
    let items = describe::masked(ctx, white, mask, &place, pixels)?;
    let [.., alpha] = Picture::of([1; 2], items).at([0.5; 2]);
    // Less than half a step of a byte can't be seen.
    Ok(alpha * 255. >= 0.5)
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use nothing_format::ncf::{self, NcfDocument};
    use skia_safe::Rect;
    use std::sync::Arc;

    #[test]
    fn perspective_picks_on_the_central_ray_in_depth_order() -> Result<()> {
        let scene = source(
            r##"<scene width="100" height="100" camera="shot">
            <camera id="shot" projection="perspective" position-x="0" position-y="0" position-z="0" clip-near="10"/>
            <plane translate-z="-100" rotate-y="30"><shape><rect width="16" height="16"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></plane>
            <plane translate-z="-200"><shape><rect width="40" height="40"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></plane>
            <plane translate-z="-5"><shape><rect width="16" height="16"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></plane>
        </scene>"##,
        )?;
        for query in [
            PickArea::Point(Point::new(50., 50.)),
            PickArea::Region(Path::rect(Rect::from_xywh(49., 49., 2., 2.), None)),
        ] {
            assert_eq!(
                scene.pick([100, 100], &ncf::frame_time(0, 24, 1), true, query, false)?,
                vec![vec![1, 0], vec![2, 0]]
            );
        }
        Ok(())
    }

    #[test]
    fn an_unpainted_backdrop_shape_is_pickable_when_its_blur_is_active() -> Result<()> {
        let scene = source(
            r##"<scene width="48" height="40" frame-rate="24">
          <shape><rect anchor-u="0" anchor-v="0" width="48" height="16"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
          <shape translate-x="5">
            <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="20" height="20"/>
            <backdrop-filter><blur>
              <animate attributeName="sigma" fill="freeze">
                <key frame="0" value="0" ease="hold"/><key frame="1" value="2"/>
              </animate>
            </blur></backdrop-filter>
            <mask type="geometry"><shape><rect anchor-u="0" anchor-v="0" offset-x="8" offset-y="8" width="8" height="8"/></shape></mask>
          </shape>
        </scene>"##,
        )?;
        let seek = |frame, area, front_only| {
            scene.pick(
                [48, 40],
                &ncf::frame_time(frame, 24, 1),
                true,
                area,
                front_only,
            )
        };
        let inside = PickArea::Point(Point::new(16., 15.));
        assert_eq!(seek(0, inside.clone(), true)?, vec![vec![0]]);
        assert_eq!(seek(1, inside, true)?, vec![vec![1]]);
        let outside_mask = PickArea::Point(Point::new(10., 15.));
        assert_eq!(seek(1, outside_mask, true)?, vec![vec![0]]);
        let region = Path::rect(Rect::new(15., 14., 17., 16.), None);
        assert_eq!(
            seek(1, PickArea::Region(region), false)?,
            [vec![1], vec![0]]
        );
        Ok(())
    }

    #[test]
    fn a_painted_mask_lets_through_what_it_shows() -> Result<()> {
        // A white disk around 40, 30 with a radius of 10, on a plate that fills
        // the scene, in front of a red plate.
        let front = |mask: &str| {
            let scene = source(&format!(
                r##"<scene width="80" height="60" frame-rate="24">
                <shape translate-x="40" translate-y="30"><rect width="80" height="60"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
                <group>{mask}
                    <shape translate-x="40" translate-y="30"><rect width="80" height="60"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
                </group>
            </scene>"##
            ))?;
            [40., 48., 52., 54., 58., 70.]
                .map(|x| {
                    let point = PickArea::Point(Point::new(x, 30.));
                    let hits =
                        scene.pick([80, 60], &ncf::frame_time(0, 24, 1), true, point, true)?;
                    Ok(hits[0][0] == 1)
                })
                .into_iter()
                .collect::<Result<Vec<_>>>()
        };
        let disk = |color: &str, filter: &str| {
            format!(
                r##"<shape translate-x="40" translate-y="30"><ellipse rx="10" ry="10"/><fill><paint><solid color="{color}"/></paint></fill>{filter}</shape>"##
            )
        };
        let mask = |kind: &str, inside: &str| format!(r#"<mask type="{kind}">{inside}</mask>"#);
        let sharp = [true, true, false, false, false, false];
        assert_eq!(front(&mask("alpha", &disk("#000000FF", "")))?, sharp);
        assert_eq!(front(&mask("luminance", &disk("#FFFFFFFF", "")))?, sharp);
        assert_eq!(
            front(&mask("luminance", &disk("#000000FF", "")))?,
            [false; 6]
        );
        // Too faint to see.
        assert_eq!(front(&mask("alpha", &disk("#FFFFFF00", "")))?, [false; 6]);
        let soft = r#"<filter><blur sigma="1"/></filter>"#;
        assert_eq!(
            front(&mask("alpha", &disk("#000000FF", soft)))?,
            [true, true, true, false, false, false]
        );
        Ok(())
    }

    /// Nothing is painted to answer where the pointer is, so nobody can say what
    /// a shader makes of a mask. What it works on is there.
    #[test]
    fn a_shader_in_a_mask_counts_as_if_it_were_not_there() -> Result<()> {
        let scene = r##"<scene width="80" height="60" frame-rate="24">
            <group>
                <mask type="alpha"><shape translate-x="40" translate-y="30"><ellipse rx="10" ry="10"/>
                    <fill><paint><solid color="#000000FF"/></paint></fill>
                    <filter><shader href="clear.wgsl"/></filter></shape></mask>
                <shape translate-x="40" translate-y="30"><rect width="80" height="60"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
            </group>
        </scene>"##;
        let clear = "fn effect(p: vec2f, color: vec4f) -> vec4f { return vec4f(); }";
        let scene = files(&[("main.nothing", scene), ("clear.wgsl", clear)])?;
        let hits = |x| {
            let point = PickArea::Point(Point::new(x, 30.));
            scene.pick([80, 60], &ncf::frame_time(0, 24, 1), true, point, true)
        };
        assert_eq!(hits(45.)?, [[0, 1]]);
        assert!(hits(55.)?.is_empty());
        Ok(())
    }

    #[test]
    fn linked_movie_picking_follows_placement_time_transform_and_mask() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let fixture = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/video/numbered-vfr.generated.mp4");
        std::fs::copy(fixture, dir.path().join("clip.mp4"))?;
        let document = Arc::new(NcfDocument::parse(
            dir.path().join("cut.nothing"),
            r##"<scene width="48" height="40" frame-rate="24">
          <shape><rect anchor-u="0" anchor-v="0" width="48" height="40"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
          <sequence href="clip.mp4" begin="1f" dur="2f" source-start="0s" translate-x="4" translate-y="3">
            <mask type="geometry"><shape><rect anchor-u="0" anchor-v="0" offset-x="3" offset-y="4" width="10" height="8"/></shape></mask>
          </sequence>
        </scene>"##
                .to_owned(),
        )?);
        let scene = Scene::prepare(
            document,
            Arc::default(),
            &mut |_| unreachable!(),
            &mut |_| {},
        )?;
        let seek = |frame, area, front_only| {
            scene.pick(
                [48, 40],
                &ncf::frame_time(frame, 24, 1),
                true,
                area,
                front_only,
            )
        };
        let covered = Point::new(10., 10.);
        for (frame, point, front) in [
            (0, covered, 0),
            (1, covered, 1),
            (2, covered, 1),
            (3, covered, 0),
            (1, Point::new(5., 10.), 0),
        ] {
            assert_eq!(
                seek(frame, PickArea::Point(point), true)?,
                vec![vec![front]],
                "frame {frame}, {point:?}",
            );
        }
        let region = Path::rect(Rect::new(8., 7., 11., 11.), None);
        assert_eq!(
            seek(1, PickArea::Region(region), false)?,
            [vec![1], vec![0]]
        );
        Ok(())
    }
}
