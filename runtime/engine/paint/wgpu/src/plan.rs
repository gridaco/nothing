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
mod looks;
pub(crate) mod memory;
pub(crate) mod nodes;
pub(crate) mod order;
mod sources;
mod stills;
pub(crate) mod study;

use crate::{
    average::Quality,
    cut::Shape,
    end::End,
    lens::{Flat, Sight},
    look::Looked,
    pixels::Block,
    sheet::LONGEST,
    soften::Softening,
};
use nodes::{HALVINGS, Nodes};
use nothing_picture::{Blend, Bounds, Color, Gradient, Mark, Mesh, Pixels, Place, Reading, Shadow};
use study::Study;

/// What a picture takes to paint. The numbers in it count from the start of
/// these lists.
#[derive(Debug, Default)]
pub(crate) struct Plan<'a> {
    pub(crate) images: Vec<Image<'a>>,
    /// The first one is the picture itself, or the study.
    pub(crate) stills: Vec<Still<'a>>,
    /// All stills in an order in which each one comes after all that it reads.
    pub(crate) order: Vec<usize>,
    /// All that is on the textures of the studies that looks can read.
    pub(crate) studies: Vec<Block>,
    pub(crate) saves: Saves,
    /// Whether planes are coarser than they show, only because a look reads so
    /// much of them. It could find them in a study.
    is_coarse: bool,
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
    /// The same for a scene whose edges cut pixels into parts. Those get the
    /// color of the part inside. Beneath it is painted how large that is, see
    /// [`beneath`](crate::soften::beneath).
    Cut {
        image: usize,
        end: End,
    },
    /// Coats that lie on each other all over it. One pass is enough, because
    /// colors are read at the centers of pixels.
    Piled(usize),
    /// The planes of a scene, as a lens sees them.
    Seen {
        background: Option<Color>,
        sight: &'a Sight<'a>,
        parts: Vec<Flat<'a>>,
    },
    /// Another still, softened and moved. If it has an end, its outermost colors
    /// go on past that.
    Softened {
        still: usize,
        softening: Softening,
        end: Option<End>,
    },
    /// A still with the shadow of another one behind it, or inside of it. Both
    /// show the same.
    Shaded {
        still: usize,
        caster: usize,
        softening: Softening,
        end: Option<End>,
        shadow: &'a Shadow,
        inner: bool,
    },
    /// What an author's shader makes of what it reads.
    Look(Looked<'a>),
    /// Another still as light, for the texture of a study. If it has an end, its
    /// outermost colors go on past that.
    Lit {
        still: usize,
        end: Option<End>,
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
    Tone(&'a Mark, Place),
    Footage(&'a Pixels, Place),
}

impl Source<'_> {
    /// The image that has to be painted for it.
    pub(crate) fn image(&self) -> Option<usize> {
        match *self {
            Self::Painted(image) | Self::Piled(image) | Self::Cut { image, .. } => Some(image),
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
        cut: Bounds,
        /// How many masks are around it.
        depth: u32,
    },
    /// Forget all masks above this depth.
    Unmask {
        cut: Bounds,
        depth: u32,
    },
}

#[derive(Debug)]
pub(crate) struct Draw<'a> {
    pub(crate) form: Form<'a>,
    /// Nothing shows outside of this.
    pub(crate) cut: Bounds,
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
    Shape(&'a Shape, Place),
    Crisp(&'a Shape, Place),
    /// Where triangles overlap, the last one shows.
    Mesh(&'a Mesh, Place),
    Box(Bounds, Place),
    /// All that its cut leaves.
    All,
}

impl Form<'_> {
    /// The same so many pixels farther to the right and down.
    fn moved(self, by: [f64; 2]) -> Self {
        match self {
            Self::Shape(shape, place) => Self::Shape(shape, place.moved(by)),
            Self::Crisp(shape, place) => Self::Crisp(shape, place.moved(by)),
            Self::Mesh(mesh, place) => Self::Mesh(mesh, place.moved(by)),
            Self::Box(bounds, place) => Self::Box(bounds, place.moved(by)),
            Self::All => Self::All,
        }
    }
}

/// Where a draw takes its color from.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Coat<'a> {
    Color(Color),
    /// In units that stand here.
    Gradient(&'a Gradient, Place),
    /// One unit to a pixel, from a corner that stands here.
    Pixels(&'a Pixels, Place),
    /// Bent with the mesh that it is laid on.
    Bent(&'a nothing_picture::ImageSource),
    Sampled(&'a nothing_picture::ImagePaint, Place),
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
    /// Combine the next sheet with the previous one, sample by sample.
    Mix(Blend),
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

/// What takes less room after the next step of saving, see [`Room::less`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Saves {
    /// Looks that read much and could find it in a study.
    pub(crate) studies: bool,
    /// So many pixels are only there because a look may read them, though the
    /// window shows none of them.
    pub(crate) looks: u64,
    /// Planes that are out of focus.
    pub(crate) planes: bool,
}

impl Saves {
    pub(crate) fn any(self) -> bool {
        self.studies || self.looks > 0 || self.planes
    }
}

/// How much room a window has.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Room {
    /// No image can have more pixels.
    pixels: u64,
    /// If all textures together take more bytes, the window is divided, as long
    /// as that helps.
    pub(crate) bytes: u64,
    /// So many corners a buffer holds, and a window can show.
    pub(crate) corners: usize,
    /// What takes more pixels than this is painted smaller if a blur hides
    /// that. The ones that it is made of can need more.
    each: u64,
    /// How often a blur still has to halve what is painted smaller. `None` if
    /// that is done even where it shows.
    left: Option<u32>,
    /// So many bytes all studies take at most.
    pub(crate) studies: u64,
    /// Whether a look that reads much finds it in a study, even if a window has
    /// room for that.
    ahead: bool,
    looks: Finds,
    planes: Planes,
}

/// How much an author's shader finds as fine as the picture, if that is painted
/// in each window. All else is there too, but painted smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Finds {
    /// What the whole picture shows. So all windows find the same, and nobody
    /// sees where they meet.
    Whole,
    /// What the window shows, and a bit around that.
    Near,
}

/// How finely planes are painted that are far out of focus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Planes {
    /// Like all others.
    Fine,
    /// With one pixel for each of the picture. That only shows a little with
    /// lines that lie exactly on pixels.
    Plain,
    /// Even smaller, if they take too much together. Fine lines get darker by
    /// that, because more of the picture mixes as stored colors.
    Small,
}

impl Room {
    /// With images of so many pixels.
    pub(crate) fn of(pixels: u64) -> Self {
        Self {
            pixels,
            bytes: BYTES,
            corners: pixels as usize,
            each: pixels,
            left: Some(LEFT),
            studies: BYTES / 2,
            ahead: false,
            looks: Finds::Whole,
            planes: Planes::Fine,
        }
    }

    /// What is left of it beside studies that take so many bytes.
    pub(crate) fn beside(self, studies: u64) -> Self {
        Self {
            bytes: self.bytes.saturating_sub(studies),
            studies: self.studies.saturating_sub(studies),
            ..self
        }
    }

    /// The next step of saving, for a picture that has no room even if it is
    /// divided. Each step paints more of it smaller, and hides that less.
    pub(crate) fn less(self, saves: Saves) -> Option<Self> {
        if saves.studies {
            // This is the only step that nobody sees.
            return Some(Self {
                ahead: true,
                ..self
            });
        }
        let next = match self.planes {
            Planes::Fine => Some(Planes::Plain),
            Planes::Plain => Some(Planes::Small),
            Planes::Small => None,
        };
        if let Some(planes) = next.filter(|_| saves.planes) {
            return Some(Self { planes, ..self });
        }
        if saves.looks > 0 {
            // Maybe that is enough by itself.
            let (looks, planes) = (Finds::Near, Planes::Fine);
            return Some(Self {
                looks,
                planes,
                ..self
            });
        }
        let (each, left) = match self.left {
            Some(left) if left > 0 => (self.each >> 2, Some(left - 1)),
            // A picture that is a bit soft is better than none.
            Some(_) => (self.pixels, None),
            None if self.each > self.pixels >> (2 * LEFT) => (self.each >> 2, None),
            None => return None,
        };
        Some(Self { each, left, ..self })
    }

    /// Whether it is so large for a window that dividing that is worth it only
    /// if it helps.
    pub(crate) fn is_plenty(&self, window: &Block) -> bool {
        window.count() * 64 <= self.pixels
    }

    /// Whether most of what a window shows has room, with much around it.
    pub(crate) fn is_enough(&self, window: &Block) -> bool {
        window.count() * 4 <= self.pixels
    }

    /// Whether so many pixels are much for one of many images.
    pub(crate) fn is_much(&self, pixels: u64) -> bool {
        pixels * 16 >= self.pixels
    }

    /// How many pixels a texture can have that holds the images of all planes in
    /// a scene, side by side and with smaller copies.
    pub(crate) fn album(&self) -> u64 {
        4 * self.pixels
    }

    /// How many pixels all parts of the planes in a scene can take together,
    /// before those that are far out of focus are painted smaller.
    fn together(&self) -> f64 {
        4. * self.each as f64
    }

    /// How often something can be painted smaller that a blur halves so often.
    fn hides(&self, halvings: [u32; 2]) -> [u32; 2] {
        halvings.map(|times| (self.left).map_or(HALVINGS, |left| times.saturating_sub(left)))
    }
}

/// With so many halvings left, even a line of a single pixel looks the same in
/// the end.
const LEFT: u32 = 4;

/// These are 1.4 GB. What films show at 1920 x 1080 takes less, and a program
/// stays below 2 GB with it.
const BYTES: u64 = 1_400_000_000;

impl<'a> Plan<'a> {
    /// Plan the part of a picture or a study that lies in a window. Some images
    /// can take more pixels than there is room for, see [`fits`](Self::fits). If
    /// looks in it need more studies than these, the answer is which.
    pub(crate) fn new<'p>(
        nodes: &'a Nodes<'p>,
        window: Block,
        how: (Quality, Room),
        studies: &'a [Study<'p>],
    ) -> Result<Self, Vec<Study<'p>>> {
        stills::plan(nodes, window, how, studies)
    }

    /// How many pixels all images and stills have together.
    pub(crate) fn pixels(&self) -> u64 {
        let images = self.images.iter().map(|image| &image.block);
        let blocks = images.chain(self.stills.iter().map(|still| &still.block));
        blocks.map(Block::count).sum()
    }

    /// Whether each image has its place, and all pixels that it should have.
    pub(crate) fn fits(&self, room: Room) -> bool {
        let images = self.images.iter().map(|image| &image.block);
        let mut blocks = images.chain(self.stills.iter().map(|still| &still.block));
        !self.is_coarse && blocks.all(|block| fits(block.size.map(f64::from), room.pixels))
    }
}

/// Whether something with these sides has a place on a texture, and takes no
/// more than so many pixels.
fn fits(sides: [f64; 2], room: u64) -> bool {
    sides.iter().all(|&side| side <= f64::from(LONG)) && sides[0] * sides[1] <= room as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A study changes nothing that anybody sees. Planes out of focus hide best
    /// that they are painted smaller. What a look reads far away gets softer, and
    /// that shows.
    #[test]
    fn what_shows_the_least_is_saved_first() {
        let mut room = Room::of(1000);
        let mut saved = Vec::new();
        // All have something to save until they are at their last step.
        loop {
            let saves = Saves {
                studies: !room.ahead,
                planes: room.planes != Planes::Small,
                looks: u64::from(room.looks != Finds::Near),
            };
            if !saves.any() {
                break;
            }
            room = room.less(saves).unwrap();
            saved.push((room.ahead, room.planes, room.looks));
        }
        let expected = [
            (true, Planes::Fine, Finds::Whole),
            (true, Planes::Plain, Finds::Whole),
            (true, Planes::Small, Finds::Whole),
            (true, Planes::Fine, Finds::Near),
            (true, Planes::Plain, Finds::Near),
            (true, Planes::Small, Finds::Near),
        ];
        assert_eq!(saved, expected);
    }
}
