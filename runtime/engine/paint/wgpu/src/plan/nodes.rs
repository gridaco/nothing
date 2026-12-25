//! A picture as one flat list, with all that a decision about painting needs.
//!
//! What would take too much room is painted on a smaller image. For each size
//! that takes, the list is made once more.
mod list;
mod measure;
mod nudged;

use super::study::{Study, Subject, Things};
use crate::{
    cut::{Cuts, Shape},
    end::End,
    lens::Sight,
    pixels::{Area, Block, ToPixels},
};
use measure::measured;
use nothing_picture::{
    Bent, Blend, Bounds, BoxShadow, Clip, Effect, Ink, Mark, Mesh, Pixels, Reading, Scene,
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
/// the merged one inside the other. A scene whose camera changes its image
/// stands in one as well.
pub(crate) struct Together<'a> {
    pub(crate) glass: Option<Glass>,
    /// How it is laid on what is below, all at once. `None` if each thing in it
    /// is laid there by itself.
    pub(crate) blend: Option<Blend>,
    /// What changes its image before that. None of them if all are idle.
    pub(crate) effects: &'a [Effect],
    /// What they change.
    pub(crate) things: Things<'a>,
    /// Where it can be seen in the whole picture, and not only through a window.
    pub(crate) shows: Area,
    /// Whether it stands on a plane. Several pixels fall together on one of the
    /// picture there.
    pub(crate) on_part: bool,
    /// Where the image that it stands on ends. `None` if glass can see
    /// everything on that.
    pub(crate) end: Option<End>,
    pub(crate) clip: Option<&'a Clip>,
    pub(crate) mask: Option<Limit<'a>>,
    pub(crate) opacity: f32,
}

/// Softens what is below.
pub(crate) struct Glass {
    pub(crate) sigma: f32,
    pub(crate) within: Option<Shape>,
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
    /// The edges of the scene in it, whose camera changes its image. Past them
    /// the outermost colors of that go on.
    Frame(&'a Scene),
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

/// Everything in a picture or a study that can be seen through a window.
pub(crate) struct Nodes<'p> {
    pub(super) subject: Subject<'p>,
    sizes: Vec<OnceCell<Vec<Node<'p>>>>,
    /// For the number of each group.
    nudged: Vec<nudged::Ways<'p>>,
}

/// The nodes for images of one size: all of them, or those of a group that is
/// painted once more. A node always has the same number.
#[derive(Clone, Copy)]
pub(crate) struct List<'a> {
    /// How often the picture is halved for it, across and down.
    pub(crate) halved: [u32; 2],
    /// How far everything is moved on it. What is halved never is.
    pub(crate) nudge: Nudge,
    /// The number of the first node.
    first: usize,
    nodes: &'a [Node<'a>],
}

impl<'a> List<'a> {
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
    pub(crate) fn new(subject: Subject<'p>, window: Block, cuts: &mut Cuts) -> Self {
        let nodes = list::listed(&subject, window, cuts);
        cuts.finish();
        let rows = HALVINGS as usize + 1;
        let mut sizes: Vec<_> = (0..rows * rows).map(|_| OnceCell::new()).collect();
        let nudged = nodes.iter().map(|_| OnceCell::new()).collect();
        sizes[0] = OnceCell::from(measured(nodes, 0));
        Self {
            subject,
            sizes,
            nudged,
        }
    }

    pub(crate) fn whole(&self) -> List<'_> {
        self.halved([0; 2])
    }

    /// For images that are halved so often.
    pub(crate) fn halved(&self, times: [u32; 2]) -> List<'_> {
        let halved = times.map(|times| times.min(HALVINGS));
        let [across, down] = halved.map(|times| times as usize);
        let nodes = self.sizes[down * (HALVINGS as usize + 1) + across].get_or_init(|| {
            let whole = self.sizes[0].get().into_iter().flatten();
            let change = Change::Halved(halved);
            measured(whole.map(|node| node.changed(change)).collect(), 0)
        });
        List {
            halved,
            nudge: Nudge::default(),
            first: 0,
            nodes,
        }
    }

    /// A block of what a look reads, on images like these. It is the last one of
    /// so many steps of a group.
    pub(super) fn study(
        &self,
        list: List<'_>,
        (group, steps): (usize, usize),
        block: Block,
    ) -> Study<'p> {
        let whole = self.sizes[0].get().map_or(&[][..], |nodes| nodes);
        let here = list.node(group);
        let (What::Together(whole), What::Together(about)) = (&whole[group].what, &here.what)
        else {
            unreachable!("only groups have steps");
        };
        Study {
            things: whole.things.clone(),
            steps: &whole.effects[..steps],
            place: here.place,
            around: about.end,
            block,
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
                }),
                mask: group.mask.as_ref().map(|mask| match mask {
                    Limit::Outline(shape, at) => Limit::Outline(shape.clone(), to.after(at)),
                    Limit::Silhouette(mesh) => Limit::Silhouette(mesh),
                    Limit::Frame(scene) => Limit::Frame(scene),
                    Limit::Painted(reading) => Limit::Painted(*reading),
                }),
                things: group.things.clone(),
                shows: to.area_of(&group.shows),
                end: group.end.map(|end| end.on(&to)),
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

    /// The scene in it, if its camera changes its image, and where that ends.
    pub(crate) fn frame(&self) -> Option<(&'a Scene, End)> {
        let What::Together(group) = &self.what else {
            return None;
        };
        let Some(Limit::Frame(scene)) = group.mask else {
            return None;
        };
        Some((scene, End::of(scene, self.place)))
    }
}

impl End {
    /// Of a scene that stands at this place.
    pub(super) fn of(scene: &Scene, place: ToPixels) -> Self {
        Self {
            place,
            area: ToPixels::scaled([1.; 2]).area(&edges(scene)),
            whole: true,
        }
    }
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

/// The pixels that a shape at some place fills. `None` if it cuts some of them
/// into parts.
pub(crate) fn filled(shape: &Shape, place: &ToPixels) -> Option<Block> {
    let shape = cut(shape);
    if !place.is_upright() || !shape.is_box() {
        return None;
    }
    place.area(&shape.bounds).filled()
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
            Self::Frame(scene) => Some(place.area(&edges(scene))),
            Self::Painted(_) => None,
        }
    }
}

#[cfg(test)]
mod tests;
