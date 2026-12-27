//! Where everything of a plan goes, and what is done after what.
use super::{
    Plan, Room, Source,
    batch::{Batch, batches},
    order::Spot,
};
use crate::{
    average::Quality,
    footage,
    lens::Album,
    look::{Input, Looks, looked},
    mark::{self, Laid, TONE, Tones},
    pool::{Kind, STILL},
    sheet::{LONGEST, SHEET, Shelf},
    soften::{self, Readable, Shown},
    split::SPLIT,
    textures::Textures,
    works::{From, WorkData, Works},
};
use anyhow::Result;

/// Where some finished pixels are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stored {
    /// Counts the stages that finish the textures.
    pub(crate) texture: usize,
    /// The corner of their block.
    pub(crate) at: [u32; 2],
}

/// What finishes one texture. It reads only textures that others before it have
/// finished.
pub(crate) enum Stage {
    /// Shows how strong the ink of brush marks is.
    Tones(Shelf),
    /// Paints images and averages them.
    Images(Batch),
    /// Lays out what a lens looks at.
    Album(Album),
    /// Works on pixels that are there.
    Works(Shelf),
}

impl Stage {
    /// What kind of texture it finishes, and of which size.
    pub(crate) fn texture(&self) -> (Kind, [u32; 2]) {
        match self {
            Self::Tones(shelf) => (Kind::plain(TONE), shelf.size),
            Self::Images(batch) => (Kind::plain(STILL), batch.sheets[0].size),
            Self::Album(album) => {
                let copies = album.copies;
                let kind = Kind {
                    copies,
                    ..Kind::plain(STILL)
                };
                (kind, album.size)
            }
            Self::Works(shelf) => (Kind::plain(STILL), shelf.size),
        }
    }

    /// All textures that it takes until it is done. The first one is what it
    /// finishes.
    pub(crate) fn takes(&self) -> Vec<(Kind, [u32; 2])> {
        let mut these = vec![self.texture()];
        if let Self::Images(batch) = self {
            these.push((Kind::plain(SPLIT), batch.sheets[0].size));
            let sheets = batch.sheets.iter();
            these.extend(sheets.map(|tiles| (Kind::sampled(SHEET), tiles.sheet())));
        }
        these
    }
}

pub(crate) struct Layout {
    pub(crate) tones: Tones,
    pub(crate) stages: Vec<Stage>,
    /// Where each image is on its sheet.
    pub(crate) images: Vec<Spot>,
    /// Where each still can be read once its round is done.
    pub(crate) stills: Vec<Stored>,
    pub(crate) works: Works,
    /// What has the pixels of each still in the end.
    results: Vec<From>,
    /// Where the image or the tone of each still is, before any work on it.
    painted: Vec<Stored>,
    /// Where each work leaves its block.
    left: Vec<Stored>,
    /// The textures of all albums.
    albums: Vec<usize>,
}

impl Layout {
    /// `None` if something is too large. This fails if there is a mistake in an
    /// author's shader.
    pub(crate) fn new(
        plan: &Plan<'_>,
        quality: Quality,
        room: Room,
        (textures, looks, laid): (&mut Textures, &mut Looks, &mut Laid),
    ) -> Result<Option<Self>> {
        let (stills, marks): (Vec<_>, Vec<_>) = (plan.stills.iter().enumerate())
            .filter_map(|(still, about)| match about.source {
                Source::Tone(mark, place) => Some((still, (mark, place, about.block))),
                _ => None,
            })
            .unzip();
        let (tones, shelves) = Tones::new(&marks, textures, laid);
        let mut layout = Self {
            tones,
            stages: Vec::new(),
            images: vec![Spot::default(); plan.images.len()],
            stills: vec![Stored::default(); plan.stills.len()],
            works: Works::default(),
            results: (0..plan.stills.len()).map(From::Image).collect(),
            painted: vec![Stored::default(); plan.stills.len()],
            left: Vec::new(),
            albums: Vec::new(),
        };
        for shelf in shelves {
            let texture = layout.stages.len();
            for &(number, at) in &shelf.boxes {
                layout.painted[stills[number]] = Stored { texture, at };
            }
            layout.stages.push(Stage::Tones(shelf));
        }
        for round in 0..=plan.stills[0].round {
            for batch in batches(plan, round, quality, &mut layout.images) {
                let texture = layout.stages.len();
                for &(still, image) in &batch.stills {
                    let at = layout.images[image].at;
                    layout.painted[still] = Stored { texture, at };
                }
                layout.stages.push(Stage::Images(batch));
            }
            let first = layout.works.list.len();
            let mut albums = Vec::new();
            let these = || {
                let all = plan.order.iter().copied();
                all.filter(|&still| plan.stills[still].round == round)
            };
            for still in these() {
                let how = (quality, room);
                let kept = (&mut *textures, &mut *looks);
                match layout.work(plan, still, how, kept, &mut albums)? {
                    Some(from) => layout.results[still] = from,
                    None => return Ok(None),
                }
            }
            let works = layout.works.list.len();
            layout.left.resize(works, Stored::default());
            for mut album in albums {
                for shelf in std::mem::take(&mut album.before) {
                    layout.stage(&shelf.boxes.clone(), Stage::Works(shelf));
                }
                layout.albums.push(layout.stages.len());
                let boxes = album.shelves.iter().flat_map(|shelf| &shelf.boxes);
                layout.stage(&boxes.copied().collect::<Vec<_>>(), Stage::Album(album));
            }
            for shelf in layout.works.shelves(first..works) {
                layout.stage(&shelf.boxes.clone(), Stage::Works(shelf));
            }
            for still in these() {
                let place = layout.place(layout.results[still]);
                layout.stills[still] = place.unwrap_or_default();
            }
        }
        let mut sides = layout.stages.iter().flat_map(|stage| stage.texture().1);
        Ok(sides.all(|side| side <= LONGEST).then_some(layout))
    }

    /// Add a stage that does some works.
    fn stage(&mut self, boxes: &[(usize, [u32; 2])], stage: Stage) {
        let texture = self.stages.len();
        for &(work, at) in boxes {
            self.left[work] = Stored { texture, at };
        }
        self.stages.push(stage);
    }

    /// Where a work finds what it reads, unless that was there before the window.
    pub(crate) fn place(&self, from: From) -> Option<Stored> {
        match from {
            From::Image(still) => Some(self.painted[still]),
            From::Work(work) => Some(self.left[work]),
            From::Album(number) => Some(Stored {
                texture: self.albums[number],
                at: [0; 2],
            }),
            From::Pixels(_) | From::Study(_) => None,
        }
    }

    /// The numbers for each work.
    pub(crate) fn data(&self) -> Vec<WorkData> {
        let corner = |from| self.place(from).unwrap_or_default().at;
        let works = self.works.list.iter().zip(&self.left).enumerate();
        let data = works.map(|(number, (work, left))| WorkData {
            here: left.at,
            from: corner(work.from),
            other: work.other.map_or([0; 2], corner),
            turns: self.works.turns(number),
            unused: 0,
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
        (quality, room): (Quality, Room),
        (textures, looks): (&mut Textures, &mut Looks),
        albums: &mut Vec<Album>,
    ) -> Result<Option<From>> {
        let works = &mut self.works;
        let about = &plan.stills[still];
        let shown = Shown {
            block: about.block,
            stored: !about.light,
        };
        let results = &self.results;
        let image = |still: usize| Readable {
            from: results[still],
            block: plan.stills[still].block,
            stored: !plan.stills[still].light,
        };
        let from = match &about.source {
            Source::Painted(_) | Source::Piled(_) => From::Image(still),
            Source::Seen {
                background,
                sight,
                parts,
            } => {
                let blocks: Vec<_> = plan.stills.iter().map(|still| still.block).collect();
                let number = self.albums.len() + albums.len();
                let rays = (about.block, quality);
                let album = (number, room.album());
                let images = (&parts[..], &blocks[..]);
                let seen = sight.follow(works, images, *background, rays, album);
                let Some((album, from)) = seen else {
                    return Ok(None);
                };
                albums.push(album);
                from
            }
            Source::Cut { end, .. } => soften::whole(works, From::Image(still), end, about.block),
            Source::Softened {
                still,
                softening,
                end,
            } => {
                let how = (softening, end.as_ref());
                soften::softened(works, &image(*still), how, &shown)
            }
            Source::Shaded {
                still,
                caster,
                softening,
                end,
                shadow,
                inner,
            } => {
                let images = [&image(*still), &image(*caster)];
                let how = (softening, end.as_ref());
                soften::shaded(works, images, how, (shadow, *inner), &shown)
            }
            Source::Look(about) => {
                let ready = looks.want(about)?;
                let input = |input| match input {
                    Input::Still(still) => image(still),
                    Input::Study(number) => Readable {
                        from: From::Study(number),
                        block: plan.studies[number],
                        stored: false,
                    },
                };
                looked(works, (about, &ready), input, (quality, &shown))
            }
            Source::Lit { still, end } => {
                soften::lit(works, &image(*still), about.block, end.as_ref()).from
            }
            Source::Behind {
                below,
                softening,
                end,
                edge,
            } => {
                let (below, edge) = (image(*below), edge.map(image));
                let how = (softening, end.as_ref());
                soften::behind(works, (&below, edge.as_ref()), how, &shown)
            }
            Source::Footage(pixels, place) => {
                footage::shrink(works, textures.want(pixels), pixels, place, about.block)
            }
            Source::Tone(mark, _) => mark::finish(works, From::Image(still), mark, about.block),
        };
        Ok(Some(from))
    }
}
