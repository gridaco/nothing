//! Planes that stand in space, seen through a lens.
//!
//! Each plane is painted flat first, twice as finely as the picture shows it
//! where it is nearest. Then every pixel follows some rays through the lens and
//! reads what they meet, from near to far. A plane that goes far into the
//! distance is painted in parts, because one image can't suit both its ends.
mod album;
mod part;
mod rays;

use crate::{
    average::Quality,
    pixels::{Area, Block, ToPixels},
    works::{About, From, Tool, Work, Works},
};
pub(crate) use album::{Album, Flat};
use nothing_picture::{Color, Lens, Space};
pub(crate) use part::Part;
use part::{Stand, Width};
use std::ops::Range;

/// How much farther away the end of a part is than its start.
const STEP: f64 = std::f64::consts::SQRT_2;
/// Whatever takes less of the picture than that, in pixels, goes into one part,
/// however far it goes on.
const REST: f64 = 0.5;

/// A scene whose planes stand in space, as a picture shows it.
#[derive(Debug)]
pub(crate) struct Sight<'a> {
    lens: &'a Lens,
    /// From pixels of the picture to how far aside a ray through the middle of
    /// the lens is, one unit ahead.
    aside: ToPixels,
    width: Width,
    planes: Vec<Seen<'a>>,
    /// The parts of all planes that can be seen.
    pub(crate) parts: Vec<Part>,
}

/// A plane that some ray can meet.
#[derive(Clone, Debug)]
struct Seen<'a> {
    stand: Stand<'a>,
    /// How far ahead its nearest point is.
    nearest: f64,
    /// In [`Sight::parts`], from near to far.
    parts: Range<usize>,
}

impl<'a> Sight<'a> {
    /// Look at the planes of a scene that stands at a place, on the picture or
    /// on a part of another plane. Nothing outside of an area is seen. `None`
    /// if the scene is flat like a line there.
    pub(crate) fn new(
        space: &'a Space,
        extent: [f64; 2],
        (place, on_part): (ToPixels, bool),
        area: Area,
    ) -> Option<Self> {
        let lens = &space.lens;
        // The lens counts from the middle of the scene.
        let middle = ToPixels::scaled([1.; 2]).moved(extent.map(|side| side / 2.));
        let onto = place.after(&middle);
        let back = onto.back()?;
        let aside = ToPixels::scaled([1. / lens.projection; 2]).after(&back);
        let ([a, b, _], [d, e, _]) = (aside.across, aside.down);
        let width = Width::new(lens, (a * e - b * d).abs().sqrt());
        let mut sight = Self {
            lens,
            aside,
            width,
            planes: Vec::new(),
            parts: Vec::new(),
        };
        let light = back.area_of(&Block::around(area).area());
        let view = |near, far| Lens { near, far, ..*lens }.view(light.min, light.max);
        let Some(whole) = view(lens.near, lens.far) else {
            return Some(sight);
        };
        for (number, plane) in space.planes.iter().enumerate() {
            let Ok(Some(seen)) = whole.of(&plane.pose) else {
                continue;
            };
            let stand = Stand::new(lens, onto, &plane.pose, on_part);
            let first = sight.parts.len();
            let mut near = seen.nearest;
            loop {
                let far = near * STEP;
                let is_rest = far < seen.farthest && stand.rises(far, seen.farthest) < REST;
                let is_last = is_rest || far >= seen.farthest;
                let part = if is_last && near == seen.nearest {
                    Some(seen.clone())
                } else {
                    let far = if is_last { seen.farthest } else { far };
                    view(near, far).and_then(|view| view.of(&plane.pose).ok()?)
                };
                let part = part.map(|seen| stand.part(number, &seen, near, is_rest, width));
                sight.parts.push(part.unwrap_or(Part::nothing(number)));
                if is_last {
                    break;
                }
                near = far;
            }
            sight.planes.push(Seen {
                stand,
                nearest: seen.nearest,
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
        }
    }

    /// How often the image of a part can be halved without that being seen.
    pub(crate) fn hides(&self, part: usize) -> u32 {
        self.parts[part].hides(rays::count(self.lens, Quality::Finished))
    }

    /// Follow the rays of all pixels of a block. `parts` are those of this
    /// sight, some of them halved. `number` is the one of the album.
    pub(crate) fn follow(
        &self,
        works: &mut Works,
        parts: &[Flat<'_>],
        background: Option<Color>,
        (shown, quality): (Block, Quality),
        number: usize,
    ) -> Option<(Album, From)> {
        let rays = rays::rays(self.lens, quality);
        let (album, spots) = Album::new(works, self.lens, parts, rays.len() as u32)?;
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
        let mut about: Vec<_> = all.into_iter().map(|n| (n as f32).to_bits()).collect();
        let first = works.numbers.len();
        works.numbers.extend(&rays);
        let planes = works.numbers.len();
        let first_part = planes + self.planes.len() * 4;
        for plane in &self.planes {
            let first = first_part + plane.parts.start * 3;
            let last = plane.parts.len() - 1;
            works
                .numbers
                .extend(plane.stand.numbers(plane.nearest, first, last));
        }
        for (part, spot) in &spots.parts {
            works.numbers.extend(part.numbers(spot.as_ref()));
        }
        about.extend([
            u32::from(self.lens.radius > 0.),
            first as u32,
            rays.len() as u32,
            planes as u32,
            self.planes.len() as u32,
        ]);
        about.extend(spots.squares.map(|by| (by as f32).to_bits()));
        let mut numbers = About::default();
        numbers[..about.len()].copy_from_slice(&about);
        let work = works.add(Work {
            tool: Tool::Follow,
            size: shown.size,
            from: From::Album(number),
            other: None,
            about: numbers,
        });
        Some((album, work))
    }
}
