//! Describes one scene at one moment as a picture. Nothing else walks through
//! a scene for painting, and every mistake that shows in a frame is reported
//! from here.
use super::{
    Element, Kept, Scene, attach, child, elements,
    file::SceneFile,
    filter, finite_scalar, fonts,
    geometry::{self, Geometry},
    is_drawable,
    moment::{DrawableScope, Moment},
    outline::Region,
    paint,
    patch::ArtworkPatch,
    pixel_grid::PixelGrid,
    place::{as_data, transform},
    rig, space, view_rect,
};
use crate::{
    MAX_SURFACE_DIMENSION, graphics::SampleTime, project::FrameRate,
    render_snapshot::RenderViewport,
};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::{self, ExactTime, Sample, UnqualifiedAttributes};
use nothing_picture::{
    Blend, Color, Content, Drawing, Group, Items, Kind, Mask, OpenGroup, Picture, Place, Reading,
    Shape,
};
#[cfg(feature = "host-audio")]
use nothing_picture::{Fill, Ink};
#[cfg(feature = "host-audio")]
use skia_safe::Path;
use skia_safe::{Matrix, Rect};
use std::{ops::Range, rc::Rc, sync::Arc};

impl Scene {
    /// Everything a frame shows. `drawables` picks from what stands in the
    /// scene itself, in file order. The background belongs to the first part.
    pub(in crate::render) fn describe(
        &self,
        viewport: RenderViewport,
        scale_to_output: bool,
        (time, fps): (SampleTime, FrameRate),
        kept: &Kept,
        drawables: Range<usize>,
        pose: Option<&ArtworkPatch>,
    ) -> Result<Picture> {
        let time = time.exact_seconds(fps);
        let inherited = viewport.authored.map(f64::from);
        let authored = self.file.viewport.unwrap_or(inherited);
        let size = self.raster_size(viewport, scale_to_output, authored)?;
        let scale = if viewport.raster.fit
            || (scale_to_output && size != authored.map(|n| n.ceil() as u32))
        {
            let scale = std::array::from_fn::<_, 2, _>(|axis| {
                (f64::from(size[axis]) / authored[axis]) as f32
            });
            ensure!(
                scale.into_iter().all(f32::is_finite),
                "viewport scale exceeds the native transform range"
            );
            scale
        } else {
            [1.; 2]
        };
        let scene = Placed {
            file: &self.file,
            fonts: &self.fonts,
            time: &time,
            viewport: authored,
            inputs: &self.inputs,
            saved: None,
            pose,
            kept,
        }
        .describe(drawables, PixelGrid::new(size, scale));
        let fallbacks = self.fonts.check_frozen_fallbacks();
        let scene = scene?;
        fallbacks?;
        Ok(Picture { size, scale, scene })
    }

    fn raster_size(
        &self,
        viewport: RenderViewport,
        scale_to_output: bool,
        authored: [f64; 2],
    ) -> Result<[u32; 2]> {
        if scale_to_output {
            return Ok(viewport.raster.size);
        }
        let scale = viewport.raster.scale(viewport.authored);
        let extent = if viewport.raster.fit {
            let scaled: [f64; 2] = std::array::from_fn(|axis| authored[axis] * scale[axis]);
            // A placed scene may extend past its enclosing output. Keep
            // its complete independent raster within the device limit.
            let reduction = (scaled[0].max(scaled[1]) / f64::from(MAX_SURFACE_DIMENSION)).max(1.);
            scaled.map(|side| (side / reduction).round().max(1.))
        } else {
            authored.map(f64::ceil)
        };
        ensure!(
            extent
                .iter()
                .all(|&n| n <= f64::from(MAX_SURFACE_DIMENSION)),
            "{}: NCF canvas exceeds native surface limits",
            self.file.doc.path().display(),
        );
        Ok(extent.map(|n| n as u32))
    }
}

/// A scene file with everything that is the same for all that stands in it.
struct Placed<'a> {
    file: &'a SceneFile,
    fonts: &'a fonts::FontEnvironment,
    time: &'a ExactTime,
    viewport: [f64; 2],
    inputs: &'a [String],
    saved: Option<&'a str>,
    pose: Option<&'a ArtworkPatch>,
    kept: &'a Kept,
}

impl Placed<'_> {
    fn describe(
        &self,
        drawables: Range<usize>,
        mut pixels: PixelGrid,
    ) -> Result<nothing_picture::Scene> {
        let file = self.file;
        let xml = file.xml();
        let frame = file
            .rig
            .as_ref()
            .map(|rig| rig.frame(xml, self.inputs, self.saved))
            .transpose()?;
        let root = xml.root_element();
        let edges = view_rect(self.viewport)?;
        let host = attach::Host::scene(edges);
        let ctx = Moment {
            file,
            fonts: self.fonts,
            sample: Sample {
                time: Some(self.time),
                rate: file.rate.as_ref(),
            },
            viewport: self.viewport,
            host: &host,
            rig: frame.as_ref(),
            inputs: self.inputs,
            pose: self.pose,
            kept: Some(self.kept),
        };
        pixels.clip(edges);
        let whole = drawables == (0..usize::MAX);
        let (background, content) = if file.spatial {
            ensure!(whole, "a spatial scene needs all of its planes");
            let (background, space) = space::describe(&ctx, root, &pixels)?;
            (background, Content::Space(space))
        } else {
            let background = if drawables.start == 0 {
                background(&ctx, root)?
            } else {
                None
            };
            let view = ctx.camera_view(root)?;
            pixels.stand(&view);
            ensure!(
                whole || ctx.rig.is_none(),
                "rig order requires a complete paint scope"
            );
            let scope = Scope::new(pixels);
            let mut walk = Walk::new(&ctx);
            if ctx.rig.is_some() {
                walk.children(&ctx, root, &scope)?;
            } else {
                walk.owners(
                    elements(root)
                        .filter(|&node| is_drawable(node))
                        .skip(drawables.start)
                        .take(drawables.len()),
                    &scope,
                );
            }
            let content = Content::Flat {
                view: as_data(&view),
                items: walk.finish()?,
            };
            (background, content)
        };
        Ok(nothing_picture::Scene {
            extent: self.viewport,
            background,
            content,
        })
    }
}

pub(super) fn background(ctx: &Moment<'_>, scene: Element<'_, '_>) -> Result<Option<Color>> {
    let color = ctx.color(scene, "background")?;
    Ok((color.alpha > 0.).then_some(color))
}

/// Everything that stands in a parent of its own, such as a plane.
pub(super) fn children(
    ctx: &Moment<'_>,
    parent: Element<'_, '_>,
    pixels: PixelGrid,
) -> Result<Items> {
    let mut walk = Walk::new(ctx);
    walk.children(ctx, parent, &Scope::new(pixels))?;
    walk.finish()
}

/// One white pixel that shows as much as a mask lets through at a point.
#[cfg(feature = "host-audio")]
pub(super) fn masked_pixel(
    ctx: &Moment<'_>,
    mask: Element<'_, '_>,
    point: skia_safe::Point,
) -> Result<Picture> {
    let place = Matrix::translate((0.5 - point.x, 0.5 - point.y));
    let mut pixels = PixelGrid::new([1; 2], [1.; 2]);
    pixels.stand(&place);
    let scope = Scope::new(pixels);
    let around = Rect::new(point.x - 1., point.y - 1., point.x + 1., point.y + 1.);
    let white = Drawing {
        shape: Shape::Outline(Region::from(Path::rect(around, None)).outline()),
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
    let mut walk = Walk::new(ctx);
    let group = Group {
        blend: Some(Blend::Normal),
        ..Group::default()
    };
    walk.open(as_data(&place), group);
    walk.items().push(Place::HERE, Kind::Drawing(white));
    walk.push(Step::Close, None, &scope);
    walk.push(Step::Mask(mask), None, &scope);
    Ok(Picture {
        size: [1; 2],
        scale: [1.; 2],
        scene: nothing_picture::Scene {
            extent: [1.; 2],
            background: None,
            content: Content::Flat {
                view: Place::HERE,
                items: walk.finish()?,
            },
        },
    })
}

/// The region of a mask's shape, and where it stands in what it masks.
pub(super) fn mask_region(ctx: &Moment<'_>, shape: Element<'_, '_>) -> Result<(Matrix, Region)> {
    let Some(matrix) = transform(ctx, shape)? else {
        return Ok(Default::default());
    };
    let geometry = geometry::resolve(ctx, geometry::element(shape)?, false)?;
    ensure!(
        !geometry.is_open,
        "{}",
        ctx.error(shape, "a geometry mask requires a closed region")
    );
    ensure!(
        matrix.map_rect(geometry.region.path.bounds()).0.is_finite(),
        "{}",
        ctx.error(shape, "transformed geometry exceeds native coordinates")
    );
    Ok((matrix, geometry.region))
}

/// What a step shares with the ones around it.
#[derive(Clone)]
struct Scope {
    drawable: DrawableScope,
    pixels: PixelGrid,
}

impl Scope {
    fn new(pixels: PixelGrid) -> Self {
        Self {
            drawable: DrawableScope::default(),
            pixels,
        }
    }
}

enum Step<'a, 'input> {
    /// A member of a rig, and the parent that orders it among its own.
    Member(Element<'a, 'input>, Element<'a, 'input>),
    Owner(Element<'a, 'input>),
    Shape(
        Element<'a, 'input>,
        Element<'a, 'input>,
        Geometry<'a, 'input>,
    ),
    // The others belong to the group that was opened last.
    Contents {
        owner: Element<'a, 'input>,
        /// What a placed film or scene shows now, on its own clock.
        source: Option<ExactTime>,
        geometry: Option<(Element<'a, 'input>, Geometry<'a, 'input>)>,
    },
    Clip(Element<'a, 'input>),
    Mask(Element<'a, 'input>),
    /// Everything that paints a mask is described.
    MaskPainted,
    Close,
}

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
    /// What paints its mask.
    mask: Items,
}

/// Scenes nest thousands of groups, so what is still to do waits on the heap.
struct Walk<'m, 'a, 'input> {
    root: &'m Moment<'m>,
    pending: Vec<Pending<'a, 'input>>,
    open: Vec<Open>,
    /// Things are added to the last one. A mask that is painted has its own.
    lists: Vec<Items>,
}

impl<'m, 'a, 'input> Walk<'m, 'a, 'input> {
    fn new(root: &'m Moment<'m>) -> Self {
        Self {
            root,
            pending: Vec::new(),
            open: Vec::new(),
            lists: vec![Items::default()],
        }
    }

    fn finish(mut self) -> Result<Items> {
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
        Ok(self
            .lists
            .pop()
            .expect("the list that everything goes into"))
    }

    fn step(&mut self, ctx: &Moment<'_>, step: Step<'a, 'input>, scope: &Scope) -> Result<()> {
        match step {
            Step::Member(member, parent) => self.member(ctx, member, parent, scope),
            Step::Owner(node) => self.owner(ctx, node, scope),
            Step::Shape(shape, element, geometry) => {
                self.shape(ctx, shape, element, &geometry, &scope.pixels)
            }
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
            Step::MaskPainted => {
                let painted = self.lists.pop().expect("the list of a mask");
                self.open.last_mut().expect("a masked group").mask = painted;
                Ok(())
            }
            Step::Close => {
                self.close();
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
            mask: Items::default(),
        });
    }

    fn group(&mut self) -> &mut Group {
        &mut self.open.last_mut().expect("an open group").group
    }

    fn close(&mut self) {
        let open = self.open.pop().expect("an open group");
        self.items()
            .close(open.at, open.place, open.group, open.mask);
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
        for matrix in groups {
            scope.pixels.stand(&matrix);
            self.open(as_data(&matrix), Group::default());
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
        let source = if name == "sequence" {
            let Some(source) = ctx.placement_time(node)? else {
                return Ok(());
            };
            Some(source)
        } else {
            None
        };
        let Some(matrix) = transform(ctx, node)? else {
            return Ok(());
        };
        let mut opacity = ctx.scalar(node, "opacity", 1.)?;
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
            Some((node, geometry))
        } else {
            None
        };
        let mut inner = scope.clone();
        inner.pixels.stand(&matrix);
        if let Some((_, geometry)) = &geometry {
            inner.drawable.host = Some(Rc::new(attach::Host::shape(geometry)));
        }
        let ctx = &inner.drawable.context(self.root);
        let place = as_data(&matrix);
        let blend = blend(ctx, node)?;
        if blend == Some(Blend::Normal)
            && opacity == 1.
            && let Some((element, geometry)) = &geometry
            && let Some(stack) = only_coat(ctx, node, *element)?
        {
            let drawing = if stack.has_tag_name("stroke") {
                stroke(ctx, stack, geometry, &inner.pixels)
            } else {
                let bounds = geometry.paint_bounds;
                fill(ctx, stack, &geometry.region, bounds, &inner.pixels)
            }?;
            self.draw(place, drawing);
            return Ok(());
        }
        let behind = child(node, "backdrop-filter")
            .map(|adjustment| {
                let within = geometry.as_ref().map(|(_, geometry)| &geometry.region);
                filter::behind(ctx, adjustment, within)
            })
            .transpose()?
            .flatten();
        let changes_below = blend.is_none() || behind.is_some();
        let group = Group {
            blend,
            behind,
            opacity,
            ..Group::default()
        };
        self.open(place, group);
        self.push(Step::Close, None, &inner);
        let owner = Some(node);
        let contents = Step::Contents {
            owner: node,
            source,
            geometry,
        };
        let contents = Some((contents, owner));
        // Of two mistakes the one that comes first here is reported.
        let steps = if changes_below {
            [
                child(node, "mask").map(|mask| (Step::Mask(mask), owner)),
                child(node, "clip").map(|clip| (Step::Clip(clip), owner)),
                contents,
            ]
        } else {
            [
                contents,
                child(node, "clip").map(|clip| (Step::Clip(clip), None)),
                child(node, "mask").map(|mask| (Step::Mask(mask), Some(mask))),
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
        let mask = match ctx.string(mask, "type", "")?.as_str() {
            "geometry" if source.has_tag_name("mesh") => {
                Mask::Silhouette(rig::silhouette(ctx, source)?)
            }
            "geometry" => {
                let (matrix, region) = mask_region(ctx, source)?;
                Mask::Outline {
                    place: as_data(&matrix),
                    outline: region.outline(),
                }
            }
            "alpha" => Mask::Painted(Reading::Alpha),
            "luminance" => Mask::Painted(Reading::Brightness),
            _ => bail!("{}", ctx.error(mask, "unknown mask type")),
        };
        if let Mask::Painted(_) = mask {
            self.lists.push(Items::default());
            self.push(Step::MaskPainted, None, scope);
            self.push(Step::Owner(source), Some(source), scope);
        }
        self.group().mask = Some(mask);
        Ok(())
    }

    fn contents(
        &mut self,
        ctx: &Moment<'_>,
        owner: Element<'a, 'input>,
        source: Option<ExactTime>,
        geometry: Option<(Element<'a, 'input>, Geometry<'a, 'input>)>,
        mut scope: Scope,
    ) -> Result<()> {
        if let Some(filter) = child(owner, "filter") {
            let effects = filter::effects(ctx, filter)?;
            scope.pixels.reach(&effects);
            self.group().effects = effects;
        }
        if let Some((element, geometry)) = geometry {
            // Where the geometry stands in the file decides what lies on it.
            let drawables = || elements(owner).filter(|&node| is_drawable(node));
            self.owners(
                drawables().filter(|node| node.range().start > element.range().start),
                &scope,
            );
            self.push(Step::Shape(owner, element, geometry), Some(owner), &scope);
            self.owners(
                drawables().filter(|node| node.range().start < element.range().start),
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
            scope.drawable.time = Some(Rc::new(source));
        }
        self.children(ctx, owner, &scope)
    }

    fn shape(
        &mut self,
        ctx: &Moment<'_>,
        shape: Element<'a, 'input>,
        element: Element<'a, 'input>,
        geometry: &Geometry<'a, 'input>,
        pixels: &PixelGrid,
    ) -> Result<()> {
        let bounds = geometry.paint_bounds;
        for shadow in filter::box_shadows(ctx, shape, element, geometry, false)? {
            self.items().push(Place::HERE, Kind::BoxShadow(shadow));
        }
        for (region, stack) in &geometry.fills {
            let drawing = fill(ctx, *stack, region, bounds, pixels)?;
            self.draw(Place::HERE, drawing);
        }
        if let Some(stack) = child(shape, "fill").filter(|_| !element.has_tag_name("text")) {
            let drawing = fill(ctx, stack, &geometry.region, bounds, pixels)?;
            self.draw(Place::HERE, drawing);
        }
        for shadow in filter::box_shadows(ctx, shape, element, geometry, true)? {
            self.items().push(Place::HERE, Kind::BoxShadow(shadow));
        }
        for node in elements(shape).filter(|n| n.has_tag_name("stroke")) {
            let drawing = stroke(ctx, node, geometry, pixels)?;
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
    Ok(match ctx.string(owner, "blend-mode", default)?.as_str() {
        "normal" => Some(Blend::Normal),
        "multiply" => Some(Blend::Multiply),
        "screen" => Some(Blend::Screen),
        // An effect needs a picture of its own to work on.
        "pass-through" => child(owner, "filter")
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
    let Some(stack) = child(shape, "fill").or_else(|| child(shape, "stroke")) else {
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
    region: &Region,
    bounds: Rect,
    pixels: &PixelGrid,
) -> Result<Option<Drawing>> {
    if region.path.is_empty() {
        return Ok(None);
    }
    Ok(Some(Drawing {
        inks: paint::inks(ctx, stack, bounds, pixels.density())?,
        shape: Shape::Outline(region.outline()),
    }))
}

fn stroke(
    ctx: &Moment<'_>,
    stroke: Element<'_, '_>,
    geometry: &Geometry<'_, '_>,
    pixels: &PixelGrid,
) -> Result<Option<Drawing>> {
    let bounds = geometry.paint_bounds;
    let mark = geometry::stroke_mark(ctx, stroke, geometry, Some(pixels.pixel()))
        .with_context(|| ncf::location(ctx.file.doc.path(), stroke))?;
    let mark = match mark {
        geometry::Mark::Region(region) => return fill(ctx, stroke, &region, bounds, pixels),
        geometry::Mark::Tone(mark) => mark,
    };
    if mark.footprint.path.is_empty() {
        return Ok(None);
    }
    let inks = paint::inks(ctx, stroke, bounds, pixels.density())?;
    let brush = child(stroke, "brush").unwrap_or(stroke);
    mark.check_copies(&pixels.matrix(), pixels.visible())
        .map_err(|error| ctx.error(brush, error))?;
    Ok(Some(Drawing {
        shape: Shape::Mark(mark.mark),
        inks,
    }))
}

/// What a placed film or scene shows at a moment of its own.
fn placed(
    ctx: &Moment<'_>,
    node: Element<'_, '_>,
    href: &str,
    source: &ExactTime,
    pixels: &PixelGrid,
) -> Result<Option<Kind>> {
    let kept = ctx.kept.expect("describing keeps a decoder");
    let Some(file) = ctx.file.references.get(href) else {
        let footage = ctx
            .file
            .media
            .get(href)
            .with_context(|| ctx.error(node, "missing prepared sequence source"))?;
        let frame = footage.sample(&mut kept.footage.borrow_mut(), source)?;
        return Ok(frame.map(Kind::Footage));
    };
    let viewport = file.viewport.unwrap_or(ctx.viewport);
    let scene = Placed {
        file,
        fonts: ctx.fonts,
        time: source,
        viewport,
        inputs: ctx.inputs,
        saved: ncf::motion::Sample::saved_inputs(node),
        pose: ctx.pose,
        kept,
    };
    let everything = 0..usize::MAX;
    // Planes are always painted by themselves.
    if file.spatial || !file.reads_backdrop {
        let scene = scene.describe(everything, pixels.clone())?;
        return Ok(Some(Kind::Scene(Arc::new(scene))));
    }
    // What softens the picture below it reads only the scene it is in.
    let edges = view_rect(viewport)?;
    let units = pixels.units();
    let size = std::array::from_fn(|axis| {
        (viewport[axis] * f64::from(units[axis]))
            .ceil()
            .clamp(1., f64::from(MAX_SURFACE_DIMENSION)) as u32
    });
    let scale = [
        size[0] as f32 / edges.width(),
        size[1] as f32 / edges.height(),
    ];
    let scene = scene.describe(everything, PixelGrid::new(size, scale))?;
    Ok(Some(Kind::Picture(Arc::new(Picture {
        size,
        scale,
        scene,
    }))))
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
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
                crate::render::ncf::PickArea::Point(skia_safe::Point::new(6., 2.)),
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
            assert!(!geometry.region.path.is_empty());
            assert_eq!(geometry.fills.len(), 1);
            assert_eq!(
                geometry.fills[0].0.path.generation_id(),
                geometry.region.path.generation_id()
            );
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
