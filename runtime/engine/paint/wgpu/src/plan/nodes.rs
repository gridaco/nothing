//! A picture as one flat list, with all that a decision about painting needs.
//!
//! What would take too much room is painted on a smaller image. For each size
//! that takes, the list is made once more.
mod nudged;

use crate::{
    cut::{Cuts, Shape, rough},
    lens::Sight,
    mark::ends_itself,
    pixels::{Area, Block, Growth, ToPixels},
    soften,
};
use nothing_picture::{
    Bent, Blend, Bounds, BoxShadow, Clip, Content, Effect, Group, Ink, Iter, Kind, Mark, Mask,
    Merged, Mesh, Picture, Pixels, Plane, Reading, Scene, Shape as Drawn, Shared,
};
pub(crate) use nudged::Nudge;
use std::{cell::OnceCell, ops::Range};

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

impl End {
    /// Where it is in pixels.
    pub(crate) fn there(&self) -> Area {
        self.place.area_of(&self.area)
    }

    fn changed(&self, change: Change) -> Self {
        let place = change.to_pixels().after(&self.place);
        Self { place, ..*self }
    }
}

/// What makes an image different from the whole picture.
#[derive(Clone, Copy)]
enum Change {
    /// So often, across and down.
    Halved([u32; 2]),
    /// To the right and down, in pixels.
    Moved([f64; 2]),
}

impl Change {
    /// From the pixels of the picture to its own.
    fn to_pixels(self) -> ToPixels {
        match self {
            Self::Halved(times) => ToPixels::halving(times),
            Self::Moved(by) => ToPixels::scaled([1.; 2]).moved(by),
        }
    }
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

/// So often a picture can be halved for an image.
pub(super) const HALVINGS: u32 = 15;

/// Everything in a picture that can be seen through a window.
pub(crate) struct Nodes<'p> {
    sizes: Vec<OnceCell<Vec<Node<'p>>>>,
    /// For the number of each group.
    nudged: Vec<nudged::Ways<'p>>,
}

/// The nodes for images of one size: all of them, or those of a group that is
/// painted once more. A node always has the same number.
#[derive(Clone, Copy)]
pub(crate) struct Size<'a> {
    /// How often the picture is halved for it, across and down.
    pub(crate) halved: [u32; 2],
    /// How far everything is moved on it. What is halved never is.
    pub(crate) nudge: Nudge,
    /// The number of the first node.
    first: usize,
    nodes: &'a [Node<'a>],
}

impl<'a> Size<'a> {
    pub(crate) fn node(&self, number: usize) -> &'a Node<'a> {
        &self.nodes[number - self.first]
    }

    /// The number after the last one.
    pub(crate) fn end(&self) -> usize {
        self.first + self.nodes.len()
    }

    /// Whether the same things stand on the same pixels.
    pub(crate) fn is_like(&self, other: &Self) -> bool {
        (self.halved, self.nudge) == (other.halved, other.nudge)
    }
}

impl<'p> Nodes<'p> {
    pub(crate) fn new(picture: &'p Picture, window: &Block, cuts: &mut Cuts) -> Self {
        let place = ToPixels::scaled(picture.scale.map(f64::from));
        let mut list = List {
            nodes: Vec::new(),
            steps: Vec::new(),
            cuts,
        };
        let picture_itself = Around {
            place,
            seen: window.area(),
            end: None,
            on_part: false,
        };
        list.open(&picture.scene, picture_itself);
        list.finish();
        let nodes = list.nodes;
        cuts.finish();
        let rows = HALVINGS as usize + 1;
        let mut sizes: Vec<_> = (0..rows * rows).map(|_| OnceCell::new()).collect();
        let nudged = nodes.iter().map(|_| OnceCell::new()).collect();
        sizes[0] = OnceCell::from(measured(nodes, 0));
        Self { sizes, nudged }
    }

    pub(crate) fn whole(&self) -> Size<'_> {
        self.halved([0; 2])
    }

    /// For images that are halved so often.
    pub(crate) fn halved(&self, times: [u32; 2]) -> Size<'_> {
        let halved = times.map(|times| times.min(HALVINGS));
        let [across, down] = halved.map(|times| times as usize);
        let nodes = self.sizes[down * (HALVINGS as usize + 1) + across].get_or_init(|| {
            let whole = self.sizes[0].get().into_iter().flatten();
            let change = Change::Halved(halved);
            measured(whole.map(|node| node.changed(change)).collect(), 0)
        });
        Size {
            halved,
            nudge: Nudge::default(),
            first: 0,
            nodes,
        }
    }
}

impl<'a> Node<'a> {
    /// It isn't measured yet.
    fn new(what: What<'a>, place: ToPixels, seen: Area, inside: Range<usize>) -> Self {
        Self {
            what,
            place,
            seen,
            mask: inside.start,
            next: inside.end,
            inside: Area::NOTHING,
            softened: Area::NOTHING,
            area: Area::NOTHING,
            mixes: false,
            own: false,
            once: true,
        }
    }

    /// The same on another image. It has to be measured again.
    fn changed(&self, change: Change) -> Self {
        let to = change.to_pixels();
        let what = match &self.what {
            What::Shape { shape, inks, mark } => What::Shape {
                shape: shape.clone(),
                inks,
                mark: *mark,
            },
            What::BoxShadow {
                shadow,
                edge,
                caster,
            } => What::BoxShadow {
                shadow,
                edge: edge.clone(),
                caster: caster.clone(),
            },
            What::Footage(frame) => What::Footage(frame),
            What::Bent(bent) => What::Bent(bent),
            What::Together(group) => What::Together(Together {
                glass: group.glass.as_ref().map(|glass| Glass {
                    sigma: glass.sigma,
                    within: glass.within.clone(),
                    end: glass.end.map(|end| end.changed(change)),
                }),
                mask: group.mask.as_ref().map(|mask| match mask {
                    Limit::Outline(shape, at) => Limit::Outline(shape.clone(), to.after(at)),
                    Limit::Silhouette(mesh) => Limit::Silhouette(mesh),
                    Limit::Painted(reading) => Limit::Painted(*reading),
                }),
                ..*group
            }),
            What::Scene(scene) => What::Scene(scene),
            What::Space(scene, sight) => What::Space(
                scene,
                match change {
                    Change::Halved(times) => sight.halved(times),
                    Change::Moved(by) => sight.moved(by),
                },
            ),
            What::Part => What::Part,
        };
        let (place, seen) = (to.after(&self.place), to.area_of(&self.seen));
        Self::new(what, place, seen, self.mask..self.next)
    }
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
    /// Whether all of this stands on a plane.
    on_part: bool,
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
        self.nodes.push(Node::new(what, place, seen, next..next));
    }

    fn add(&mut self, thing: nothing_picture::Standing<'a>, around: Around) {
        let place = around.place.stand(&thing.item.place);
        let seen = around.seen;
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
                    shape: self.cuts.want(outline, &place, &seen),
                    inks: &drawing.inks,
                    mark,
                }
            }
            Kind::BoxShadow(shadow) => {
                let looks = seen.grown(soften::reads(&Effect::DropShadow(shadow.shadow), &place));
                What::BoxShadow {
                    shadow,
                    edge: self.cuts.want(&shadow.edge, &place, &seen),
                    caster: (shadow.caster.as_ref())
                        .map(|caster| self.cuts.want(&Shared::new(caster.clone()), &place, &looks)),
                }
            }
            Kind::Footage(frame) => What::Footage(frame),
            Kind::Bent(bent) => What::Bent(bent),
            Kind::Group(group) => {
                return self.group(group, thing.inside, thing.mask, place, around);
            }
            Kind::Scene(scene) => return self.open(scene, Around { place, ..around }),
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
                .map(|outline| self.cuts.want(outline, &place, &around.seen)),
            end: around.end,
        });
        let limit = group.mask.as_ref().map(|mask| match mask {
            Mask::Outline { place: at, outline } => {
                let at = place.stand(at);
                Limit::Outline(self.cuts.want(outline, &at, &around.seen), at)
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
        let around = Around {
            place,
            seen,
            end,
            ..around
        };
        self.steps.push(Step::Things(inside, around));
    }

    /// List a scene that stands at the place around it.
    fn open(&mut self, scene: &'a Scene, around: Around) {
        let Around { place, seen, .. } = around;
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
                    ..around
                };
                self.steps.push(Step::Things(items.iter(), around));
            }
            Content::Space(space) => {
                let stands = (place, around.on_part);
                let Some(sight) = Sight::new(space, scene.extent, stands, visible) else {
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
            let around = Around {
                place,
                seen,
                end: None,
                on_part: true,
            };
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

/// The triangles of a shape. [`Nodes::new`] cuts all of them.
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

/// Find out what each node covers. `first` is the number of the first one.
fn measured(mut nodes: Vec<Node<'_>>, first: usize) -> Vec<Node<'_>> {
    for at in (0..nodes.len()).rev() {
        measure(&mut nodes, first, at);
    }
    nodes
}

/// Find out what a node covers. What stands in it knows already.
fn measure(nodes: &mut [Node<'_>], first: usize, at: usize) {
    let [mask, next] = [nodes[at].mask, nodes[at].next].map(|number| number - first);
    let inside = gather(nodes, first, at + 1..mask);
    let mask = gather(nodes, first, mask..next).area;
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

fn gather(nodes: &[Node<'_>], first: usize, range: Range<usize>) -> Gathered {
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
        at = node.next - first;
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
