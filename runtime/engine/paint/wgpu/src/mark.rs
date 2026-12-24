//! Brush marks: how strong their ink is at each pixel. That is worked out once
//! for all passes, and read at the centers of pixels like any color.
mod press;
mod strips;

use crate::{
    pixels::{Area, Block, ToPixels},
    sheet::{LONGEST, ROOM, Shelf, shelves},
    textures::Textures,
    works::{From, Tool, Work, Works, about},
};
use nothing_picture::{Mark, Overlap, Tone};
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

/// Triangles that are drawn at once.
#[derive(Debug, PartialEq)]
pub(crate) struct Call {
    pub(crate) corners: Range<u32>,
    pub(crate) lay: Lay,
    /// Counts the pixels that `Textures` holds.
    pub(crate) artwork: usize,
}

/// What lays the tones of all marks of a picture.
#[derive(Debug, Default)]
pub(crate) struct Tones {
    pub(crate) corners: Vec<Corner>,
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
    /// side on a few shelves.
    pub(crate) fn new(
        marks: &[(&Mark, ToPixels, Block)],
        textures: &mut Textures,
    ) -> (Self, Vec<Shelf>) {
        let sizes = marks.iter().map(|(mark, _, block)| {
            let points = points(mark, block);
            block.size.map(|side| side * points)
        });
        let sizes: Vec<_> = sizes.collect();
        let shelves = shelves(sizes.iter().copied().enumerate().collect());
        let mut tones = Self {
            sizes,
            corners: Vec::new(),
            calls: marks.iter().map(|_| Vec::new()).collect(),
        };
        for shelf in &shelves {
            for &(number, at) in &shelf.boxes {
                let (mark, place, block) = &marks[number];
                let points = f64::from(points(mark, block));
                let by =
                    [0, 1].map(|axis| f64::from(at[axis]) - f64::from(block.min[axis]) * points);
                let on = On {
                    place: ToPixels::scaled([points; 2]).after(place).moved(by),
                    area: Area {
                        min: at.map(f64::from),
                        max: [0, 1]
                            .map(|axis| f64::from(at[axis]) + f64::from(block.size[axis]) * points),
                    },
                    size: shelf.size.map(f64::from),
                };
                tones.calls[number] = tones.lay(mark, &on, textures);
            }
        }
        (tones, shelves)
    }

    /// The marks of a shelf, each with its corner and its size.
    pub(crate) fn boxes(&self, shelf: &Shelf) -> impl Iterator<Item = (usize, [u32; 2], [u32; 2])> {
        let boxes = shelf.boxes.iter();
        boxes.map(|&(number, at)| (number, at, self.sizes[number]))
    }

    fn lay(&mut self, mark: &Mark, on: &On, textures: &mut Textures) -> Vec<Call> {
        let mut calls = Vec::new();
        match &mark.tone {
            Tone::Bent(ribbons) => {
                let mut beyond = Vec::new();
                for ribbon in ribbons {
                    let artwork = textures.want(&ribbon.artwork);
                    let mut past = Vec::new();
                    let corners = &mut self.corners;
                    let from = corners.len() as u32;
                    strips::cut(ribbon, on, corners, &mut past);
                    calls.push(Call {
                        corners: from..corners.len() as u32,
                        lay: Lay::Strips,
                        artwork,
                    });
                    beyond.push((past, artwork));
                }
                for (past, artwork) in beyond {
                    let from = self.corners.len() as u32;
                    self.corners.extend(past);
                    calls.push(Call {
                        corners: from..self.corners.len() as u32,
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
                let from = self.corners.len() as u32;
                for copy in copies.iter() {
                    let place = on.place.stand(copy);
                    // A copy that is squeezed to a line leaves nothing.
                    if place.back().is_some() {
                        let corners = [[0., 0.], [width, 0.], [0., height], [width, height]];
                        let corners = corners.map(|corner| (place.at(corner), corner));
                        on.quad(corners, &mut self.corners);
                    }
                }
                calls.push(Call {
                    corners: from..self.corners.len() as u32,
                    lay: Lay::Copies(*overlap),
                    artwork: textures.want(artwork),
                });
            }
        }
        calls.retain(|call| !call.corners.is_empty());
        calls
    }
}

/// Where a mark is laid on its shelf.
struct On {
    /// From the units of the mark to pixels of the shelf.
    place: ToPixels,
    /// The pixels that the mark has there.
    area: Area,
    /// Of the shelf.
    size: [f64; 2],
}

impl On {
    /// Add four corners, two at the top and two below. Each is a point of the
    /// shelf and one of the artwork.
    fn quad(&self, corners: [([f64; 2], [f64; 2]); 4], to: &mut Vec<Corner>) {
        let mut around = Area::NOTHING;
        for (at, _) in corners {
            around.reach(at);
        }
        if around.within(self.area).is_empty() {
            return;
        }
        let corners = corners.map(|([x, y], artwork)| Corner {
            at: [x / self.size[0] * 2. - 1., 1. - y / self.size[1] * 2.].map(|at| at as f32),
            artwork: artwork.map(|at| at as f32),
        });
        let [a, b, c, d] = corners;
        to.extend([a, b, c, c, b, d]);
    }
}
