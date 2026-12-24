//! What a picture takes to paint: which images, and what goes on each of them
//! in which order.
//!
//! An [`Image`] keeps the samples of every pass apart until the end, so what
//! is laid on it later meets the very same edges. A [`Still`] is an image that
//! is finished over all passes before something else reads it. Effects need
//! that, because they read many pixels at once.
//!
//! Where nobody can tell single pixels apart, a quarter of the passes is
//! enough. And what would take too much room is painted smaller, if a blur is
//! so wide that it hides that.
pub(crate) mod batch;
mod images;
pub(crate) mod layout;
pub(crate) mod nodes;
pub(crate) mod order;
mod sources;
mod stills;

use crate::{
    cut::Shape,
    lens::{Part, Sight},
    pixels::{Area, Block, ToPixels},
    sheet::LONGEST,
    soften::Softening,
};
use nodes::{End, HALVINGS, Nodes};
use nothing_picture::{Blend, Bounds, Color, Gradient, Mark, Mesh, Pixels, Reading, Shadow};

/// What a picture takes to paint. The numbers in it count from the start of
/// these lists.
#[derive(Debug, Default)]
pub(crate) struct Plan<'a> {
    pub(crate) images: Vec<Image<'a>>,
    /// The first one is the picture itself.
    pub(crate) stills: Vec<Still<'a>>,
    /// All stills in an order in which each one comes after all that it reads.
    pub(crate) order: Vec<usize>,
}

/// An image that is painted in every pass, on samples of its own. One other
/// image shows it, at one point of its steps.
#[derive(Debug)]
pub(crate) struct Image<'a> {
    pub(crate) block: Block,
    /// Whether it reads the image that shows it. That one has to be painted up
    /// to there first.
    pub(crate) looks_down: bool,
    pub(crate) steps: Vec<Step<'a>>,
}

/// An image that is finished before others read it.
#[derive(Debug)]
pub(crate) struct Still<'a> {
    pub(crate) block: Block,
    pub(crate) source: Source<'a>,
    /// Whether it holds light, and not stored colors. Only works read it then.
    pub(crate) light: bool,
    /// Whether a quarter of the passes is enough for its image, because nothing
    /// shows single pixels of it.
    pub(crate) rough: bool,
    /// What its image shows is finished in earlier rounds.
    pub(crate) round: usize,
}

/// What a still is made of. Images count from the start of [`Plan::images`],
/// and other stills from the start of [`Plan::stills`].
#[derive(Debug)]
pub(crate) enum Source<'a> {
    /// The average of an image over all passes.
    Painted(usize),
    /// Coats that lie on each other all over it. One pass is enough, because
    /// colors are read at the centers of pixels.
    Piled(usize),
    /// The planes of a scene, as a lens sees them. Each part of a plane comes
    /// with the still that shows it flat, if something stands there.
    Seen {
        background: Option<Color>,
        sight: &'a Sight<'a>,
        parts: Vec<(&'a Part, Option<usize>)>,
    },
    /// Another still, softened and moved.
    Softened {
        still: usize,
        softening: Softening,
    },
    /// A still with the shadow of another one behind it, or inside of it. Both
    /// show the same.
    Shaded {
        still: usize,
        caster: usize,
        softening: Softening,
        shadow: &'a Shadow,
        inner: bool,
    },
    /// What glass shows of a still.
    Behind {
        below: usize,
        softening: Softening,
        /// Past it the outermost colors go on.
        end: Option<End>,
        /// If the glass ends within pixels: a still that shows the same without
        /// any softening, and how much of each pixel the glass covers, see
        /// [`beneath`](crate::soften::beneath).
        edge: Option<usize>,
    },
    /// How strong the ink of a brush is.
    Tone(&'a Mark, ToPixels),
    Footage(&'a Pixels, ToPixels),
}

impl Source<'_> {
    /// The image that has to be painted for it.
    pub(crate) fn image(&self) -> Option<usize> {
        match *self {
            Self::Painted(image) | Self::Piled(image) => Some(image),
            _ => None,
        }
    }
}

#[derive(Debug)]
pub(crate) enum Step<'a> {
    Draw(Draw<'a>),
    /// Count one mask more inside of a form.
    Mask {
        form: Form<'a>,
        cut: Area,
        /// How many masks are around it.
        depth: u32,
    },
    /// Forget all masks above this depth.
    Unmask {
        cut: Area,
        depth: u32,
    },
}

#[derive(Debug)]
pub(crate) struct Draw<'a> {
    pub(crate) form: Form<'a>,
    /// Nothing shows outside of this.
    pub(crate) cut: Area,
    /// It shows where exactly so many masks are.
    pub(crate) depth: u32,
    pub(crate) coat: Coat<'a>,
    /// How much of the coat shows at each pixel.
    pub(crate) tone: Option<Tone>,
    /// How much of it shows everywhere.
    pub(crate) fade: f32,
    pub(crate) lay: Lay,
}

/// What a draw covers.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Form<'a> {
    Shape(&'a Shape, ToPixels),
    /// Where triangles overlap, the last one shows.
    Mesh(&'a Mesh, ToPixels),
    Box(Bounds, ToPixels),
    /// All that its cut leaves.
    All,
}

/// Where a draw takes its color from.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Coat<'a> {
    Color(Color),
    /// In units that stand here.
    Gradient(&'a Gradient, ToPixels),
    /// One unit to a pixel, from a corner that stands here.
    Pixels(&'a Pixels, ToPixels),
    /// Bent with the mesh that it is laid on.
    Bent(&'a Pixels),
    /// Counts from the start of [`Plan::stills`].
    Still(usize),
    /// An image of the same pass, sample by sample.
    Image(usize),
    /// How much of a group shows, as an alpha.
    Weight(Weight),
    /// The image that shows this one, as far as it is painted.
    Below,
}

/// An image that says how much of a group shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Weight {
    pub(crate) image: usize,
    pub(crate) reading: Reading,
    pub(crate) inverted: bool,
}

/// The alpha of a still.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tone {
    pub(crate) still: usize,
    pub(crate) inverted: bool,
}

/// How a draw changes what is there.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Lay {
    Blend(Blend),
    /// Takes its place.
    Replace,
    /// Leaves as much of it as the coat is opaque.
    Keep,
    /// Leaves as much of it as a weight says, if there is one, and no more than
    /// the draw fades to. The coat takes the rest.
    Rest(Option<Weight>),
}

/// The longest side of an image. Its texture has some pixels around it.
const LONG: u32 = LONGEST - 64;

/// How much room a window has.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Room {
    /// No image can have more pixels.
    pixels: u64,
    /// If all textures together take more bytes, the window is divided, as long
    /// as that helps.
    pub(crate) bytes: u64,
    /// What takes more pixels than this is painted smaller if a blur hides
    /// that. The ones that it is made of can need more.
    each: u64,
    /// How often a blur still has to halve what is painted smaller. `None` if
    /// that is done even where it shows.
    left: Option<u32>,
}

impl Room {
    /// With images of so many pixels.
    pub(crate) fn of(pixels: u64) -> Self {
        Self {
            pixels,
            bytes: BYTES,
            each: pixels,
            left: Some(LEFT),
        }
    }

    /// All that blurs need can have no room even for a small part of a picture.
    /// Each step of saving paints more of it smaller, and hides that less.
    pub(crate) fn savings(self) -> impl Iterator<Item = Self> {
        let steps = move |hides: bool| {
            (0..=LEFT).map(move |saving| Self {
                each: self.pixels >> (2 * saving),
                left: hides.then_some(LEFT - saving),
                ..self
            })
        };
        // A picture that is a bit soft is better than none.
        steps(true).chain(steps(false))
    }

    /// Whether what an even smaller window needs takes hardly less than what
    /// this one does.
    pub(crate) fn is_plenty(&self, window: &Block) -> bool {
        window.count() * 64 <= self.pixels
    }

    /// How many pixels all parts of the planes in a scene can take together,
    /// before those that are far out of focus are painted smaller.
    fn together(&self) -> f64 {
        4. * self.each as f64
    }

    /// How many corners a buffer holds, and a window can show.
    pub(crate) fn corners(&self) -> usize {
        self.pixels as usize
    }

    /// How often something can be painted smaller that a blur halves so often.
    fn hides(&self, halvings: [u32; 2]) -> [u32; 2] {
        halvings.map(|times| (self.left).map_or(HALVINGS, |left| times.saturating_sub(left)))
    }
}

/// With so many halvings left, even a line of a single pixel looks the same in
/// the end.
const LEFT: u32 = 4;

/// These are 1.5 GB. What films show at 1920 x 1080 takes less.
const BYTES: u64 = 3 << 29;

impl<'a> Plan<'a> {
    /// Plan the part of a picture that lies in a window. Some images can take
    /// more pixels than there is room for, see [`fits`](Self::fits).
    pub(crate) fn new(nodes: &'a Nodes<'_>, window: Block, room: Room) -> Self {
        stills::plan(nodes, window, room)
    }

    /// Whether each image has its place.
    pub(crate) fn fits(&self, room: Room) -> bool {
        let images = self.images.iter().map(|image| &image.block);
        let mut blocks = images.chain(self.stills.iter().map(|still| &still.block));
        blocks.all(|block| fits(block.size.map(f64::from), room.pixels))
    }
}

/// Whether something with these sides has a place on a texture, and takes no
/// more than so many pixels.
fn fits(sides: [f64; 2], room: u64) -> bool {
    sides.iter().all(|&side| side <= f64::from(LONG)) && sides[0] * sides[1] <= room as f64
}
