//! Planes that stand in space, seen through a lens.
//!
//! Each plane is painted flat first, twice as finely as the picture shows it
//! where it is nearest. Then every pixel follows some rays through the lens and
//! reads what they meet, from near to far. A plane that goes far into the
//! distance is painted in parts, because one image can't suit both its ends.
mod album;
mod part;
mod rays;
mod tiles;

use crate::{
    average::Quality,
    pixels::{Area, Block, ToPixels},
    works::{From, Tool, Work, Works, about, bits},
};
pub(crate) use album::{Album, Flat};
use nothing_picture::{Color, Lens, Pose, Space};
pub(crate) use part::Part;
use part::{Stand, Width};
use std::ops::Range;

/// How much farther away the end of a part is than its start.
const STEP: f64 = std::f64::consts::SQRT_2;
/// Whatever takes less of the picture than that, in pixels, goes into one part,
/// however far it goes on.
const REST: f64 = 0.5;
/// So far beside what the picture shows, compared with its longer side, planes
/// are painted as finely as if it showed that. A shader reads mostly there.
const BESIDE: f64 = 1. / 8.;

/// How often all rays of a pixel together can glance at planes. If they need
/// more, the pixel follows fewer of them, because no device can put it aside for
/// a while. An Apple M4 Pro takes up to 30 milliseconds for that many.
/// `lens.wgsl` knows it, too.
const GLANCES: u64 = 3 << 13;

/// A scene whose planes stand in space, as a picture shows it.
#[derive(Clone, Debug)]
pub(crate) struct Sight<'a> {
    lens: &'a Lens,
    /// From pixels of the picture to how far aside a ray through the middle of
    /// the lens is, one unit ahead.
    aside: ToPixels,
    width: Width,
    planes: Vec<Seen<'a>>,
    /// The parts of all planes that can be seen.
    pub(crate) parts: Vec<Part>,
    /// Whether an author's shader reads them. Then more of them can be seen than
    /// an image shows.
    pub(crate) is_read: bool,
    /// Whether they go on past what the picture shows, because a shader can read
    /// that.
    pub(crate) goes_on: bool,
}

/// A plane that some ray can meet.
#[derive(Clone, Debug)]
struct Seen<'a> {
    pose: &'a Pose,
    /// How many planes there are that it lies on.
    lies_on: usize,
    stand: Stand<'a>,
    /// How far ahead its nearest point is.
    nearest: f64,
    /// In [`Sight::parts`], from near to far.
    parts: Range<usize>,
}

impl<'a> Sight<'a> {
    /// Look at the planes of a scene that stands at a place, on the picture or
    /// on a part of another plane. Nothing outside of an area is seen. If an
    /// author's shader reads that, `shows` tells what the picture would show
    /// without it. All of that is painted as if nobody read any more. `None` if
    /// the scene is flat like a line there.
    pub(crate) fn new(
        space: &'a Space,
        extent: [f64; 2],
        (place, on_part): (ToPixels, bool),
        (area, shows): (Area, Option<Area>),
    ) -> Option<Self> {
        let lens = &space.lens;
        // The lens counts from the middle of the scene.
        let middle = ToPixels::scaled([1.; 2]).moved(extent.map(|side| side / 2.));
        let onto = place.after(&middle);
        let back = onto.back()?;
        let aside = ToPixels::scaled([1. / lens.projection; 2]).after(&back);
        let ([a, b, _], [d, e, _]) = (aside.across, aside.down);
        let width = Width::new(lens, (a * e - b * d).abs().sqrt());
        let is_read = shows.is_some();
        let shows = shows.filter(|shows| *shows != area);
        let mut sight = Self {
            lens,
            aside,
            width,
            planes: Vec::new(),
            parts: Vec::new(),
            is_read,
            goes_on: shows.is_some(),
        };
        // Each has the ones before it inside. The first one that meets a part
        // of a plane tells how that is painted.
        let near = shows.filter(|shows| !shows.is_empty()).map(|shows| {
            let [width, height] = [0, 1].map(|axis| shows.max[axis] - shows.min[axis]);
            [shows, shows.wider(width.max(height) * BESIDE)]
        });
        let areas = near.into_iter().flatten().chain([area]);
        let lights = areas.map(|area| back.area_of(&Block::around(area).area()));
        let lights: Vec<_> = lights.collect();
        let met = |pose: &Pose, near, far| {
            let lens = Lens { near, far, ..*lens };
            let met = lights.iter().filter_map(|light| {
                let view = lens.view(light.min, light.max)?;
                view.of(pose).ok()?
            });
            met.collect::<Vec<_>>()
        };
        for (number, plane) in space.planes.iter().enumerate() {
            let whole = met(&plane.pose, lens.near, lens.far);
            let (Some(seen), Some(all)) = (whole.first(), whole.last()) else {
                continue;
            };
            let stand = Stand::new(lens, onto, &plane.pose, on_part);
            let first = sight.parts.len();
            let mut nearest = seen.nearest;
            while nearest > all.nearest {
                nearest /= STEP;
            }
            let farthest = seen.farthest.max(all.farthest);
            let mut near = nearest;
            loop {
                let far = near * STEP;
                let is_rest = far < farthest && stand.rises(far, farthest) < REST;
                let is_last = is_rest || far >= farthest;
                let is_only = is_last && near == nearest;
                let met = if is_only && lens.radius == 0. {
                    whole.clone()
                } else {
                    // Between far ends an open lens sees much more around its
                    // focus than any ray meets there.
                    let far = if is_last { farthest } else { far };
                    let more = if lens.radius > 0. { tiles::ROUNDED } else { 0. };
                    met(&plane.pose, near * (1. - more), far * (1. + more))
                };
                let part = met.first().zip(met.last());
                let part = part.map(|seen| stand.part(number, seen, near, is_rest, width));
                sight.parts.push(part.unwrap_or(Part::nothing(number)));
                if is_last {
                    break;
                }
                near = far;
            }
            let beneath = sight.planes.iter().rev();
            let beneath = beneath.map(|other| (other, other.stand.is_level_with(&stand)));
            let beneath = beneath.into_iter().find(|(_, is_level)| *is_level);
            sight.planes.push(Seen {
                pose: &plane.pose,
                lies_on: beneath.map_or(0, |(other, _)| other.lies_on + 1),
                stand,
                nearest,
                parts: first..sight.parts.len(),
            });
        }
        Some(sight)
    }

    /// The same planes in the same parts, for a picture that is halved so
    /// often.
    pub(crate) fn halved(&self, times: [u32; 2]) -> Self {
        let parts = self.parts.iter().map(|part| part.halved(times, self.lens));
        let larger = ToPixels::scaled(times.map(|times| f64::from(1_u32 << times)));
        Self {
            lens: self.lens,
            aside: self.aside.after(&larger),
            width: self.width.halved(times),
            planes: self.planes.clone(),
            parts: parts.collect(),
            ..*self
        }
    }

    /// The same planes in the same parts, for a picture that is moved.
    pub(crate) fn moved(&self, by: [f64; 2]) -> Self {
        let back = ToPixels::scaled([1.; 2]).moved(by.map(|by| -by));
        Self {
            aside: self.aside.after(&back),
            ..self.clone()
        }
    }

    /// What the rays of an area can meet of each part, on its image.
    pub(crate) fn met(&self, area: Area) -> Vec<Area> {
        let light = self.light(&area);
        let met = self.planes.iter().flat_map(|plane| {
            let parts = plane.parts.clone().enumerate();
            parts.map(|(number, part)| {
                let ahead = plane.ahead(number);
                let lens = Lens {
                    near: ahead.start.max(self.lens.near),
                    far: ahead.end.min(self.lens.far),
                    ..*self.lens
                };
                let part = &self.parts[part];
                let mut met = Area::NOTHING;
                let view = lens.view(light.min, light.max);
                let seen = view.and_then(|view| view.of(plane.pose).ok()?);
                for corner in seen.iter().flat_map(|seen| &seen.corners) {
                    met.reach(part.place.at(*corner));
                }
                met.wider(part.margin).within(part.seen)
            })
        });
        met.collect()
    }

    /// Where the rays of an area cross the scene.
    fn light(&self, area: &Area) -> Area {
        let scene = ToPixels::scaled([self.lens.projection; 2]).after(&self.aside);
        scene.area_of(area)
    }

    /// How often the image of a part can be halved, and rays still read whole
    /// pixels of it.
    pub(crate) fn hides(&self, part: usize, quality: Quality) -> u32 {
        self.parts[part].hides(rays::count(self.lens, quality))
    }

    /// Whether rays only read copies of a part that have one pixel for each of
    /// the picture, or fewer.
    pub(crate) fn spares(&self, part: usize, quality: Quality) -> bool {
        let is_fine = self.parts[part].beneath(&self.width) > 4. - 1e-6;
        is_fine && self.hides(part, quality) > 0
    }

    /// Follow the rays of all pixels of a block. `parts` are those of this
    /// sight, some of them halved, and `blocks` the pixels that each still has.
    /// `number` is the one of the album, which has `most` pixels at most. `None`
    /// if that is too little.
    pub(crate) fn follow(
        &self,
        works: &mut Works,
        (parts, blocks): (&[Flat<'_>], &[Block]),
        background: Option<Color>,
        (shown, quality): (Block, Quality),
        (number, most): (usize, u64),
    ) -> Option<(Album, From)> {
        let rays = rays::rays(self.lens, quality);
        let count = rays.len() as u32;
        let lens = (self.lens, &self.width);
        let (album, spots) = Album::new(works, lens, (parts, blocks), (count, most))?;
        let aside = self
            .aside
            .after(&ToPixels::scaled([1.; 2]).moved(shown.min.map(f64::from)));
        let mut all: Vec<_> = aside.columns().as_flattened().to_vec();
        all.extend([self.width.pixel, self.width.opening]);
        all.extend(background.map_or([0.; 4], |color| {
            let alpha = f64::from(color.alpha);
            let [red, green, blue] = [color.red, color.green, color.blue].map(f64::from);
            [red * alpha, green * alpha, blue * alpha, alpha]
        }));
        all.extend([1. / self.lens.focus, self.lens.near, self.lens.far]);
        let mut all: Vec<_> = all.into_iter().map(bits).collect();
        let first_ray = works.numbers.len();
        works.numbers.extend(&rays);
        let first_plane = works.numbers.len();
        let first_part = first_plane + self.planes.len() * 4;
        for plane in &self.planes {
            let first = first_part + plane.parts.start * 3;
            works.numbers.extend(plane.numbers(first));
        }
        let is_light = self.lens.radius > 0.;
        for (part, spot) in &spots.parts {
            works.numbers.extend(part.numbers(spot.as_ref(), is_light));
        }
        let reads = |part: &Part| f64::from(1_u32 << part.halvings(rays.len() as u32)) + 1.;
        let tiles = self.tiles(shown, &spots.parts, reads);
        let first_tile = works.numbers.len();
        let first_list = first_tile + tiles.lists.len();
        let lists = tiles.lists.iter().map(|list| {
            let [start, end] = [list.start, list.end].map(|at| (first_list + at * 2) as f32);
            [start, end, 0., 0.]
        });
        works.numbers.extend(lists);
        for near in &tiles.planes {
            let plane = &self.planes[near.plane];
            let first = (first_plane + near.plane * 4) as f32;
            let ends = [near.nearest, near.farthest, plane.counts()].map(|n| n as f32);
            works.numbers.push([first, ends[0], ends[1], ends[2]]);
            works.numbers.push(plane.stand.away());
        }
        all.extend([
            u32::from(is_light),
            first_ray as u32,
            rays.len() as u32,
            first_tile as u32,
            tiles.across,
        ]);
        let [across, down] = spots.squares;
        all.extend([across, down, album.copies].map(|number| bits(number.into())));
        all.push(bits(self.lens.radius));
        let work = Work {
            tool: Tool::Follow,
            size: shown.size,
            from: From::Album(number),
            other: None,
            about: about(&all),
        };
        let glances = tiles.lists.iter().map(|list| {
            let all = tiles::glances(list.len()) * rays.len() as u64;
            all.min(GLANCES)
        });
        let most = glances.clone().max().unwrap_or(0);
        let all = glances.sum::<u64>() * u64::from(tiles::TILE).pow(2);
        Some((album, works.add_long(work, "lens", all, most)))
    }
}

impl Seen<'_> {
    /// What `lens.wgsl` reads about it. `first` is where its parts start.
    fn numbers(&self, first: usize) -> [[f32; 4]; 4] {
        let last = self.parts.len() - 1;
        self.stand
            .numbers([self.nearest, first as f64, last as f64, 0.])
    }

    /// How much farther away it counts because it lies on others.
    fn counts(&self) -> f64 {
        self.lies_on as f64 * tiles::ON_TOP
    }
}
