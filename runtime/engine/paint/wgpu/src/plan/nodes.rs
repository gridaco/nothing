//! A picture as one flat list, with all that a decision about painting needs.
//!
//! What would take too much room is painted on a smaller image. For each size
//! that takes, the list is made once more.
mod list;
mod measure;
mod nudged;

use crate::{
    cut::{Cuts, Shape},
    lens::Sight,
    pixels::{Area, Block, ToPixels},
    soften,
};
use measure::measured;
use nothing_picture::{
    Bent, Blend, Bounds, BoxShadow, Clip, Effect, Ink, Mark, Merged, Mesh, Picture, Pixels,
    Reading, Scene,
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

    /// Whether every row and every column of pixels goes on in one color past
    /// it.
    pub(crate) fn goes_on_evenly(&self) -> bool {
        self.place.is_upright()
    }

    /// How often it can be halved, so that its outermost pixels still show the
    /// colors of its edges.
    pub(super) fn halvings(&self) -> u32 {
        let thickness = self.place.thickness(&self.area);
        let times = (thickness / ENOUGH).log2();
        times.clamp(0., HALVINGS.into()) as u32
    }

    /// How wide a blur of it can be, in pixels. One that is so much wider than
    /// the end is thick shows hardly anything but the colors past it, so still
    /// wider ones look the same.
    pub(crate) fn widest(&self) -> f64 {
        const TIMES: f64 = 48.;
        let thickness = self.place.thickness(&self.area);
        thickness.max(2. * ENOUGH) * TIMES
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

/// An end that is at least so many pixels thick shows the colors of its edges.
const ENOUGH: f64 = 10.;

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
        let nodes = list::listed(picture, window, cuts);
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
    let Area { min, max } = place.area(&shape.bounds);
    let whole = Area {
        min: min.map(f64::round),
        max: max.map(f64::round),
    };
    // The device rounds corners to a 256th of a pixel.
    let near =
        |[at, whole]: [[f64; 2]; 2]| (0..2).all(|axis| (at[axis] - whole[axis]).abs() < 1. / 512.);
    (near([min, whole.min]) && near([max, whole.max])).then(|| Block::around(whole))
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

#[cfg(test)]
mod tests;
