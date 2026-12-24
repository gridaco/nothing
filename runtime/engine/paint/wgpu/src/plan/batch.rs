//! Which stills are painted together, on the same sheet.
use super::{
    Plan, Source,
    order::{Run, Spot, order, taken},
};
use crate::{
    average::Quality,
    sheet::{Rows, Tiles, around},
};

/// A device paints so many corners at once, or those of a single pass.
const MOST: usize = 1 << 24;

/// Some stills whose images are painted at the same time.
#[derive(Debug)]
pub(crate) struct Batch {
    /// Each with its image.
    pub(crate) stills: Vec<(usize, usize)>,
    /// How many passes it takes to finish them.
    pub(crate) passes: usize,
    /// How the images of each sheet are laid out. All sheets have a tile for
    /// each pass that is painted at the same time.
    pub(crate) sheets: Vec<Tiles>,
    pub(crate) runs: Vec<Run>,
}

impl Batch {
    /// Finish with one pass. That is enough where no line splits a pixel.
    pub(crate) fn paint_once(&mut self) {
        self.passes = 1;
        self.divide(1);
    }

    /// Paint fewer passes at the same time if each takes so many corners. A
    /// device collects all triangles before it paints, and has only so much room
    /// for them.
    pub(crate) fn ease(&mut self, corners: usize) {
        let passes = MOST / corners.max(1);
        if passes < self.sheets[0].count as usize {
            self.divide(passes.max(1) as u32);
        }
    }

    /// Paint so many passes at the same time.
    fn divide(&mut self, count: u32) {
        for tiles in &mut self.sheets {
            *tiles = Tiles::new(tiles.size, count);
        }
    }
}

/// Divide the stills of one round that images have to be painted for. Where
/// each image goes is noted in `spots`.
pub(crate) fn batches(
    plan: &Plan<'_>,
    round: usize,
    quality: Quality,
    spots: &mut [Spot],
) -> Vec<Batch> {
    let mut batches = Vec::new();
    let mut waiting: Vec<_> = (plan.stills.iter().enumerate())
        .filter(|(_, still)| still.round == round)
        .filter_map(|(number, still)| {
            let passes = match still.source {
                Source::Piled(_) => 1,
                _ if still.rough => quality.rough_passes(),
                _ => quality.passes(),
            };
            Some((number, still.source.image()?, passes))
        })
        .collect();
    let size = |image: usize| taken(&plan.images[image].block);
    // Rows waste least when images of the same height follow each other.
    waiting.sort_by_key(|&(number, image, passes)| {
        let [width, height] = size(image);
        std::cmp::Reverse((passes, height, width, number))
    });
    while let Some(&(_, _, passes)) = waiting.first() {
        let together = waiting.iter().take_while(|(_, _, other)| *other == passes);
        let mut rows = Rows::new(around(together.map(|&(_, image, _)| size(image))));
        let (mut stills, mut images) = (Vec::new(), Vec::new());
        waiting.retain(|&(still, image, other)| {
            let spot = (other == passes).then(|| rows.place(size(image))).flatten();
            if let Some(at) = spot {
                spots[image] = Spot {
                    at,
                    root: image,
                    ..Spot::default()
                };
                stills.push((still, image));
                images.push(image);
            }
            spot.is_none()
        });
        let block = rows.size();
        let (count, room) = Tiles::fit(block, passes as u32);
        let order = order(&plan.images, images, block, room, spots);
        batches.push(Batch {
            stills,
            passes,
            sheets: (order.blocks.into_iter())
                .map(|block| Tiles::new(block, count))
                .collect(),
            runs: order.runs,
        });
    }
    batches
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_corners_leave_room_for_fewer_passes_at_once() {
        let mut batch = Batch {
            stills: Vec::new(),
            passes: 16,
            sheets: vec![Tiles::new([100; 2], 16); 2],
            runs: Vec::new(),
        };
        for (corners, count) in [(0, 16), (MOST / 16, 16), (MOST / 5, 5), (MOST * 3, 1)] {
            batch.ease(corners);
            assert_eq!(batch.passes, 16);
            assert_eq!(batch.sheets, [Tiles::new([100; 2], count); 2]);
        }
    }
}
