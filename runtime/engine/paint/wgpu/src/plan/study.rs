//! What a look reads, as a picture of its own.
//!
//! A look can ask for any point of what it changes, so every window with a part
//! of it needs all of that. If a window has no room for so much, it is painted
//! before: window by window, like a picture, each with only what it takes itself.
//! All of them go on one texture, and the look reads that. A painter calls such a
//! picture a study.
use crate::{
    end::End,
    pixels::{Block, ToPixels},
    pool::{Kind, STILL},
};
use nothing_picture::{Effect, Iter, Picture, Scene};

/// What is painted window by window.
#[derive(Clone, Debug)]
pub(crate) enum Subject<'p> {
    Picture(&'p Picture),
    Study(Study<'p>),
}

impl Subject<'_> {
    /// All pixels that the windows divide.
    pub(crate) fn block(&self) -> Block {
        match self {
            Self::Picture(picture) => Block {
                min: [0; 2],
                size: picture.size,
            },
            Self::Study(study) => study.block,
        }
    }

    /// All that a window shows.
    pub(super) fn shown(&self, window: Block) -> Block {
        let end = match self {
            Self::Picture(_) => None,
            Self::Study(study) => study.end(),
        };
        match end.filter(|end| !end.goes_on_evenly()) {
            // Pixels past it show what lies nearest.
            Some(end) => Block::around(end.nearest(window.area())),
            None => window,
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Study<'p> {
    pub(super) things: Things<'p>,
    /// The look that reads it comes last. The ones before it are done.
    pub(super) steps: &'p [Effect],
    /// From the units of the things to pixels.
    pub(super) place: ToPixels,
    /// Where the scene ends that they stand in.
    pub(super) around: Option<End>,
    /// All that the look finds in it.
    pub(crate) block: Block,
}

/// What a list of steps changes.
#[derive(Clone, Debug)]
pub(crate) enum Things<'p> {
    /// Everything in a group.
    Group(Iter<'p>),
    /// All that a camera shows.
    Scene(&'p Scene),
}

impl Study<'_> {
    /// Whether a look finds all in it that it would find in another one.
    pub(super) fn has(&self, other: &Self) -> bool {
        std::ptr::eq(self.steps, other.steps)
            && self.place == other.place
            && self.block.with(other.block) == self.block
    }

    /// Where it ends, if its outermost colors go on past that.
    pub(super) fn end(&self) -> Option<End> {
        match self.things {
            Things::Group(_) => None,
            Things::Scene(scene) => Some(End::of(scene, self.place)),
        }
    }

    /// The texture that it takes.
    pub(crate) fn texture(&self) -> (Kind, [u32; 2]) {
        (Kind::plain(STILL), self.block.size)
    }

    pub(crate) fn bytes(&self) -> u64 {
        let (kind, size) = self.texture();
        kind.bytes(size)
    }
}
