//! Which window is painted next.
//!
//! Where something takes more at once than there is room for, it is divided into
//! windows that are painted one by one, as long as that helps. If it doesn't,
//! there is less room for what can do with less. And before a window comes the
//! input of the looks in it, if they find that in a [study](crate::plan::study).
use super::{Destination, Painter};
use crate::{
    average::Quality,
    pixels::Block,
    plan::{
        Room, Saves,
        study::{Study, Subject},
    },
    pool::Finished,
    sheet::LONGEST,
};
use anyhow::{Error, Result, bail};
use nothing_picture::Picture;
use std::sync::Arc;

/// A picture or a study that isn't finished yet.
pub(super) struct Job<'p> {
    pub(super) subject: Subject<'p>,
    /// All of it that is painted.
    pub(super) all: Block,
    pub(super) room: Room,
    /// What still has to be painted.
    waiting: Vec<Window>,
    /// Whether nothing of it is painted yet.
    pub(super) is_new: bool,
    /// What the looks in it have already, and the textures with that.
    pub(super) studies: Vec<Study<'p>>,
    pub(super) inputs: Vec<Arc<Finished>>,
    /// What the looks in the next window still need.
    missing: Vec<Study<'p>>,
    /// The one that a study is painted on, once it is needed.
    pub(super) texture: Option<Arc<Finished>>,
}

/// A part of it.
#[derive(Clone, Copy)]
pub(super) struct Window {
    pub(super) block: Block,
    /// What was too much about the one that it is a half of.
    pub(super) before: Option<TooMuch>,
}

impl<'p> Job<'p> {
    pub(super) fn new(subject: Subject<'p>, all: Block, room: Room) -> Self {
        Self {
            waiting: vec![Window::first(all)],
            subject,
            all,
            room,
            is_new: true,
            studies: Vec::new(),
            inputs: Vec::new(),
            missing: Vec::new(),
            texture: None,
        }
    }

    /// Start once more, with less room.
    fn restart(&mut self, room: Room) {
        self.room = room;
        self.waiting = vec![Window::first(self.all)];
        self.is_new = true;
    }

    /// Paint the halves of a window instead of it.
    fn divide(&mut self, window: Window, before: Option<TooMuch>) {
        let [one, other] = window.block.halves();
        let halves = [other, one].map(|block| Window { block, before });
        self.waiting.extend(halves);
    }

    /// How many bytes its studies take.
    fn studies(&self) -> u64 {
        let itself = match &self.subject {
            Subject::Picture(_) => None,
            Subject::Study(study) => Some(study),
        };
        self.studies.iter().chain(itself).map(Study::bytes).sum()
    }
}

impl Window {
    /// The one that has all in it.
    pub(super) fn first(all: Block) -> Self {
        Self {
            block: all,
            before: None,
        }
    }
}

impl Painter {
    /// Paint a picture on a texture, or only a corner of it.
    pub(super) fn on(
        &mut self,
        to: &Destination<'_>,
        (picture, corner): (&Picture, [u32; 2]),
        quality: Quality,
        room: Room,
    ) -> Result<()> {
        // The last one is painted first, and the one before it needs that.
        let corner = Block {
            min: [0; 2],
            size: [0, 1].map(|axis| corner[axis].min(picture.size[axis])),
        };
        let mut jobs = vec![Job::new(Subject::Picture(picture), corner, room)];
        while let Some(mut job) = jobs.pop() {
            if let Some(study) = job.missing.pop() {
                jobs.push(job);
                let all = study.block;
                jobs.push(Job::new(Subject::Study(study), all, room));
                continue;
            }
            let Some(window) = job.waiting.pop() else {
                if let (Some(next), Subject::Study(study)) = (jobs.last_mut(), job.subject) {
                    next.studies.push(study);
                    next.inputs.extend(job.texture);
                }
                continue;
            };
            // Brushes look at two points in a row for each pixel.
            if window.block.size.iter().any(|&side| side * 2 > LONGEST) {
                job.divide(window, window.before);
                jobs.push(job);
                continue;
            }
            let studies = jobs.iter().chain([&job]).map(Job::studies).sum();
            match self.window(&mut job, window, (quality, studies), to) {
                Ok(()) => job.is_new = false,
                Err(Unpainted::Without(missing)) => {
                    job.missing = missing;
                    job.waiting.push(window);
                }
                Err(Unpainted::Full(full)) if full.is_hopeless(&window, &job.room) => {
                    let Some(less) = job.room.less(full.saves) else {
                        let [width, height] = picture.size;
                        bail!("a picture of {width} x {height} pixels with too much on it");
                    };
                    job.restart(less);
                }
                Err(Unpainted::Full(full)) => job.divide(window, Some(full.much)),
                Err(Unpainted::Wrong(error)) => return Err(error),
            }
            jobs.push(job);
        }
        Ok(())
    }
}

/// Why a window isn't painted.
pub(super) enum Unpainted<'p> {
    Full(Full),
    /// Looks in it need these first.
    Without(Vec<Study<'p>>),
    /// Something in the picture has a mistake.
    Wrong(Error),
}

impl From<Error> for Unpainted<'_> {
    fn from(error: Error) -> Self {
        Self::Wrong(error)
    }
}

/// It takes too much at once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Full {
    pub(super) much: TooMuch,
    pub(super) saves: Saves,
}

/// What is too much.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum TooMuch {
    /// Its images have no room. All of them together have so many pixels.
    Pixels(u64),
    /// It shows too many things. Each half of it shows fewer.
    Things,
    /// All its textures together take so many bytes.
    Bytes(u64),
}

/// Windows with so few pixels aren't divided because of what they show. All of
/// it may lie on the same spot.
pub(super) const DENSE: u64 = 64 * 64;

impl Full {
    /// Whether it doesn't help to divide the window.
    fn is_hopeless(&self, window: &Window, room: &Room) -> bool {
        let Self { much, saves } = self;
        // All that a look reads stays, and each half paints that again.
        let stays = room.is_much(saves.looks);
        let (block, before) = (&window.block, window.before);
        saves.studies
            || match much {
                TooMuch::Pixels(_) if stays => room.is_enough(block),
                _ if stays => true,
                TooMuch::Pixels(_) => room.is_plenty(block) && much.stays(before),
                TooMuch::Things => block.count() <= DENSE,
                TooMuch::Bytes(_) => much.stays(before),
            }
    }
}

impl TooMuch {
    /// Whether it is hardly less than `before`, in a window that is twice as
    /// large. A wide blur can read as much for half a window. Then it doesn't
    /// help to divide that.
    pub(super) fn stays(self, before: Option<Self>) -> bool {
        match (self, before) {
            (Self::Pixels(now), Some(Self::Pixels(before)))
            | (Self::Bytes(now), Some(Self::Bytes(before))) => now >= before / 4 * 3,
            _ => false,
        }
    }
}
