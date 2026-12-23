//! The images of all parts side by side on one texture, for a lens to read.
use super::part::Part;
use crate::{
    pixels::Block,
    sheet::{LONGEST, ROOM, Rows, Shelf},
    works::{About, From, Tool, Work, Works},
};
use nothing_picture::Lens;
use std::cmp::Reverse;

/// A texture has at most so many pixels, to keep memory for others.
const MOST: u64 = 4 * ROOM;

/// So many pixels around an image are empty, on the smallest copy that rays
/// read of it. So none of them reads another image.
const GAP: u32 = 2;

/// Without so many copies, single rays show.
const FEW: u32 = 4;

/// A part of a plane, painted flat.
pub(crate) struct Flat<'a> {
    pub(crate) part: &'a Part,
    /// A still and the pixels that it has, if something stands there.
    pub(crate) image: Option<(usize, Block)>,
}

/// Images side by side on one texture, with smaller and smaller copies of it.
/// The texture itself holds stored colors. The copies hold light if an open
/// lens reads them.
pub(crate) struct Album {
    pub(crate) size: [u32; 2],
    /// How many copies there are. Each is half as large as the one before.
    pub(crate) copies: u32,
    /// The works that lay images there: on the texture itself, and for an open
    /// lens on the first copy, too. The others are made from the last of these.
    pub(crate) shelves: Vec<Shelf>,
}

/// Where a lens finds everything on an album.
pub(super) struct Spots {
    /// Each part in pixels of the texture, and where that has it, if something
    /// stands on it.
    pub(super) parts: Vec<(Part, Option<Spot>)>,
    /// How far from each image the squares of its alpha are. Only light needs
    /// them.
    pub(super) squares: [u32; 2],
}

pub(super) struct Spot {
    pub(super) block: Block,
    /// How far all of the part was moved to get there.
    pub(super) by: [i32; 2],
}

/// An image on its way to an album.
struct Print {
    /// Counts all parts.
    part: usize,
    still: usize,
    image: Block,
    /// No ray reads the single pixels of what is far out of focus. Then only
    /// the copies have it, and it is halved so often for the first of them.
    hidden: u32,
    /// How many copies of the texture rays read for it.
    copies: u32,
}

impl Print {
    /// So many pixels of the image become one on the texture, across and down.
    fn side(&self) -> u32 {
        1 << self.hidden.saturating_sub(1)
    }

    /// Its pixels on the smallest copy.
    fn smallest(&self) -> Block {
        self.image.coarser(self.side() << self.copies)
    }

    /// How much of the texture it takes. It stands on whole pixels of the
    /// smallest copy.
    fn room(&self) -> [u32; 2] {
        (self.smallest().size).map(|side| (side + 2 * GAP) << self.copies)
    }

    /// A work that makes one pixel of so many, across and down, and where they
    /// would be if they weren't moved.
    fn lay(&self, tool: Tool, side: u32) -> (Work, Block) {
        let block = self.image.coarser(side);
        let first = |axis: usize| block.min[axis] * side as i32 - self.image.min[axis];
        let [width, height] = self.image.size;
        let numbers = [first(0) as u32, first(1) as u32, width, height, side];
        let mut about = About::default();
        about[..numbers.len()].copy_from_slice(&numbers);
        let work = Work {
            tool,
            size: block.size,
            from: From::Image(self.still),
            other: None,
            about,
        };
        (work, block)
    }
}

impl Album {
    /// Put the images of all parts on one texture, for so many rays from each
    /// pixel. `None` if it has no room for them.
    pub(super) fn new(
        works: &mut Works,
        lens: &Lens,
        flat: &[Flat<'_>],
        rays: u32,
    ) -> Option<(Self, Spots)> {
        let mut parts = Vec::new();
        let mut prints = Vec::new();
        for Flat { part, image } in flat {
            let hidden = part.hides(rays);
            let there = part.halved([hidden.saturating_sub(1); 2], lens);
            prints.extend(image.map(|(still, image)| Print {
                part: parts.len(),
                still,
                image,
                hidden,
                copies: there.halvings(rays),
            }));
            parts.push((there, None));
        }
        let light = lens.radius > 0.;
        let most = |prints: &[Print]| prints.iter().map(|it| it.copies).max().unwrap_or(0);
        let places = loop {
            if let Some(places) = Places::new(&mut prints, light) {
                break places;
            }
            // Only the far end of a plane needs very many, and that takes
            // hardly any of the picture.
            let fewer = most(&prints).checked_sub(1).filter(|fewer| *fewer >= FEW)?;
            for it in &mut prints {
                it.copies = it.copies.min(fewer);
            }
        };
        let (size, copies) = (places.size, most(&prints));
        for (it, corner) in prints.iter().zip(&places.corners) {
            let min = it.smallest().min.map(|at| at - GAP as i32);
            let by = [0, 1].map(|axis| corner[axis] as i32 - (min[axis] << it.copies));
            let block = it.image.coarser(it.side()).moved(by);
            parts[it.part].1 = Some(Spot { block, by });
        }

        let mut shelf = |copy: u32| {
            let squares = places.squares.map(|by| (by >> copy) as i32);
            let mut boxes = Vec::new();
            let is_read = |it: &&Print| match copy {
                0 => it.hidden == 0,
                _ => it.copies > 0,
            };
            for it in prints.iter().filter(is_read) {
                let mut lay = |tool, aside: [i32; 2]| {
                    let (work, block) = it.lay(tool, it.side() << copy);
                    works.list.push(work);
                    let by = parts[it.part].1.as_ref().map_or([0; 2], |spot| spot.by);
                    let at = |axis: usize| block.min[axis] + (by[axis] >> copy) + aside[axis];
                    boxes.push((works.list.len() - 1, [at(0) as u32, at(1) as u32]));
                };
                lay(if copy == 0 { Tool::Lay } else { Tool::LayLight }, [0; 2]);
                if light {
                    lay(Tool::LaySquares, squares);
                }
            }
            let size = size.map(|side| side >> copy);
            Shelf { size, boxes }
        };
        let mut shelves = vec![shelf(0)];
        if light && copies > 0 {
            shelves.push(shelf(1));
        }
        let album = Self {
            size,
            copies,
            shelves,
        };
        let squares = places.squares;
        Some((album, Spots { parts, squares }))
    }
}

/// Where images go on a texture.
struct Places {
    /// Of the room for each.
    corners: Vec<[u32; 2]>,
    /// The size of the texture.
    size: [u32; 2],
    /// If they hold light, there is room for all of them once more, so far away
    /// from the first one.
    squares: [u32; 2],
}

impl Places {
    /// Those of which rays read the smallest copies go first. `None` if a
    /// texture has too little room.
    fn new(prints: &mut [Print], light: bool) -> Option<Self> {
        prints.sort_by_key(|it| {
            let [width, height] = it.room();
            Reverse((it.copies, height, width, it.part))
        });
        let rooms = prints.iter().map(Print::room).collect::<Vec<_>>();
        let widest = rooms.iter().map(|&[width, _]| width).max().unwrap_or(0);
        let area = |&[width, height]: &[u32; 2]| u64::from(width) * u64::from(height);
        let across = (rooms.iter().map(area).sum::<u64>() * 5 / 4).isqrt() as u32;
        // Everything on the smallest copy has whole pixels there.
        let step = 1 << prints.first().map_or(0, |it| it.copies);
        let place = |across: u32, limit: [u32; 2]| {
            let mut rows = Rows::new([across.max(widest).min(limit[0]), limit[1]]);
            // What lies before one takes whole pixels of its copies, too.
            let corners: Option<Vec<_>> = rooms.iter().map(|room| rows.place(*room)).collect();
            Some((
                corners?,
                rows.size().map(|side| side.next_multiple_of(step)),
            ))
        };
        let half = LONGEST / 2;
        let places = if !light {
            let (corners, size) = place(across, [LONGEST; 2])?;
            Self {
                corners,
                size,
                squares: [0; 2],
            }
        } else if let Some((corners, [width, height])) = place(across * 7 / 5, [LONGEST, half]) {
            // The squares go beneath all of them.
            Self {
                corners,
                size: [width, height * 2],
                squares: [0, height],
            }
        } else {
            let (corners, [width, height]) = place(across, [half, LONGEST])?;
            Self {
                corners,
                size: [width * 2, height],
                squares: [width, 0],
            }
        };
        (area(&places.size) <= MOST).then_some(places)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prints(images: &[([i32; 2], [u32; 2], u32, u32)]) -> Vec<Print> {
        let one = |(part, &(min, size, hidden, copies))| Print {
            part,
            still: 0,
            image: Block { min, size },
            hidden,
            copies,
        };
        images.iter().enumerate().map(one).collect()
    }

    /// No ray reads the pixels of another image, on any copy.
    #[test]
    fn images_stay_apart_on_every_copy() {
        let mut random = 7_u32;
        let mut next = |below: u32| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 16) % below
        };
        for round in 0..200 {
            let most = round % 9;
            let images: Vec<_> = (0..1 + next(12))
                .map(|_| {
                    let min = [0; 2].map(|_: u32| next(900) as i32 - 450);
                    let size = [0; 2].map(|_: u32| 1 + next(600));
                    (min, size, next(4), next(most + 1))
                })
                .collect();
            for light in [false, true] {
                let mut prints = prints(&images);
                let places = Places::new(&mut prints, light).unwrap();
                // Each with the empty pixels that it needs around it.
                let mut taken = Vec::new();
                for (it, corner) in prints.iter().zip(&places.corners) {
                    let step = 1 << it.copies;
                    let size = it.smallest().size.map(|side| side * step);
                    for by in [[0; 2], places.squares] {
                        let at = [0, 1].map(|axis| corner[axis] + by[axis] + GAP * step);
                        assert!((0..2).all(|axis| at[axis] % step == 0));
                        assert!((0..2).all(|axis| {
                            at[axis] + size[axis] + GAP * step <= places.size[axis]
                        }));
                        taken.push((at, size, GAP * step));
                    }
                }
                if !light {
                    taken.dedup();
                }
                for (number, &(at, size, gap)) in taken.iter().enumerate() {
                    for &(other, others, its_gap) in &taken[..number] {
                        let gap = gap.max(its_gap);
                        let is_apart = (0..2).any(|axis| {
                            at[axis] >= other[axis] + others[axis] + gap
                                || other[axis] >= at[axis] + size[axis] + gap
                        });
                        assert!(is_apart, "{images:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn light_needs_twice_the_room() {
        let place = |sizes: &[[u32; 2]], light| {
            let images: Vec<_> = sizes.iter().map(|&size| ([0; 2], size, 0, 0)).collect();
            Places::new(&mut prints(&images), light)
        };
        let wide = [[3900, 2000], [3900, 1900]];
        assert_ne!(place(&wide, true).unwrap().squares[1], 0);
        // Tall ones have no room for others beneath them.
        let tall = [[2200, 4100], [900, 3000]];
        assert_eq!(place(&tall, true).unwrap().squares[1], 0);
        assert_eq!(place(&[], true).unwrap().size, [0; 2]);
        assert!(place(&[[5000, 5000]], false).is_some());
        assert!(place(&[[5000, 5000]], true).is_none());
    }
}
