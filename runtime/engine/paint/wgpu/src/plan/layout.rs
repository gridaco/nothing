//! Where everything of a plan goes, and what is done after what.
use super::{
    Plan, Source,
    batch::{Batch, batches},
    order::Spot,
};
use crate::{
    average::Quality,
    footage,
    lens::{Album, Flat},
    mark::{self, Tones},
    sheet::Shelf,
    soften::{self, Image},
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
    /// What lenses look at. Each album is a texture.
    pub(crate) albums: Vec<Album>,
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
    /// What has the pixels of each still in the end.
    results: Vec<From>,
    /// Where the image or the tone of each still is, before any work on it.
    painted: Vec<Place>,
    /// Where each work leaves its block.
    left: Vec<Place>,
    /// The textures of all albums.
    albums: Vec<usize>,
}

impl Layout {
    /// `None` if something is too large.
    pub(crate) fn new(plan: &Plan<'_>, quality: Quality, textures: &mut Textures) -> Option<Self> {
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
            results: (0..plan.stills.len()).map(From::Image).collect(),
            painted: vec![Place::default(); plan.stills.len()],
            left: Vec::new(),
            albums: Vec::new(),
        };
        let mut texture = 0;
        for shelf in &layout.tones.shelves {
            for &(number, at) in &shelf.boxes {
                layout.painted[stills[number]] = Place { texture, at };
            }
            texture += 1;
        }
        for round in 0..=plan.stills[0].round {
            let batches = batches(plan, round, quality, &mut layout.images);
            for batch in &batches {
                for &(still, image) in &batch.stills {
                    let at = layout.images[image].at;
                    layout.painted[still] = Place { texture, at };
                }
                texture += 1;
            }
            let first = layout.works.list.len();
            let mut albums = Vec::new();
            let these = || {
                let all = plan.order.iter().copied();
                all.filter(|&still| plan.stills[still].round == round)
            };
            for still in these() {
                layout.results[still] = layout.work(plan, still, quality, textures, &mut albums)?;
            }
            let works = layout.works.list.len();
            layout.left.resize(works, Place::default());
            for album in &albums {
                for &(work, at) in album.shelves.iter().flat_map(|shelf| &shelf.boxes) {
                    layout.left[work] = Place { texture, at };
                }
                layout.albums.push(texture);
                texture += 1;
            }
            let shelves = layout.works.shelves(first..works);
            for shelf in &shelves {
                for &(work, at) in &shelf.boxes {
                    layout.left[work] = Place { texture, at };
                }
                texture += 1;
            }
            for still in these() {
                let place = layout.place(layout.results[still]);
                layout.stills[still] = place.unwrap_or_default();
            }
            layout.rounds.push(Round {
                batches,
                albums,
                shelves,
            });
        }
        Some(layout)
    }

    /// Where a work finds what it reads, unless that was uploaded.
    pub(crate) fn place(&self, from: From) -> Option<Place> {
        match from {
            From::Image(still) => Some(self.painted[still]),
            From::Work(work) => Some(self.left[work]),
            From::Album(number) => Some(Place {
                texture: self.albums[number],
                at: [0; 2],
            }),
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

    /// Add what has to be done for a still once its image is painted, and the
    /// album that it takes. `None` if something is too large.
    fn work(
        &mut self,
        plan: &Plan<'_>,
        still: usize,
        quality: Quality,
        textures: &mut Textures,
        albums: &mut Vec<Album>,
    ) -> Option<From> {
        let works = &mut self.works;
        let about = &plan.stills[still];
        let shown = (about.block, !about.light);
        let results = &self.results;
        let image = |still: usize| Image {
            from: results[still],
            block: plan.stills[still].block,
            stored: !plan.stills[still].light,
        };
        Some(match &about.source {
            Source::Painted(_) | Source::Piled(_) => From::Image(still),
            Source::Seen {
                background,
                sight,
                parts,
            } => {
                let parts = parts.iter().map(|&(part, still)| Flat {
                    part,
                    image: still.map(|still| (still, plan.stills[still].block)),
                });
                let parts: Vec<_> = parts.collect();
                let number = self.albums.len() + albums.len();
                let shown = (about.block, quality);
                let (album, from) = sight.follow(works, &parts, *background, shown, number)?;
                albums.push(album);
                from
            }
            Source::Softened { still, softening } => {
                soften::softened(works, &image(*still), softening, shown)
            }
            Source::Shaded {
                still,
                caster,
                softening,
                shadow,
                inner,
            } => {
                let images = [&image(*still), &image(*caster)];
                soften::shaded(works, images, softening, (shadow, *inner), shown)
            }
            Source::Behind {
                below,
                softening,
                end,
                edge,
            } => {
                let (below, edge) = (image(*below), edge.map(image));
                soften::behind(
                    works,
                    (&below, edge.as_ref()),
                    softening,
                    end.as_ref(),
                    shown,
                )
            }
            Source::Footage(pixels, place) => {
                footage::shrink(works, textures.want(pixels), pixels, place, about.block)
            }
            Source::Tone(mark, _) => match mark::points(mark, &about.block) {
                1 => From::Image(still),
                points => soften::points(works, From::Image(still), about.block, points),
            },
        })
    }
}
