//! Brush marks: how strong their ink is at each pixel. That is worked out once
//! for all passes, and read at the centers of pixels like any color.
mod press;
mod strips;

use crate::{
    pixels::Block,
    sheet::{LONGEST, ROOM, Shelf, shelves},
    textures::Textures,
    works::{From, Tool, Work, Works, about},
};
use nothing_picture::{Bounds, Mark, Overlap, Place, Tone};
pub(crate) use press::{Press, TAKEN, TONE};
use std::ops::Range;

/// One corner of a triangle.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Corner {
    /// On its shelf, from -1 to 1 across and from 1 to -1 down.
    pub(crate) at: [f32; 2],
    /// In pixels of the artwork.
    pub(crate) artwork: [f32; 2],
}

/// How artwork is laid on the tone that is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Lay {
    /// Strips of it. The strongest tone stays.
    Strips,
    /// What goes on past the strips. It only shows where none of them lies.
    Beyond,
    Copies(Overlap),
}

/// The triangles of all marks of a window.
#[derive(Debug, Default)]
pub(crate) struct Laid {
    /// The corners of strips. Triangles share them where they meet.
    pub(crate) corners: Vec<Corner>,
    /// The numbers of the corners of each triangle.
    pub(crate) triangles: Vec<[u32; 3]>,
    /// Those of the last mark that come after all others of it.
    beyond: Vec<[u32; 3]>,
    /// Each copy has six corners of its own. `mark.wgsl` counts copies by them.
    pub(crate) copies: Vec<Corner>,
}

impl Laid {
    /// How many bytes it holds, and how many it has room for.
    pub(crate) fn bytes(&self) -> [usize; 2] {
        let lists = [
            bytes(&self.corners),
            bytes(&self.triangles),
            bytes(&self.beyond),
            bytes(&self.copies),
        ];
        [0, 1].map(|at| lists.iter().map(|bytes| bytes[at]).sum())
    }

    pub(crate) fn clear(&mut self) {
        self.corners.clear();
        self.triangles.clear();
        self.beyond.clear();
        self.copies.clear();
    }
}

/// How many bytes a list holds, and how many it has room for.
pub(crate) fn bytes<T>(list: &Vec<T>) -> [usize; 2] {
    [list.len(), list.capacity()].map(|count| size_of::<T>() * count)
}

/// Two triangles, from two corners at the top and two below.
fn quad<T: Copy>([a, b, c, d]: [T; 4]) -> [[T; 3]; 2] {
    [[a, b, c], [c, b, d]]
}

/// Triangles that are drawn at once.
#[derive(Debug, PartialEq)]
pub(crate) struct Call {
    /// Counts the triangles of strips, or the corners of copies.
    pub(crate) these: Range<u32>,
    pub(crate) lay: Lay,
    /// Counts the pixels that `Textures` holds.
    pub(crate) artwork: usize,
}

/// What lays the tones of all marks of a picture.
#[derive(Debug)]
pub(crate) struct Tones {
    /// What lays each mark.
    pub(crate) calls: Vec<Vec<Call>>,
    /// How many pixels each mark takes on its shelf.
    sizes: Vec<[u32; 2]>,
}

/// How many points of a pixel are looked at in a row. Copies are combined at
/// each point before they are averaged.
pub(crate) fn points(mark: &Mark, block: &Block) -> u32 {
    let doubles = ends_itself(mark)
        && block.size.iter().all(|side| side * 2 <= LONGEST)
        && block.count() <= ROOM;
    if doubles { 2 } else { 1 }
}

/// Make the tone of a mark that is seen on a block of pixels from what was laid
/// for it at several points of each.
pub(crate) fn finish(works: &mut Works, laid: From, mark: &Mark, block: Block) -> From {
    let points = points(mark, &block);
    match mark.tone {
        Tone::Scattered {
            overlap: Overlap::Accumulate,
            ..
        } => works.add(Work {
            tool: Tool::Cover,
            size: block.size,
            from: laid,
            other: None,
            about: about(&[points]),
        }),
        _ if points == 1 => laid,
        _ => {
            let here = Block {
                min: [0; 2],
                ..block
            };
            let there = Block {
                size: block.size.map(|side| side * points),
                ..here
            };
            // Two in a row are read at once, from the middle between them.
            works.gather((laid, there), here, [true; 2], &[([0.; 2], 1.)])
        }
    }
}

/// Whether the artwork says where a mark ends, and not its footprint.
pub(crate) fn ends_itself(mark: &Mark) -> bool {
    matches!(mark.tone, Tone::Scattered { .. })
}

impl Tones {
    /// Lay marks that stand somewhere and are seen on a block of pixels, side by
    /// side on a few shelves. Their triangles are added to those that are
    /// `laid` already.
    pub(crate) fn new(
        marks: &[(&Mark, Place, Block)],
        textures: &mut Textures,
        laid: &mut Laid,
    ) -> (Self, Vec<Shelf>) {
        let sizes = marks.iter().map(|(mark, _, block)| {
            let points = points(mark, block);
            block.size.map(|side| side * points)
        });
        let sizes: Vec<_> = sizes.collect();
        let shelves = shelves(sizes.iter().copied().enumerate().collect());
        let mut tones = Self {
            sizes,
            calls: marks.iter().map(|_| Vec::new()).collect(),
        };
        for shelf in &shelves {
            for &(number, at) in &shelf.boxes {
                let (mark, place, block) = &marks[number];
                let points = f64::from(points(mark, block));
                let by =
                    [0, 1].map(|axis| f64::from(at[axis]) - f64::from(block.min[axis]) * points);
                let on = On {
                    place: Place::scaled([points; 2]).after(place).moved(by),
                    area: Bounds {
                        min: at.map(f64::from),
                        max: [0, 1]
                            .map(|axis| f64::from(at[axis]) + f64::from(block.size[axis]) * points),
                    },
                    size: shelf.size.map(f64::from),
                };
                tones.calls[number] = lay(mark, &on, textures, laid);
            }
        }
        (tones, shelves)
    }

    /// The marks of a shelf, each with its corner and its size.
    pub(crate) fn boxes(&self, shelf: &Shelf) -> impl Iterator<Item = (usize, [u32; 2], [u32; 2])> {
        let boxes = shelf.boxes.iter();
        boxes.map(|&(number, at)| (number, at, self.sizes[number]))
    }
}

/// Add the triangles that lay a mark.
fn lay(mark: &Mark, on: &On, textures: &mut Textures, laid: &mut Laid) -> Vec<Call> {
    let mut calls = Vec::new();
    match &mark.tone {
        Tone::Bent(ribbons) => {
            laid.beyond.clear();
            let mut beyond = Vec::new();
            for ribbon in ribbons {
                let artwork = textures.want(&ribbon.artwork);
                let (from, past) = (laid.triangles.len(), laid.beyond.len());
                strips::cut(ribbon, on, laid);
                calls.push(Call {
                    these: from as u32..laid.triangles.len() as u32,
                    lay: Lay::Strips,
                    artwork,
                });
                beyond.push((past..laid.beyond.len(), artwork));
            }
            for (past, artwork) in beyond {
                let from = laid.triangles.len();
                laid.triangles.extend_from_slice(&laid.beyond[past]);
                calls.push(Call {
                    these: from as u32..laid.triangles.len() as u32,
                    lay: Lay::Beyond,
                    artwork,
                });
            }
        }
        Tone::Scattered {
            artwork,
            copies,
            overlap,
        } => {
            let [width, height] = artwork.size().map(f64::from);
            let from = laid.copies.len();
            for copy in copies.iter() {
                let place = on.place.after(copy);
                let corners = [[0., 0.], [width, 0.], [0., height], [width, height]];
                let points = corners.map(|corner| place.at(corner));
                // A copy that is squeezed to a line leaves nothing.
                if place.back().is_some() && on.sees(points) {
                    let corners = [0, 1, 2, 3].map(|at| on.corner(points[at], corners[at]));
                    laid.copies.extend(quad(corners).as_flattened());
                }
            }
            calls.push(Call {
                these: from as u32..laid.copies.len() as u32,
                lay: Lay::Copies(*overlap),
                artwork: textures.want(artwork),
            });
        }
    }
    calls.retain(|call| !call.these.is_empty());
    calls
}

/// Where a mark is laid on its shelf.
struct On {
    /// From the units of the mark to pixels of the shelf.
    place: Place,
    /// The pixels that the mark has there.
    area: Bounds,
    /// Of the shelf.
    size: [f64; 2],
}

impl On {
    /// A corner that shows a point of the artwork at one of the shelf.
    fn corner(&self, [x, y]: [f64; 2], artwork: [f64; 2]) -> Corner {
        Corner {
            at: [x / self.size[0] * 2. - 1., 1. - y / self.size[1] * 2.].map(|at| at as f32),
            artwork: artwork.map(|at| at as f32),
        }
    }

    /// Whether the box around some points of the shelf has any pixel of the
    /// mark.
    fn sees(&self, points: [[f64; 2]; 4]) -> bool {
        let mut around = Bounds::NOTHING;
        for point in points {
            around.meet(point);
        }
        !around.within(self.area).is_empty()
    }
}
