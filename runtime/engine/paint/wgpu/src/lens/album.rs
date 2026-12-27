//! The images of all parts side by side on one texture, for a lens to read.
use super::part::{Part, Width};
use crate::{
    pixels::Block,
    sheet::{self, LONGEST, Rows, Shelf},
    works::{From, Tool, Work, Works, about, bits},
};
use nothing_picture::Lens;
use std::cmp::Reverse;

/// So many pixels around an image are empty, on the smallest copy that rays
/// read of it. So none of them reads another image.
const GAP: u32 = 2;

/// Copies that hold light spread an image by at most so many of its pixels.
pub(super) const REACH: f64 = 2.;

/// Without so many copies, single rays show.
const FEW: u32 = 4;

/// A pixel averages at most so many others at once, across and down. It could
/// keep a device busy for too long with more.
const AT_ONCE: u32 = 16;

/// A part of a plane, painted flat.
#[derive(Debug)]
pub(crate) struct Flat<'a> {
    pub(crate) part: &'a Part,
    /// The still that shows it, if something stands there.
    pub(crate) still: Option<usize>,
    /// How often that is halved, across and down.
    pub(crate) halved: u32,
}

/// Images side by side on one texture, with smaller and smaller copies of it.
/// The texture itself holds stored colors. The copies hold light if an open
/// lens reads them.
pub(crate) struct Album {
    pub(crate) size: [u32; 2],
    /// How many copies there are. Each is half as large as the one before.
    pub(crate) copies: u32,
    /// Works that have to be done before those.
    pub(crate) before: Vec<Shelf>,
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
    /// Whether only copies of the image are there.
    pub(super) is_hidden: bool,
}

/// An image on its way to an album. Everything is in the pixels of its part.
struct Print {
    /// Counts all parts.
    part: usize,
    still: usize,
    image: Block,
    /// How often the still is halved. So only copies have it.
    halved: u32,
    /// Where it shows something. Copies that hold light spread it a little.
    shows: Block,
    /// Where those read it, see [`taps`].
    taps: [f64; 2],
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
        self.shows.coarser(self.side() << self.copies)
    }

    /// How much of the texture it takes. It stands on whole pixels of the
    /// smallest copy.
    fn room(&self) -> [u32; 2] {
        (self.smallest().size).map(|side| (side + 2 * GAP) << self.copies)
    }

    /// Make one pixel of so many, across and down. Says where they would be if
    /// they weren't moved. What has to be done first goes to `before`.
    fn lay(
        &self,
        works: &mut Works,
        before: &mut Vec<(usize, [u32; 2])>,
        (tool, side): (Tool, u32),
    ) -> (usize, Block) {
        // In the pixels of the still.
        let [image, shows] = [self.image, self.shows].map(|it| it.coarser(1 << self.halved));
        let side = side >> self.halved;
        let mut add = |tool, (from, image): (From, Block), shows: Block, side: u32| {
            let block = shows.coarser(side);
            let first = |axis: usize| block.min[axis] * side as i32 - image.min[axis];
            let [x, y] = [first(0), first(1)].map(|at| at as u32);
            let [width, height] = image.size;
            let [aside, apart] = self.taps.map(bits);
            works.list.push(Work {
                tool,
                size: block.size,
                from,
                other: None,
                about: about(&[x, y, width, height, side, aside, apart]),
            });
            (works.list.len() - 1, block)
        };
        let image = (From::Image(self.still), image);
        let (work, block) = add(tool, image, shows, side.min(AT_ONCE));
        if side <= AT_ONCE {
            return (work, block);
        }
        before.push((work, block.size));
        add(Tool::Lay, (From::Work(work), block), block, side / AT_ONCE)
    }
}

/// Where a copy reads an image to have all that lies beneath a pixel of the
/// picture: how far aside from the middle of each pixel, and how far from there
/// to all sides. `beneath` is how many pixels lie there. This way a point spreads
/// just as far as if they had been averaged.
fn taps(beneath: f64) -> [f64; 2] {
    // By how much more than a pixel of the image does by itself, as the average
    // of all squared distances. A point that is read between two pixels, so far
    // aside from the middle of one, spreads by `aside * (1 - aside)`.
    let more = (beneath - 1.).max(0.) / 12.;
    if more <= 0.25 {
        [0.5 - (0.25 - more).sqrt(), 0.]
    } else {
        [0.5, (0.5 + (more - 0.25) / 2.).min(1.)]
    }
}

impl Album {
    /// Put the images of all parts on one texture, for so many rays from each
    /// pixel. `None` if they don't fit on one with `most` pixels.
    pub(super) fn new(
        works: &mut Works,
        (lens, width): (&Lens, &Width),
        (flat, blocks): (&[Flat<'_>], &[Block]),
        (rays, most): (u32, u64),
    ) -> Option<(Self, Spots)> {
        let light = lens.radius > 0.;
        let mut parts = Vec::new();
        let mut prints = Vec::new();
        for flat in flat {
            let &Flat { part, halved, .. } = flat;
            let hidden = part.hides(rays);
            let there = part.halved([hidden.saturating_sub(1); 2], lens);
            let copies = there.halvings(rays);
            let taps = taps(part.beneath(width) / f64::from(1_u32 << (2 * halved)));
            let reach = if light && copies > 0 {
                (taps.iter().sum::<f64>().ceil() as i32) << halved
            } else {
                0
            };
            prints.extend(flat.still.map(|still| {
                let image = blocks[still].finer(1 << halved);
                Print {
                    part: parts.len(),
                    still,
                    image,
                    halved,
                    shows: image.grown([reach; 2], [reach; 2]),
                    taps,
                    hidden,
                    copies,
                }
            }));
            parts.push((there, None));
        }
        let needed = |prints: &[Print]| prints.iter().map(|it| it.copies).max().unwrap_or(0);
        let places = loop {
            let places = Places::new(&mut prints, light);
            if let Some(places) = places.filter(|it| area(&it.size) <= most) {
                break places;
            }
            // Only the far end of a plane needs very many, and that takes
            // hardly any of the picture.
            let fewer = needed(&prints)
                .checked_sub(1)
                .filter(|fewer| *fewer >= FEW)?;
            for it in &mut prints {
                it.copies = it.copies.min(fewer);
            }
        };
        let (size, copies) = (places.size, needed(&prints));
        for (it, corner) in prints.iter().zip(&places.corners) {
            let min = it.smallest().min.map(|at| at - GAP as i32);
            let by = [0, 1].map(|axis| corner[axis] as i32 - (min[axis] << it.copies));
            let block = it.shows.coarser(it.side()).moved(by);
            parts[it.part].1 = Some(Spot {
                block,
                by,
                is_hidden: it.hidden > 0,
            });
        }

        let mut before = Vec::new();
        let mut shelf = |copy: u32| {
            let squares = places.squares.map(|by| (by >> copy) as i32);
            let mut boxes = Vec::new();
            let is_read = |it: &&Print| match copy {
                0 => it.hidden == 0,
                _ => it.copies > 0,
            };
            for it in prints.iter().filter(is_read) {
                let mut lay = |tool, aside: [i32; 2]| {
                    let (work, block) = it.lay(works, &mut before, (tool, it.side() << copy));
                    let by = parts[it.part].1.as_ref().map_or([0; 2], |spot| spot.by);
                    let at = |axis: usize| block.min[axis] + (by[axis] >> copy) + aside[axis];
                    boxes.push((work, [at(0) as u32, at(1) as u32]));
                };
                lay(if copy == 0 { Tool::Lay } else { Tool::LayLight }, [0; 2]);
                if light && copy > 0 {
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
            before: sheet::shelves(before),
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

fn area(&[width, height]: &[u32; 2]) -> u64 {
    u64::from(width) * u64::from(height)
}

impl Places {
    /// Those of which rays read the smallest copies go first. `None` if the
    /// texture would be too long.
    fn new(prints: &mut [Print], light: bool) -> Option<Self> {
        prints.sort_by_key(|it| {
            let [width, height] = it.room();
            Reverse((it.copies, height, width, it.part))
        });
        let rooms = prints.iter().map(Print::room).collect::<Vec<_>>();
        let widest = rooms.iter().map(|&[width, _]| width).max().unwrap_or(0);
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
        Some(if !light {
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
        })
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
            halved: 0,
            shows: Block { min, size },
            taps: [0.; 2],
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

    /// Copies show what lies beneath a pixel of the picture as if that had been
    /// averaged, so a point spreads just as far.
    #[test]
    fn copies_read_all_that_lies_beneath_a_pixel() {
        for beneath in [0.3, 1., 1.3, 2.5, 4., 6., 11., 16.] {
            let [aside, apart] = taps(beneath);
            let mut spread = 1. / 12.;
            for at in [aside - apart, aside + apart] {
                let share = at - at.floor();
                for (pixel, part) in [(at.floor(), 1. - share), (at.floor() + 1., share)] {
                    spread += part / 2. * (pixel - aside).powi(2);
                }
            }
            let exact = f64::max(beneath, 1.) / 12.;
            assert!((spread - exact).abs() < 1e-9, "{beneath}: {spread} {exact}");
        }
        // It never reads farther away than that.
        assert_eq!(taps(1e9), [0.5, 1.]);
    }

    /// No pixel averages too many others at once, and none is lost or counted
    /// twice.
    #[test]
    fn small_copies_are_laid_in_two_steps() {
        for (min, size) in [([-37, 12], [300, 700]), ([5, -900], [1025, 3])] {
            for side in [1, 2, 8, 16, 32, 128, 256] {
                let mut print = prints(&[(min, size, 0, 0)]).remove(0);
                print.shows = print.image.grown([2; 2], [2; 2]);
                let (mut works, mut before) = (Works::default(), Vec::new());
                let (last, block) = print.lay(&mut works, &mut before, (Tool::LayLight, side));
                assert_eq!(block, print.shows.coarser(side));
                assert_eq!(works.list[last].size, block.size);
                assert_eq!(
                    (last, before.len()),
                    if side > 16 { (1, 1) } else { (0, 0) }
                );

                // From a pixel of the last one to those of the image that it
                // averages.
                for axis in 0..2 {
                    let (mut first, mut count) = (0, 1);
                    for work in works.list.iter().rev() {
                        let side = work.about[4];
                        assert!(side <= AT_ONCE);
                        first = work.about[axis] as i32 + first * side as i32;
                        count *= side;
                    }
                    let from = print.image.min[axis] + first;
                    assert_eq!((from, count), (block.min[axis] * side as i32, side));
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
