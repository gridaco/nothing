//! The images of all parts side by side on one texture, for a lens to read.
use super::part::Part;
use crate::{
    pixels::Block,
    sheet::{LONGEST, ROOM, Rows, Shelf},
    works::{About, From, Tool, Work, Works},
};
use nothing_picture::Lens;

/// A texture has at most so many pixels, to keep memory for others.
const MOST: u64 = 4 * ROOM;

/// So often an image can be halved on its way to the first copy.
const TOGETHER: u32 = 3;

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
}

impl Print {
    /// So many pixels of the image become one on the texture, across and down.
    fn side(&self) -> u32 {
        1 << self.hidden.saturating_sub(1)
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
            let hidden = part.hides(rays).min(TOGETHER);
            prints.extend(image.map(|(still, image)| Print {
                part: parts.len(),
                still,
                image,
                hidden,
            }));
            parts.push((part.halved([hidden.saturating_sub(1); 2], lens), None));
        }
        let copies = prints.iter().map(|it| parts[it.part].0.halvings(rays));
        let copies = copies.max().unwrap_or(0);

        // Each stands on whole pixels of the smallest copy, with two empty ones
        // around it, so that none of them reads another one.
        let step = 1 << copies;
        let gap = 2 * step;
        let boxes = |it: &Print| it.image.coarser(it.side() * step);
        prints.sort_by_key(|it| {
            let [width, height] = boxes(it).size;
            std::cmp::Reverse((height, width, it.part))
        });
        let sizes = prints
            .iter()
            .map(|it| boxes(it).size.map(|side| side * step + gap));
        let light = lens.radius > 0.;
        let places = Places::new(&sizes.collect::<Vec<_>>(), light, LONGEST - gap)?;
        let size = places.size.map(|side| side + gap);
        if u64::from(size[0]) * u64::from(size[1]) > MOST {
            return None;
        }
        for (it, corner) in prints.iter().zip(&places.corners) {
            let min = boxes(it).min;
            let by = [0, 1].map(|axis| (corner[axis] + gap) as i32 - min[axis] * step as i32);
            let block = it.image.coarser(it.side()).moved(by);
            parts[it.part].1 = Some(Spot { block, by });
        }

        let mut shelf = |copy: u32| {
            let squares = places.squares.map(|by| (by >> copy) as i32);
            let mut boxes = Vec::new();
            for it in prints.iter().filter(|it| copy > 0 || it.hidden == 0) {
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

/// Where boxes go on a texture.
struct Places {
    corners: Vec<[u32; 2]>,
    /// How much of the texture they take.
    size: [u32; 2],
    /// If they hold light, there is room for all of them once more, so far away
    /// from the first one.
    squares: [u32; 2],
}

impl Places {
    /// The sides of the texture are at most so long. `None` if that isn't
    /// enough.
    fn new(boxes: &[[u32; 2]], light: bool, most: u32) -> Option<Self> {
        let widest = boxes.iter().map(|&[width, _]| width).max().unwrap_or(0);
        let area = |&[width, height]: &[u32; 2]| u64::from(width) * u64::from(height);
        let area = boxes.iter().map(area).sum::<u64>();
        let place = |across: u32, limit: [u32; 2]| {
            let mut rows = Rows::new([across.max(widest).min(limit[0]), limit[1]]);
            let corners: Option<Vec<_>> = boxes.iter().map(|size| rows.place(*size)).collect();
            Some((corners?, rows.size()))
        };
        let across = (area * 5 / 4).isqrt() as u32;
        if !light {
            let (corners, size) = place(across, [most; 2])?;
            return Some(Self {
                corners,
                size,
                squares: [0; 2],
            });
        }
        // Beneath all of them, or beside them.
        let half = most / 2;
        if let Some((corners, [width, height])) = place(across * 7 / 5, [most, half]) {
            return Some(Self {
                corners,
                size: [width, height * 2],
                squares: [0, height],
            });
        }
        let (corners, [width, height]) = place(across, [half, most])?;
        Some(Self {
            corners,
            size: [width * 2, height],
            squares: [width, 0],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_has_room_for_its_squares() {
        let free = |boxes: &[[u32; 2]], light| {
            let places = Places::new(boxes, light, 8000)?;
            let all = places.corners.iter().zip(boxes);
            let mut taken = Vec::new();
            for (&[x, y], &[width, height]) in all {
                for by in [[0; 2], places.squares] {
                    taken.push([x + by[0], y + by[1], x + by[0] + width, y + by[1] + height]);
                }
            }
            if !light {
                taken.dedup();
            }
            for (at, a) in taken.iter().enumerate() {
                assert!(a[2] <= places.size[0] && a[3] <= places.size[1]);
                for b in &taken[..at] {
                    let apart = (0..2).any(|axis| a[axis] >= b[axis + 2] || b[axis] >= a[axis + 2]);
                    assert!(apart, "{a:?} {b:?}");
                }
            }
            Some(places)
        };
        let wide = [[3900, 2200], [3900, 2100], [600, 500]];
        let tall = [[2200, 4100], [900, 3000]];
        for boxes in [&wide[..], &tall[..], &[]] {
            free(boxes, false).unwrap();
            free(boxes, true).unwrap();
        }
        // Tall ones have no room for others beneath them.
        assert_eq!(free(&tall, true).unwrap().squares[1], 0);
        assert!(free(&[[7000, 7000]], false).is_some());
        assert!(free(&[[7000, 7000]], true).is_none());
    }
}
