//! Where everything of a plan goes, and what is done after what.
use super::{
    Plan, Source,
    batch::{Batch, batches},
    order::Spot,
};
use crate::{
    footage,
    mark::{self, Tones},
    sheet::Shelf,
    soften,
    textures::Textures,
    works::{From, WorkData, Works},
};

/// Where some finished pixels are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Place {
    /// Counts all textures with finished pixels, in the order in which they
    /// are painted.
    pub(crate) texture: usize,
    /// The corner of their block.
    pub(crate) at: [u32; 2],
}

/// What can be done once the rounds before are finished.
pub(crate) struct Round {
    /// Images to paint. Each batch finishes one texture.
    pub(crate) batches: Vec<Batch>,
    /// Works on these images. Each shelf is a texture too.
    pub(crate) shelves: Vec<Shelf>,
}

pub(crate) struct Layout {
    /// How strong the ink of brushes is. They wait for nothing.
    pub(crate) tones: Tones,
    pub(crate) rounds: Vec<Round>,
    /// Where each image is on its sheet.
    pub(crate) images: Vec<Spot>,
    /// Where each still can be read once its round is done.
    pub(crate) stills: Vec<Place>,
    pub(crate) works: Works,
    /// Where the image or the tone of each still is, before any work on it.
    painted: Vec<Place>,
    /// Where each work leaves its block.
    left: Vec<Place>,
}

impl Layout {
    pub(crate) fn new(plan: &Plan<'_>, passes: usize, textures: &mut Textures) -> Self {
        let (stills, marks): (Vec<_>, Vec<_>) = (plan.stills.iter().enumerate())
            .filter_map(|(still, about)| match about.source {
                Source::Tone(mark, place) => Some((still, (mark, place, about.block))),
                _ => None,
            })
            .unzip();
        let mut layout = Self {
            tones: Tones::new(&marks, textures),
            rounds: Vec::new(),
            images: vec![Spot::default(); plan.images.len()],
            stills: vec![Place::default(); plan.stills.len()],
            works: Works::default(),
            painted: vec![Place::default(); plan.stills.len()],
            left: Vec::new(),
        };
        let mut texture = 0;
        for shelf in &layout.tones.shelves {
            for &(number, at) in &shelf.boxes {
                layout.painted[stills[number]] = Place { texture, at };
            }
            texture += 1;
        }
        for round in 0..=plan.stills[0].round {
            let batches = batches(plan, round, passes, &mut layout.images);
            for batch in &batches {
                for &(still, image) in &batch.stills {
                    let at = layout.images[image].at;
                    layout.painted[still] = Place { texture, at };
                }
                texture += 1;
            }
            let first = layout.works.list.len();
            let stills = plan.stills.iter().enumerate();
            let results: Vec<_> = stills
                .filter(|(_, about)| about.round == round)
                .map(|(still, _)| (still, layout.work(plan, still, textures)))
                .collect();
            let works = layout.works.list.len();
            layout.left.resize(works, Place::default());
            let shelves = layout.works.shelves(first..works);
            for shelf in &shelves {
                for &(work, at) in &shelf.boxes {
                    layout.left[work] = Place { texture, at };
                }
                texture += 1;
            }
            for (still, from) in results {
                layout.stills[still] = layout.place(from).unwrap_or_default();
            }
            layout.rounds.push(Round { batches, shelves });
        }
        layout
    }

    /// Where a work finds what it reads, unless that was uploaded.
    pub(crate) fn place(&self, from: From) -> Option<Place> {
        match from {
            From::Image(still) => Some(self.painted[still]),
            From::Work(work) => Some(self.left[work]),
            From::Pixels(_) => None,
        }
    }

    /// The numbers for each work.
    pub(crate) fn data(&self) -> Vec<WorkData> {
        let corner = |from| self.place(from).unwrap_or_default().at;
        let works = self.works.list.iter().zip(&self.left);
        let data = works.map(|(work, left)| WorkData {
            here: left.at,
            from: corner(work.from),
            other: work.other.map_or([0; 2], corner),
            unused: [0; 2],
            about: work.about,
        });
        data.collect()
    }

    /// Add what has to be done for a still once its image is painted.
    fn work(&mut self, plan: &Plan<'_>, still: usize, textures: &mut Textures) -> From {
        let works = &mut self.works;
        let about = &plan.stills[still];
        let shown = about.block;
        let painted = |image: usize| (still, plan.images[image].block);
        match &about.source {
            Source::Painted(_) | Source::Piled(_) => From::Image(still),
            Source::Changed {
                image,
                effects,
                place,
            } => soften::changed(works, painted(*image), effects, place, shown),
            Source::Shadow { image, spread, by } => {
                soften::shadow(works, painted(*image), spread, *by, shown)
            }
            Source::Behind { image, spread, end } => {
                soften::behind(works, painted(*image), spread, end, shown)
            }
            Source::Footage(pixels, place) => {
                footage::shrink(works, textures.want(pixels), pixels, place, shown)
            }
            Source::Tone(mark, _) => match mark::points(mark, &shown) {
                1 => From::Image(still),
                points => soften::points(works, From::Image(still), shown, points),
            },
        }
    }
}
