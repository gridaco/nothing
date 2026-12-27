//! The walk through what stands in a scene: its groups, masks and shapes. The
//! only one that samples a scene for painting.
use super::super::{
    Element, attach, box_fits, child, elements, filter, finite_scalar,
    geometry::{self, Geometry},
    is_drawable,
    moment::{DrawableScope, Moment, Present},
    paint,
    pixel_grid::PixelGrid,
    place::transform,
    rig, stroke,
};
use super::{placed, still};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::{self, ExactTime, UnqualifiedAttributes};
use nothing_picture::{
    Blend, Bounds, Drawing, Effect, Group, Items, Kind, Mask, Merged, OpenGroup, Outline, Place,
    Reading, Shape, Shared,
};
use std::rc::Rc;

/// Everything that stands in a scene or on a plane, on top of what is in `below`.
pub(in crate::render::ncf) fn children(
    ctx: &Moment<'_>,
    below: Items,
    parent: Element<'_, '_>,
    pixels: PixelGrid,
) -> Result<Items> {
    let mut walk = Walk::new(ctx, below);
    walk.children(ctx, parent, &Scope::new(pixels))?;
    walk.finish()
}

/// Things that stand beside each other, on top of the ones in `below`.
pub(super) fn siblings<'a, 'input: 'a>(
    ctx: &Moment<'_>,
    below: Items,
    nodes: impl Iterator<Item = Element<'a, 'input>>,
    pixels: PixelGrid,
) -> Result<Items> {
    let mut walk = Walk::new(ctx, below);
    walk.owners(nodes, &Scope::new(pixels));
    walk.finish()
}

/// A shape on nothing, at no moment. `boxed` says whether a shader works on a
/// group around it.
pub(super) fn alone(ctx: &Moment<'_>, shape: Element<'_, '_>, boxed: bool) -> Result<Items> {
    let mut walk = Walk::new(ctx, Items::default());
    let scope = Scope {
        boxed,
        ..Scope::new(PixelGrid::new([1; 2], [1.; 2]))
    };
    walk.owner(ctx, shape, &scope)?;
    walk.finish()
}

/// A single drawing behind a mask of the scene. Both stand at `place`.
#[cfg(feature = "host-audio")]
pub(in crate::render::ncf) fn masked(
    ctx: &Moment<'_>,
    drawing: Drawing,
    mask: Element<'_, '_>,
    place: Place,
    mut pixels: PixelGrid,
) -> Result<Items> {
    pixels.stand(&place);
    let mut walk = Walk::new(ctx, Items::default());
    let group = Group {
        merged: Some(Merged::new(Blend::Normal)),
        ..Group::default()
    };
    walk.open(place, group);
    walk.draw(Place::HERE, Some(drawing));
    let scope = Scope::new(pixels);
    walk.push(Step::Close, None, &scope);
    walk.push(Step::Mask(mask), None, &scope);
    walk.finish()
}

/// The region of a mask's shape, and where it stands in what it masks.
pub(in crate::render::ncf) fn mask_region(
    ctx: &Moment<'_>,
    shape: Element<'_, '_>,
) -> Result<(Place, Shared<Outline>)> {
    let Some(place) = transform(ctx, shape)? else {
        return Ok((Place::HERE, Shared::default()));
    };
    let geometry = geometry::resolve(ctx, geometry::element(shape)?, false)?;
    ensure!(
        !geometry.is_open,
        "{}",
        ctx.error(shape, "a geometry mask requires a closed region")
    );
    ensure!(
        geometry.region.is_empty() || box_fits(&geometry.region.around(&place)),
        "{}",
        ctx.error(shape, "transformed geometry exceeds native coordinates")
    );
    Ok((place, geometry.region))
}

/// What a step shares with the ones around it.
#[derive(Clone)]
struct Scope {
    drawable: DrawableScope,
    pixels: PixelGrid,
    /// A shader works on a group around it, in a box around everything there,
    /// also what can't be seen.
    boxed: bool,
}

impl Scope {
    fn new(pixels: PixelGrid) -> Self {
        Self {
            drawable: DrawableScope::default(),
            pixels,
            boxed: false,
        }
    }
}

enum Step<'a, 'input> {
    /// A member of a rig, and the parent that orders it among its own.
    Member(Element<'a, 'input>, Element<'a, 'input>),
    Owner(Element<'a, 'input>),
    Shape(Element<'a, 'input>, Box<Drawn<'a, 'input>>),
    // The others belong to the group that was opened last.
    Contents {
        owner: Element<'a, 'input>,
        /// What a placed film or scene shows now, on its own clock.
        source: Option<Box<ExactTime>>,
        geometry: Option<Box<Drawn<'a, 'input>>>,
    },
    Clip(Element<'a, 'input>),
    Mask(Element<'a, 'input>),
    /// Everything that paints a mask is described.
    MaskPainted(Reading),
    Close,
    /// Everything that is hidden is described.
    Forget,
}

/// The element that says which form a shape has, and that form. It takes a lot of
/// room, and most steps have none.
type Drawn<'a, 'input> = (Element<'a, 'input>, Geometry<'a, 'input>);

/// One word can take four of them, so they are kept small.
struct Pending<'a, 'input> {
    step: Step<'a, 'input>,
    scope: Scope,
    /// The element whose location a mistake in this step gets.
    at: Option<Element<'a, 'input>>,
}

/// A group that isn't finished.
struct Open {
    at: OpenGroup,
    place: Place,
    group: Group,
    /// What paints its mask, and how that is read.
    painted: Option<(Items, Reading)>,
}

/// Scenes nest thousands of groups, so what is still to do waits on the heap.
struct Walk<'m, 'a, 'input> {
    root: &'m Moment<'m>,
    pending: Vec<Pending<'a, 'input>>,
    open: Vec<Open>,
    /// Things are added to the last one. A mask that is painted has its own,
    /// and so has what is hidden.
    lists: Vec<Items>,
}

impl<'m, 'a, 'input> Walk<'m, 'a, 'input> {
    /// Goes on after what is described in `below`.
    fn new(root: &'m Moment<'m>, below: Items) -> Self {
        Self {
            root,
            pending: Vec::new(),
            open: Vec::new(),
            lists: vec![below],
        }
    }

    fn finish(mut self) -> Result<Items> {
        self.run()?;
        Ok(self
            .lists
            .pop()
            .expect("the list that everything goes into"))
    }

    fn run(&mut self) -> Result<()> {
        while let Some(Pending { step, scope, at }) = self.pending.pop() {
            let ctx = &scope.drawable.context(self.root);
            let result = self.step(ctx, step, &scope);
            match at {
                Some(node) => {
                    result.with_context(|| ncf::location(self.root.file.doc.path(), node))
                }
                None => result,
            }?;
        }
        Ok(())
    }

    fn step(&mut self, ctx: &Moment<'_>, step: Step<'a, 'input>, scope: &Scope) -> Result<()> {
        match step {
            Step::Member(member, parent) => self.member(ctx, member, parent, scope),
            Step::Owner(node) => self.owner(ctx, node, scope),
            Step::Shape(shape, drawn) => self.shape(ctx, shape, &drawn, scope),
            Step::Contents {
                owner,
                source,
                geometry,
            } => self.contents(ctx, owner, source, geometry, scope.clone()),
            Step::Clip(clip) => {
                self.group().clip = Some(rig::clip(ctx, clip)?);
                Ok(())
            }
            Step::Mask(mask) => self.mask(ctx, mask, scope),
            Step::MaskPainted(reading) => {
                let mask = self.lists.pop().expect("the list of a mask");
                self.open.last_mut().expect("a masked group").painted = Some((mask, reading));
                Ok(())
            }
            Step::Close => {
                self.close();
                Ok(())
            }
            Step::Forget => {
                self.lists.pop();
                Ok(())
            }
        }
    }

    fn push(&mut self, step: Step<'a, 'input>, at: Option<Element<'a, 'input>>, scope: &Scope) {
        self.pending.push(Pending {
            step,
            scope: scope.clone(),
            at,
        });
    }

    fn items(&mut self) -> &mut Items {
        self.lists.last_mut().expect("a list to add to")
    }

    fn open(&mut self, place: Place, group: Group) {
        let at = self.items().open();
        self.open.push(Open {
            at,
            place,
            group,
            painted: None,
        });
    }

    fn group(&mut self) -> &mut Group {
        &mut self.open.last_mut().expect("an open group").group
    }

    fn close(&mut self) {
        let Open {
            at,
            place,
            group,
            painted,
        } = self.open.pop().expect("an open group");
        match painted {
            Some((mask, reading)) => self.items().close_masked(at, place, group, mask, reading),
            None => self.items().close(at, place, group),
        }
    }

    fn owners(&mut self, nodes: impl Iterator<Item = Element<'a, 'input>>, scope: &Scope) {
        let first = self.pending.len();
        for node in nodes {
            self.push(Step::Owner(node), Some(node), scope);
        }
        self.pending[first..].reverse();
    }

    fn children(
        &mut self,
        ctx: &Moment<'_>,
        parent: Element<'a, 'input>,
        scope: &Scope,
    ) -> Result<()> {
        if ctx.rig.is_none() {
            self.owners(elements(parent).filter(|&node| is_drawable(node)), scope);
            return Ok(());
        }
        for member in rig::schedule(ctx, parent, &scope.drawable)?
            .into_iter()
            .rev()
        {
            if member.parent_element() == Some(parent) {
                self.push(Step::Owner(member), Some(member), scope);
            } else {
                self.push(Step::Member(member, parent), None, scope);
            }
        }
        Ok(())
    }

    fn member(
        &mut self,
        ctx: &Moment<'_>,
        member: Element<'a, 'input>,
        parent: Element<'a, 'input>,
        scope: &Scope,
    ) -> Result<()> {
        let Some(groups) = rig::enclosing(ctx, member, parent)? else {
            return Ok(());
        };
        let mut scope = scope.clone();
        for place in groups {
            scope.pixels.stand(&place);
            self.open(place, Group::default());
            self.push(Step::Close, None, &scope);
        }
        self.push(Step::Owner(member), Some(member), &scope);
        Ok(())
    }

    fn owner(&mut self, ctx: &Moment<'_>, node: Element<'a, 'input>, scope: &Scope) -> Result<()> {
        let name = node.tag_name().name();
        if name == "mesh" {
            return self.mesh(ctx, node);
        }
        if name == "shape"
            && let Some(items) = still::find(ctx, node, scope.boxed)
        {
            for standing in &*items {
                self.items().copy(&standing);
            }
            return Ok(());
        }
        let Some(Present {
            place,
            mut opacity,
            source,
        }) = ctx.present(node)?
        else {
            return Ok(());
        };
        ensure!(
            (0. ..=1.).contains(&opacity),
            "{}",
            ctx.error(node, "opacity must be in [0, 1]")
        );
        // A hidden rig can still reach an open bound on this sample.
        if opacity == 0. && ctx.rig.is_none() {
            return Ok(());
        }
        if name == "group"
            && let Some(sample) = ctx.motion()
        {
            let pose = sample.pose_opacity(node);
            opacity *= finite_scalar(pose.map_err(|e| ctx.motion_error(node, e))?)?;
        }
        let geometry = if name == "shape" {
            let node = geometry::element(node)?;
            let geometry = geometry::resolve(ctx, node, true)
                .with_context(|| ncf::location(ctx.file.doc.path(), node))?;
            Some(Box::new((node, geometry)))
        } else {
            None
        };
        let mut inner = scope.clone();
        inner.pixels.stand(&place);
        if let Some((_, geometry)) = geometry.as_deref() {
            inner.drawable.host = Some(Rc::new(attach::Host::shape(geometry)));
        }
        let ctx = &inner.drawable.context(self.root);
        let blend = blend(ctx, node)?;
        if blend == Some(Blend::Normal)
            && opacity == 1.
            && let Some((element, geometry)) = geometry.as_deref()
            && let Some(stack) = only_coat(ctx, node, *element)?
        {
            let drawing = if stack.has_tag_name("stroke") {
                stroke(ctx, stack, geometry, &inner.pixels, scope.boxed)
            } else {
                let bounds = &geometry.paint_bounds;
                fill(ctx, stack, &geometry.region, bounds, &inner.pixels)
            }?;
            self.draw(place, drawing);
            return Ok(());
        }
        let behind = ctx
            .child(node, "backdrop-filter")
            .map(|adjustment| {
                let within = geometry.as_deref().map(|(_, geometry)| &geometry.region);
                filter::behind(ctx, adjustment, within, scope.boxed)
            })
            .transpose()?
            .flatten();
        let changes_below = blend.is_none() || behind.is_some();
        if opacity == 0. {
            // Mistakes in it are still reported, but nothing of it shows.
            self.lists.push(Items::default());
            self.push(Step::Forget, None, scope);
            if !changes_below && blend == Some(Blend::Normal) {
                // Films rely on it that brushes can be as dense as they like
                // in a merged group that is hidden.
                inner.pixels.hide();
            }
        }
        let group = Group {
            behind,
            merged: blend.map(Merged::new),
            opacity,
            ..Group::default()
        };
        self.open(place, group);
        self.push(Step::Close, None, &inner);
        let owner = Some(node);
        let contents = Step::Contents {
            owner: node,
            source: source.map(Box::new),
            geometry,
        };
        let contents = Some((contents, owner));
        // Of two mistakes the one that comes first here is reported.
        let steps = if changes_below {
            [
                (ctx.child(node, "mask")).map(|mask| (Step::Mask(mask), owner)),
                (ctx.child(node, "clip")).map(|clip| (Step::Clip(clip), owner)),
                contents,
            ]
        } else {
            [
                contents,
                (ctx.child(node, "clip")).map(|clip| (Step::Clip(clip), None)),
                (ctx.child(node, "mask")).map(|mask| (Step::Mask(mask), Some(mask))),
            ]
        };
        for (step, at) in steps.into_iter().rev().flatten() {
            self.push(step, at, &inner);
        }
        Ok(())
    }

    fn mesh(&mut self, ctx: &Moment<'_>, node: Element<'a, 'input>) -> Result<()> {
        let Some((bent, group)) = rig::mesh(ctx, node)? else {
            return Ok(());
        };
        if let Some(group) = group {
            self.open(Place::HERE, group);
            self.items().push(Place::HERE, Kind::Bent(bent));
            self.close();
        } else {
            self.items().push(Place::HERE, Kind::Bent(bent));
        }
        Ok(())
    }

    fn mask(&mut self, ctx: &Moment<'_>, mask: Element<'a, 'input>, scope: &Scope) -> Result<()> {
        let source = child(mask, "shape")
            .or_else(|| child(mask, "mesh"))
            .with_context(|| ctx.error(mask, "mask needs one source"))?;
        let reading = match &*ctx.string(mask, "type", "")? {
            "geometry" => {
                self.group().mask = Some(if source.has_tag_name("mesh") {
                    Mask::Silhouette(rig::silhouette(ctx, source)?)
                } else {
                    let (place, outline) = mask_region(ctx, source)?;
                    Mask::Outline { place, outline }
                });
                return Ok(());
            }
            "alpha" => Reading::Alpha,
            "luminance" => Reading::Brightness,
            _ => bail!("{}", ctx.error(mask, "unknown mask type")),
        };
        self.lists.push(Items::default());
        self.push(Step::MaskPainted(reading), None, scope);
        self.push(Step::Owner(source), Some(source), scope);
        Ok(())
    }

    fn contents(
        &mut self,
        ctx: &Moment<'_>,
        owner: Element<'a, 'input>,
        source: Option<Box<ExactTime>>,
        geometry: Option<Box<Drawn<'a, 'input>>>,
        mut scope: Scope,
    ) -> Result<()> {
        if let Some(filter) = ctx.child(owner, "filter") {
            let effects = filter::effects(ctx, filter, scope.boxed)?;
            scope.pixels.reach(&effects, None);
            scope.boxed |= effects.iter().any(|it| matches!(it, Effect::Look(_)));
            if let Some(merged) = &mut self.group().merged {
                merged.effects = effects;
            }
        }
        if let Some(geometry) = geometry {
            // Where the geometry stands in the file decides what lies on it.
            let element = geometry.0.range().start;
            let drawables = || elements(owner).filter(|&node| is_drawable(node));
            self.owners(
                drawables().filter(|node| node.range().start > element),
                &scope,
            );
            self.push(Step::Shape(owner, geometry), Some(owner), &scope);
            self.owners(
                drawables().filter(|node| node.range().start < element),
                &scope,
            );
            return Ok(());
        }
        if let Some(source) = source {
            if let Some(href) = owner.unqualified_attribute("href") {
                if let Some(kind) = placed(ctx, owner, href, &source, &scope.pixels)? {
                    self.items().push(Place::HERE, kind);
                }
                return Ok(());
            }
            scope.drawable.time = Some(Rc::new(*source));
        }
        self.children(ctx, owner, &scope)
    }

    fn shape(
        &mut self,
        ctx: &Moment<'_>,
        shape: Element<'a, 'input>,
        (element, geometry): &Drawn<'a, 'input>,
        Scope { pixels, boxed, .. }: &Scope,
    ) -> Result<()> {
        let bounds = &geometry.paint_bounds;
        for shadow in filter::box_shadows(ctx, shape, *element, geometry, false, *boxed)? {
            self.items().push(Place::HERE, Kind::BoxShadow(shadow));
        }
        for (region, stack) in &geometry.fills {
            let drawing = fill(ctx, *stack, region, bounds, pixels)?;
            self.draw(Place::HERE, drawing);
        }
        if let Some(stack) = (ctx.child(shape, "fill")).filter(|_| !element.has_tag_name("text")) {
            let drawing = fill(ctx, stack, &geometry.region, bounds, pixels)?;
            self.draw(Place::HERE, drawing);
        }
        for shadow in filter::box_shadows(ctx, shape, *element, geometry, true, *boxed)? {
            self.items().push(Place::HERE, Kind::BoxShadow(shadow));
        }
        for node in ctx.children(shape, "stroke") {
            let drawing = stroke(ctx, node, geometry, pixels, *boxed)?;
            self.draw(Place::HERE, drawing);
        }
        Ok(())
    }

    fn draw(&mut self, place: Place, drawing: Option<Drawing>) {
        if let Some(drawing) = drawing {
            self.items().push(place, Kind::Drawing(drawing));
        }
    }
}

/// How what an owner holds is laid on what is below. Without a blend it is
/// painted straight there.
fn blend(ctx: &Moment<'_>, owner: Element<'_, '_>) -> Result<Option<Blend>> {
    let default = if owner.has_tag_name("group") {
        "pass-through"
    } else {
        "normal"
    };
    Ok(match &*ctx.string(owner, "blend-mode", default)? {
        "normal" => Some(Blend::Normal),
        "multiply" => Some(Blend::Multiply),
        "screen" => Some(Blend::Screen),
        // An effect needs an image of its own to work on.
        "pass-through" => (ctx.child(owner, "filter"))
            .is_some_and(|filter| elements(filter).next().is_some())
            .then_some(Blend::Normal),
        mode => bail!(
            "{}",
            ctx.error(owner, format!("unsupported drawable blend mode {mode}"))
        ),
    })
}

/// The one coat of a shape that has nothing else and needs no group.
fn only_coat<'a, 'input>(
    ctx: &Moment<'_>,
    shape: Element<'a, 'input>,
    element: Element<'a, 'input>,
) -> Result<Option<Element<'a, 'input>>> {
    let Some(stack) = (ctx.child(shape, "fill")).or_else(|| ctx.child(shape, "stroke")) else {
        return Ok(None);
    };
    if element.has_tag_name("text")
        || !elements(shape)
            .all(|item| item == element || item == stack || item.has_tag_name("animate"))
    {
        return Ok(None);
    }
    let mut paints = elements(stack).filter(|paint| paint.has_tag_name("paint"));
    let (Some(paint), None) = (paints.next(), paints.next()) else {
        return Ok(None);
    };
    Ok((ctx.string(paint, "blend-mode", "normal")? == "normal").then_some(stack))
}

fn fill(
    ctx: &Moment<'_>,
    stack: Element<'_, '_>,
    region: &Shared<Outline>,
    bounds: &Bounds,
    pixels: &PixelGrid,
) -> Result<Option<Drawing>> {
    if region.is_empty() {
        return Ok(None);
    }
    Ok(Some(Drawing {
        inks: paint::inks(ctx, stack, bounds, pixels.density(bounds))?,
        shape: Shape::Outline(region.clone()),
    }))
}

fn stroke(
    ctx: &Moment<'_>,
    stroke: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
    pixels: &PixelGrid,
    boxed: bool,
) -> Result<Option<Drawing>> {
    let bounds = &geometry.paint_bounds;
    let near = pixels.near(bounds);
    let mark = stroke::mark(ctx, stroke, geometry, Some(near.pixel()), boxed)
        .with_context(|| ncf::location(ctx.file.doc.path(), stroke))?;
    let mark = match mark {
        stroke::Mark::Region(region) => return fill(ctx, stroke, &region, bounds, pixels),
        stroke::Mark::Tone(mark) => mark,
    };
    if mark.footprint.is_empty() {
        return Ok(None);
    }
    let inks = paint::inks(ctx, stroke, bounds, pixels.density(bounds))?;
    let brush = child(stroke, "brush").unwrap_or(stroke);
    mark.check_copies(&near)
        .map_err(|error| ctx.error(brush, error))?;
    Ok(Some(Drawing {
        shape: Shape::Mark(mark.mark),
        inks,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render::ncf::{Scene, testing::*};
    use crate::{graphics::SampleTime, project::FrameRate};
    use nothing_format::ncf::NcfDocument;
    use std::path::Path;
    use std::sync::Arc;

    #[test]
    fn deeply_grouped_scene_preserves_transforms_and_sibling_state() -> Result<()> {
        const DEPTH: usize = 8192;
        let scene = source(&format!(
            r##"<scene width="12" height="8">
                <group translate-x="4" opacity="0.5">{}<shape translate-x="2" translate-y="2">
                    <rect width="2" height="2"/>
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                </shape>{}</group>
                <shape translate-x="2" translate-y="2">
                    <rect width="2" height="2"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
            </scene>"##,
            "<group>".repeat(DEPTH),
            "</group>".repeat(DEPTH),
        ))?;
        let raster = scene.paint_frame(
            [12, 8],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 2, 2), [255, 0, 0, 255]);
        assert!((127..=128).contains(&pixel(&raster, 6, 2)[3]));
        #[cfg(feature = "host-audio")]
        {
            let time = ncf::frame_time(0, 24, 1);
            let hits = scene.pick(
                [12, 8],
                &time,
                true,
                crate::render::ncf::PickArea::Point([6., 2.]),
                false,
            )?;
            assert_eq!(hits, vec![vec![0; DEPTH + 2]]);
            assert!(
                scene
                    .editor_pose([12, 8], &time, &hits[0], true, None)?
                    .is_some()
            );
        }
        Ok(())
    }

    #[test]
    fn painted_masks_can_own_deeply_nested_masks() -> Result<()> {
        const DEPTH: usize = 512;
        for (blend, filter) in [
            ("normal", ""),
            ("pass-through", ""),
            (
                "normal",
                r#"<backdrop-filter><blur sigma="1"/></backdrop-filter>"#,
            ),
        ] {
            let shape = format!(
                r##"<shape blend-mode="{blend}"><rect width="8" height="8"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                {filter}<mask type="alpha">"##
            );
            let scene = source(&format!(
                r##"<scene width="4" height="4">{}<shape>
                <rect width="4" height="4"/>
                <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
            </shape>{}</scene>"##,
                shape.repeat(DEPTH),
                "</mask></shape>".repeat(DEPTH),
            ))?;
            let raster = scene.paint_frame(
                [4, 4],
                SampleTime::at(0, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )?;
            assert_eq!(pixel(&raster, 1, 1), [255; 4]);
            assert_eq!(pixel(&raster, 3, 3), [0; 4]);
        }
        Ok(())
    }

    #[test]
    fn single_fill_uses_the_completed_text_outline() -> Result<()> {
        let arithmetic = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance/attached-drawables/arithmetic.ttf");
        let serif = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf");
        let scene = fixture(
            "conformance/fonts/caption.nothing",
            &[
                ("NCF Arithmetic", 400, &arithmetic),
                ("PT Serif", 400, &serif),
            ],
        )?;
        scene.visit_base_text(&scene.file, |ctx, node| {
            let geometry = crate::render::ncf::text::geometry(ctx, node, true)?;
            assert!(!geometry.region.is_empty());
            assert_eq!(geometry.fills.len(), 1);
            let [outline, fill] = [&geometry.region, &geometry.fills[0].0];
            assert!(Arc::ptr_eq(outline.arc(), fill.arc()));
            Ok(())
        })
    }

    #[test]
    fn a_referenced_cameras_view_composes_inside_the_placement() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let child = folder.path().join("child.nothing");
        std::fs::write(
            &child,
            r##"<scene width="8" height="8" camera="close" background="#00FF00FF">
          <camera id="close" center-x="2" center-y="2" zoom="2"/>
          <shape><rect anchor-u="0" anchor-v="0" offset-x="2" offset-y="2" width="1" height="1"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape></scene>"##,
        )?;
        let master = Arc::new(NcfDocument::parse(folder.path().join("master.nothing"), r##"<scene width="20" height="12" frame-rate="24" background="#0000FFFF">
          <sequence href="child.nothing" begin="0f" dur="1f" source-start="0s" translate-x="6" translate-y="2"/>
        </scene>"##.to_owned())?);
        let scene = Scene::prepare(
            master,
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )?;
        let picture = scene.paint_frame(
            [20, 12],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&picture, 5, 2), [0, 0, 255, 255]);
        assert_eq!(pixel(&picture, 6, 2), [0, 255, 0, 255]);
        assert_eq!(pixel(&picture, 10, 6), [255, 0, 0, 255]);
        assert_eq!(pixel(&picture, 14, 2), [0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn a_masked_group_in_a_scene_placed_out_of_sight_shows_nothing() -> Result<()> {
        let folder = tempfile::tempdir()?;
        let sheet = |width, color| {
            format!(
                r#"<shape><rect anchor-u="0" anchor-v="0" width="{width}" height="8"/>
                  <fill><paint><solid color="{color}"/></paint></fill></shape>"#
            )
        };
        let (red, white) = (sheet(8, "#FF0000FF"), sheet(4, "#FFFFFFFF"));
        for mask in ["alpha", "luminance", "geometry"] {
            // A geometry mask reads the outline alone.
            let by = match mask {
                "geometry" => {
                    r#"<shape><rect anchor-u="0" anchor-v="0" width="4" height="8"/></shape>"#
                }
                _ => &white,
            };
            std::fs::write(
                folder.path().join("child.nothing"),
                format!(
                    r#"<scene width="8" height="8">
                      <group>{red}<mask type="{mask}">{by}</mask></group></scene>"#
                ),
            )?;
            for (x, left) in [(4, RED), (16, BLUE), (100, BLUE), (-100, BLUE)] {
                let master = NcfDocument::parse(
                    folder.path().join("master.nothing"),
                    format!(
                        r##"<scene width="16" height="8" frame-rate="24" background="#0000FFFF">
                          <sequence href="child.nothing" begin="0f" dur="1f" source-start="0s"
                            translate-x="{x}"/></scene>"##
                    ),
                )?;
                let scene = Scene::prepare(
                    Arc::new(master),
                    Arc::default(),
                    &mut |path| NcfDocument::open(path).map(Arc::new),
                    &mut |_| {},
                )?;
                let raster = scene.paint_frame(
                    [16, 8],
                    SampleTime::at(0, None, 0),
                    FrameRate(24, 1),
                    true,
                    &Kept::default(),
                    None,
                )?;
                // The mask lets the left half of the placed scene show.
                assert_eq!(pixel(&raster, 6, 4), left, "{mask} at {x}");
                assert_eq!(pixel(&raster, 10, 4), BLUE, "{mask} at {x}");
            }
        }
        Ok(())
    }

    #[test]
    fn large_things_in_a_tiny_turned_group_show() -> Result<()> {
        let half = r#"<shape><rect width="4000000" height="8000000" offset-x="-2000000"/></shape>"#;
        for (mask, right) in [
            (String::new(), RED),
            (format!(r#"<mask type="geometry">{half}</mask>"#), [0; 4]),
        ] {
            let scene = source(&format!(
                r##"<scene width="8" height="8" frame-rate="24">
                  <group translate-x="4" translate-y="4" rotate="90"
                      scale-x="0.000002" scale-y="0.000002">{mask}
                    <group rotate="-90" scale-x="500000" scale-y="500000">
                      <shape><rect width="8" height="8"/>
                        <fill><paint><solid color="#FF0000FF"/></paint></fill>
                      </shape>
                    </group>
                  </group>
                </scene>"##
            ))?;
            let raster = scene.paint_own_size(0)?;
            // A quarter turn puts the left half of the mask at the top.
            assert_eq!(pixel(&raster, 4, 1), RED);
            assert_eq!(pixel(&raster, 4, 6), right);
        }
        Ok(())
    }

    #[test]
    fn pass_through_opacity_covers_overlapping_strokes_once() -> Result<()> {
        let scene = source(
            r##"<scene width="72" height="48" background="#000000FF">
              <group translate-x="0.25" translate-y="0.25" opacity="0.5">
                <shape>
                  <path d="M8 16H32"/>
                  <stroke stroke-width="4" stroke-linecap="round">
                    <paint><solid color="#FFFFFFFF"/></paint>
                  </stroke>
                </shape>
                <shape>
                  <path d="M20 8V24"/>
                  <stroke stroke-width="4" stroke-linecap="round">
                    <paint><solid color="#FFFFFFFF"/></paint>
                  </stroke>
                </shape>
              </group>
            </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [72, 48],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        for (x, y) in [(12, 16), (20, 16), (20, 10)] {
            let [r, g, b, a] = pixel(&raster, x, y);
            assert!(r.abs_diff(128) <= 1 && r == g && g == b && a == 255);
        }
        let [r, g, b, a] = pixel(&raster, 6, 16);
        assert!((1..127).contains(&r) && r == g && g == b && a == 255);
        assert_eq!(pixel(&raster, 5, 16), [0, 0, 0, 255]);
        assert_eq!(pixel(&raster, 56, 32), [0, 0, 0, 255]);
        Ok(())
    }

    #[test]
    fn compound_path_winding_controls_fill_mask_and_boolean() -> Result<()> {
        let scene = fixture("conformance/compound-path.nothing", &[])?;
        for frame in [1, 0, 1] {
            let raster = scene.paint_frame(
                [72, 24],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &Kept::default(),
                None,
            )?;
            for x in [0, 24, 48] {
                assert_eq!(pixel(&raster, x + 4, 12), [255; 4]);
                assert_eq!(
                    pixel(&raster, x + 12, 12),
                    if frame == 0 { [255; 4] } else { [0; 4] }
                );
            }
        }
        Ok(())
    }

    #[test]
    fn blend_uses_the_assembled_paint_stack_within_its_drawable() -> Result<()> {
        let scene = source(
            r##"<scene width="64" height="48" background="#0000FFFF">
          <shape>
            <shape u="0" v="0" translate-x="-4">
              <rect anchor-u="0" anchor-v="0" width="14" height="12"/>
              <fill><paint><solid color="#00FF00FF"/></paint></fill>
            </shape>
            <rect anchor-u="0" anchor-v="0" offset-x="10" offset-y="10" width="20" height="12"/>
            <fill>
              <paint blend-mode="multiply"><solid color="#FF0000FF"/></paint>
              <paint><solid color="#FFFFFFFF"/></paint>
            </fill>
          </shape>
        </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [64, 48],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 12, 15), [0, 255, 0, 255]);
        assert_eq!(pixel(&raster, 22, 15), [255; 4]);
        assert_eq!(pixel(&raster, 36, 15), [0, 0, 255, 255]);
        Ok(())
    }

    #[test]
    fn luminance_mask_multiplies_encoded_luminance_by_source_alpha() -> Result<()> {
        let scene = source(
            r##"<scene width="16" height="16"><shape>
          <rect anchor-u="0" anchor-v="0" width="16" height="16"/>
          <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
          <mask type="luminance"><shape>
            <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="8" height="8"/>
            <fill><paint><solid color="#00FF0080"/></paint></fill>
          </shape></mask>
        </shape></scene>"##,
        )?;
        let raster = scene.paint_frame(
            [16, 16],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &Kept::default(),
            None,
        )?;
        let [r, g, b, a] = pixel(&raster, 8, 8);
        assert!(a.abs_diff(92) <= 1, "{a}");
        assert_eq!([r, g, b], [a; 3]);
        assert_eq!(pixel(&raster, 1, 8), [0; 4]);
        Ok(())
    }
}
