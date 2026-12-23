//! A picture as one flat list, with all that a decision about painting needs.
use crate::{
    cut::{Cuts, Shape},
    lens::Sight,
    mark::ends_itself,
    pixels::{Area, Block, Growth, ToPixels},
    soften,
};
use nothing_picture::{
    Bent, Blend, Bounds, BoxShadow, Clip, Content, Effect, Group, Ink, Iter, Kind, Mark, Mask,
    Merged, Mesh, Outline, Picture, Pixels, Plane, Reading, Scene, Shape as Drawn, Shared,
};

/// What a node paints.
pub(crate) enum What<'a> {
    Shape {
        shape: Shape,
        inks: &'a [Ink],
        /// How strong the ink is at each point, if a brush laid it.
        mark: Option<&'a Mark>,
    },
    BoxShadow {
        shadow: &'a BoxShadow,
        edge: Shape,
        caster: Option<Shape>,
    },
    Footage(&'a Pixels),
    Bent(&'a Bent),
    Together(Together<'a>),
    Scene(&'a Scene),
    /// A scene whose planes stand in space. Each part of a plane that can be
    /// seen follows.
    Space(&'a Scene, Sight<'a>),
    /// It counts its own pixels.
    Part,
}

/// A group. One that softens what is below and is merged too takes two nodes,
/// the merged one inside the other.
pub(crate) struct Together<'a> {
    pub(crate) glass: Option<Glass>,
    pub(crate) merged: Option<&'a Merged>,
    pub(crate) clip: Option<&'a Clip>,
    pub(crate) mask: Option<Limit<'a>>,
    pub(crate) opacity: f32,
}

impl<'a> Together<'a> {
    /// What changes the image of a merged group.
    pub(crate) fn effects(&self) -> &'a [Effect] {
        (self.merged).map_or(&[], |merged| soften::busy(&merged.effects))
    }
}

/// Softens what is below.
pub(crate) struct Glass {
    pub(crate) sigma: f32,
    pub(crate) within: Option<Shape>,
    /// `None` if there is nothing that it can't see.
    pub(crate) end: Option<End>,
}

/// Where the image that glass looks at ends. Its outermost colors go on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct End {
    /// From the units of the scene to pixels.
    pub(crate) place: ToPixels,
    /// In the units of the scene.
    pub(crate) area: Area,
}

/// A mask.
pub(crate) enum Limit<'a> {
    Outline(Shape, ToPixels),
    Silhouette(&'a Mesh),
    /// What paints it follows what stands in the group.
    Painted(Reading),
}

/// One thing of a picture. What stands in a group follows it, and then what
/// paints its mask.
pub(crate) struct Node<'a> {
    pub(crate) what: What<'a>,
    /// From its units to pixels. The ones of a scene are those of its edges.
    pub(crate) place: ToPixels,
    /// What it does outside of this shows nowhere, and nothing reads it.
    pub(crate) seen: Area,
    /// The first node that paints its mask.
    pub(crate) mask: usize,
    /// The first node after it and all that stands in it.
    pub(crate) next: usize,
    /// Where something in it paints, before any effect.
    pub(crate) inside: Area,
    /// Where it softens what is below.
    pub(crate) softened: Area,
    /// Where anything of it shows.
    pub(crate) area: Area,
    /// Whether it depends on what is below, more than by covering it.
    pub(crate) mixes: bool,
    /// Whether what stands in it needs an image of its own before it is laid
    /// on what is below.
    pub(crate) own: bool,
    /// Whether it touches no point twice.
    pub(crate) once: bool,
}

/// List everything in a picture that can be seen through a window.
pub(crate) fn nodes<'a>(picture: &'a Picture, window: &Block, cuts: &mut Cuts) -> Vec<Node<'a>> {
    let place = ToPixels::scaled(picture.scale.map(f64::from));
    let mut list = List {
        nodes: Vec::new(),
        steps: Vec::new(),
        cuts,
    };
    list.open(&picture.scene, place, window.area());
    list.finish();
    let mut nodes = list.nodes;
    cuts.finish();
    for at in (0..nodes.len()).rev() {
        measure(&mut nodes, at);
    }
    nodes
}

/// Scenes nest thousands of groups, so what is still to do waits on the heap.
struct List<'a, 'c> {
    nodes: Vec<Node<'a>>,
    steps: Vec<Step<'a>>,
    cuts: &'c mut Cuts,
}

enum Step<'a> {
    Things(Iter<'a>, Around),
    /// What can be seen of a plane, on an image at this place.
    Part(&'a Plane, ToPixels, Area),
    /// Everything that stands in a node is listed, its mask is next.
    Mask(usize),
    /// Its mask is listed too.
    End(usize),
}

/// What holds a thing.
#[derive(Clone, Copy)]
struct Around {
    place: ToPixels,
    seen: Area,
    end: Option<End>,
}

impl<'a> List<'a, '_> {
    fn finish(&mut self) {
        while let Some(step) = self.steps.pop() {
            match step {
                Step::Things(mut things, around) => {
                    if let Some(thing) = things.next() {
                        self.steps.push(Step::Things(things, around));
                        self.add(thing, around);
                    }
                }
                Step::Part(plane, place, seen) => self.part(plane, place, seen),
                Step::Mask(at) => self.nodes[at].mask = self.nodes.len(),
                Step::End(at) => self.nodes[at].next = self.nodes.len(),
            }
        }
    }

    fn push(&mut self, what: What<'a>, place: ToPixels, seen: Area) {
        let next = self.nodes.len() + 1;
        self.nodes.push(Node {
            what,
            place,
            seen,
            mask: next,
            next,
            inside: Area::NOTHING,
            softened: Area::NOTHING,
            area: Area::NOTHING,
            mixes: false,
            own: false,
            once: true,
        });
    }

    fn add(&mut self, thing: nothing_picture::Standing<'a>, around: Around) {
        let place = around.place.stand(&thing.item.place);
        let seen = around.seen;
        let mut cut = |outline: &Shared<Outline>| self.cuts.want(outline, place.stretch());
        let what = match &thing.item.kind {
            Kind::Drawing(drawing) => {
                let (outline, mark) = match &drawing.shape {
                    Drawn::Outline(outline) => (outline, None),
                    Drawn::Mark(mark) => (&mark.footprint, Some(mark)),
                };
                if place.area(&rough(outline)).within(seen).is_empty() {
                    return;
                }
                What::Shape {
                    shape: cut(outline),
                    inks: &drawing.inks,
                    mark,
                }
            }
            Kind::BoxShadow(shadow) => What::BoxShadow {
                shadow,
                edge: cut(&shadow.edge),
                caster: shadow
                    .caster
                    .as_ref()
                    .map(|caster| cut(&Shared::new(caster.clone()))),
            },
            Kind::Footage(frame) => What::Footage(frame),
            Kind::Bent(bent) => What::Bent(bent),
            Kind::Group(group) => {
                return self.group(group, thing.inside, thing.mask, place, around);
            }
            Kind::Scene(scene) => return self.open(scene, place, seen),
        };
        self.push(what, place, seen);
    }

    fn group(
        &mut self,
        group: &'a Group,
        inside: Iter<'a>,
        mask: Iter<'a>,
        place: ToPixels,
        around: Around,
    ) {
        if group.opacity <= 0. {
            return;
        }
        let glass = group.behind.as_ref().map(|behind| Glass {
            sigma: behind.sigma,
            within: (behind.within.as_ref())
                .map(|outline| self.cuts.want(outline, place.stretch())),
            end: around.end,
        });
        let limit = group.mask.as_ref().map(|mask| match mask {
            Mask::Outline { place: at, outline } => {
                let at = place.stand(at);
                Limit::Outline(self.cuts.want(outline, at.stretch()), at)
            }
            Mask::Silhouette(mesh) => Limit::Silhouette(mesh),
            Mask::Painted { reading, .. } => Limit::Painted(*reading),
        });
        let at = self.nodes.len();
        let two = glass.is_some() && group.merged.is_some();
        let together = Together {
            glass,
            merged: group.merged.as_ref().filter(|_| !two),
            clip: group.clip.as_ref(),
            mask: limit,
            opacity: group.opacity,
        };
        self.push(What::Together(together), place, around.seen);
        self.steps.push(Step::End(at));
        self.steps
            .push(Step::Things(mask, Around { place, ..around }));
        self.steps.push(Step::Mask(at));
        if two {
            let merged = Together {
                glass: None,
                merged: group.merged.as_ref(),
                clip: None,
                mask: None,
                opacity: 1.,
            };
            self.push(What::Together(merged), place, around.seen);
            self.steps.push(Step::End(at + 1));
            self.steps.push(Step::Mask(at + 1));
        }
        let effects = group.merged.iter().flat_map(|merged| &merged.effects);
        // The scene's units tell where its image ends, also when it is turned.
        let (mut seen, mut end) = (around.seen, around.end);
        let from_scene = end.and_then(|end| Some(end.place.back()?.after(&place)));
        for effect in effects {
            seen = seen.grown(soften::reads(effect, &place));
            if let (Some(from_scene), Some(end)) = (&from_scene, &mut end) {
                end.area = end.area.grown(soften::may_read(effect, from_scene));
            }
        }
        self.steps
            .push(Step::Things(inside, Around { place, seen, end }));
    }

    fn open(&mut self, scene: &'a Scene, place: ToPixels, seen: Area) {
        let edges = edges(scene);
        let ground = place.area(&edges);
        let mut visible = seen.within(ground);
        if visible.is_empty() {
            return;
        }
        if let Content::Flat { view, items } = &scene.content
            && !seen.holds(&ground)
        {
            // Glass near the edge of what is seen shows what stands beyond.
            let reach = glass_reach(items.iter(), place.stand(view));
            visible = visible.grown(reach).within(ground);
        }
        let at = self.nodes.len();
        match &scene.content {
            Content::Flat { view, items } => {
                self.push(What::Scene(scene), place, visible);
                self.hold(at);
                let around = Around {
                    place: place.stand(view),
                    seen: visible,
                    end: Some(End {
                        place,
                        area: ToPixels::scaled([1.; 2]).area(&edges),
                    }),
                };
                self.steps.push(Step::Things(items.iter(), around));
            }
            Content::Space(space) => {
                let Some(sight) = Sight::new(space, scene.extent, place, visible) else {
                    return;
                };
                let parts = sight.parts.iter().rev();
                let parts = parts
                    .map(|part| Step::Part(&space.planes[part.plane], part.place, part.seen))
                    .collect::<Vec<_>>();
                self.push(What::Space(scene, sight), place, visible);
                self.hold(at);
                self.steps.extend(parts);
            }
        }
    }

    /// Whatever is listed next stands in a node, and nothing paints a mask for
    /// it.
    fn hold(&mut self, at: usize) {
        self.steps.push(Step::End(at));
        self.steps.push(Step::Mask(at));
    }

    fn part(&mut self, plane: &'a Plane, place: ToPixels, seen: Area) {
        // Glass near the edge of what is seen shows what stands beyond.
        let seen = seen.grown(glass_reach(plane.items.iter(), place));
        let at = self.nodes.len();
        self.push(What::Part, place, seen);
        self.hold(at);
        if !seen.is_empty() {
            let end = None;
            let around = Around { place, seen, end };
            self.steps.push(Step::Things(plane.items.iter(), around));
        }
    }
}

/// How far all glass in a scene looks, added up, because glass can show other
/// glass.
fn glass_reach(items: Iter<'_>, place: ToPixels) -> Growth {
    let mut reach = Growth::default();
    let mut lists = vec![(items, place)];
    while let Some((mut things, holder)) = lists.pop() {
        let Some(thing) = things.next() else {
            continue;
        };
        lists.push((things, holder));
        if let Kind::Group(group) = &thing.item.kind {
            let place = holder.stand(&thing.item.place);
            if let Some(behind) = &group.behind {
                reach = reach.then(soften::Spread::new(behind.sigma, &place).reach());
            }
            lists.push((thing.inside, place));
            lists.push((thing.mask, place));
        }
    }
    reach
}

/// The edges of a scene, in its units.
pub(crate) fn edges(scene: &Scene) -> Bounds {
    Bounds {
        min: [0.; 2],
        max: scene.extent.map(|side| side as f32),
    }
}

/// The edges of an image, in its pixels.
pub(crate) fn frame(pixels: &Pixels) -> Bounds {
    Bounds {
        min: [0.; 2],
        max: pixels.size().map(|side| side as f32),
    }
}

/// A box around an outline. Its curves can stay well inside.
fn rough(outline: &Outline) -> Bounds {
    match outline {
        Outline::Ellipse(bounds) | Outline::Box { bounds, .. } => *bounds,
        Outline::Trace(trace) => {
            let edge = |pick: fn(f32, f32) -> f32, from: f32| {
                let points = trace.points().iter();
                points.fold([from; 2], |edge, at| {
                    [pick(edge[0], at[0]), pick(edge[1], at[1])]
                })
            };
            Bounds {
                min: edge(f32::min, f32::INFINITY),
                max: edge(f32::max, f32::NEG_INFINITY),
            }
        }
    }
}

/// The triangles of a shape. [`nodes`] cuts all of them.
pub(crate) fn cut(shape: &Shape) -> &crate::cut::Cut {
    shape.get().expect("every shape of a picture is cut")
}

/// Whether a shape at some place is a box that cuts no pixel into parts.
pub(crate) fn fills_pixels(shape: &Shape, place: &ToPixels) -> bool {
    let shape = cut(shape);
    let area = place.area(&shape.bounds);
    let mut sides = area.min.into_iter().chain(area.max);
    // The device rounds corners to a 256th of a pixel.
    place.is_upright() && shape.is_box() && sides.all(|at| (at - at.round()).abs() < 1. / 512.)
}

/// Whether several inks have to be piled before the shape cuts them.
pub(crate) fn piles(inks: &[Ink], mark: Option<&Mark>) -> bool {
    inks.len() > 1 && (mark.is_some() || inks.iter().any(|ink| ink.blend != Blend::Normal))
}

impl Limit<'_> {
    /// Where a mask can let something show, if that is known without painting
    /// it.
    pub(crate) fn area(&self, place: &ToPixels) -> Option<Area> {
        match self {
            Self::Outline(shape, at) => Some(at.area(&cut(shape).bounds)),
            Self::Silhouette(mesh) => Some(place.area(&mesh.bounds())),
            Self::Painted(_) => None,
        }
    }
}

/// Find out what a node covers. What stands in it knows already.
fn measure(nodes: &mut [Node<'_>], at: usize) {
    let inside = gather(nodes, at + 1..nodes[at].mask);
    let mask = gather(nodes, nodes[at].mask..nodes[at].next).area;
    let node = &nodes[at];
    let place = &node.place;
    let on = |shape: &Shape| place.area(&cut(shape).bounds);
    let (mut mixes, mut own, mut once) = (false, false, true);
    let mut softened = Area::NOTHING;
    let area = match &node.what {
        What::Shape { shape, inks, mark } => {
            mixes = inks.first().is_some_and(|ink| ink.blend != Blend::Normal);
            once = inks.len() < 2 || piles(inks, *mark);
            match mark {
                // What is there already has soft edges.
                Some(mark) if ends_itself(mark) => Block::around(on(shape)).area(),
                _ => on(shape),
            }
        }
        What::BoxShadow {
            shadow,
            edge,
            caster,
        } => match caster {
            _ if shadow.inset => on(edge),
            Some(caster) => soften::cast(on(caster), &shadow.shadow, place),
            None => Area::NOTHING,
        },
        What::Footage(frame) => place.area(&self::frame(frame)),
        What::Bent(bent) => place.area(&bent.mesh.bounds()),
        What::Together(group) => {
            let mut painted = inside.area;
            let glass = group.glass.is_some();
            if let Some(glass) = &group.glass {
                // Its image already shows how much of a pixel a shape covers.
                let shape = glass.within.as_ref();
                softened = shape.map_or(node.seen, |shape| Block::around(on(shape)).area());
                painted = painted.with(softened);
            }
            let effects = group.effects();
            for effect in effects {
                painted = painted.grown(soften::spreads(effect, place));
            }
            if !effects.is_empty() {
                // They leave an image of whole pixels.
                painted = Block::around(painted).area();
            }
            let soft = group.clip.is_some() || matches!(group.mask, Some(Limit::Painted(_)));
            let part = group.opacity < 1.;
            mixes = match group.merged {
                Some(merged) => merged.blend != Blend::Normal,
                None => inside.mixes || glass,
            };
            let repeats = !inside.once && effects.is_empty() || glass;
            own = soft
                || group.merged.is_some() && effects.is_empty() && inside.mixes
                || repeats && (part || group.merged.is_some() && mixes);
            once = own || !repeats;
            if let Some(clip) = group.clip.filter(|clip| !clip.inverted) {
                let bents = clip.by.iter().map(|bent| place.area(&bent.mesh.bounds()));
                painted = painted.within(bents.fold(Area::NOTHING, Area::with));
            }
            match &group.mask {
                Some(limit) => painted.within(limit.area(place).unwrap_or(mask)),
                None => painted,
            }
        }
        What::Scene(scene) => {
            let full = scene.background.is_some();
            let edges = place.area(&edges(scene));
            // Nothing lies below the outermost scene.
            own = inside.mixes && at > 0;
            once = own || inside.area.is_empty() || !full && inside.once;
            if full {
                edges
            } else {
                inside.area.within(edges)
            }
        }
        What::Space(scene, _) if scene.background.is_none() && inside.area.is_empty() => {
            Area::NOTHING
        }
        What::Space(scene, _) => place.area(&edges(scene)),
        What::Part => inside.area,
    };
    let node = &mut nodes[at];
    node.inside = inside.area;
    node.area = area.within(node.seen);
    node.softened = softened.within(node.area);
    let shows = !node.area.is_empty();
    node.mixes = mixes && shows;
    node.own = own && shows;
    node.once = once || !shows;
}

/// What some nodes do together.
struct Gathered {
    area: Area,
    mixes: bool,
    once: bool,
}

fn gather(nodes: &[Node<'_>], range: std::ops::Range<usize>) -> Gathered {
    // More than these are hardly ever apart, and it takes long to find out.
    const COMPARED: usize = 64;
    let mut apart: Vec<Area> = Vec::new();
    let mut all = Gathered {
        area: Area::NOTHING,
        mixes: false,
        once: true,
    };
    let mut at = range.start;
    while at < range.end {
        let node = &nodes[at];
        at = node.next;
        if node.area.is_empty() {
            continue;
        }
        all.area = all.area.with(node.area);
        all.mixes |= node.mixes;
        all.once = all.once
            && node.once
            && apart.len() < COMPARED
            && (apart.iter()).all(|other| other.within(node.area).is_empty());
        if all.once {
            apart.push(node.area);
        }
    }
    all
}

#[cfg(test)]
mod tests;
