//! In which order images are painted, and where on their sheets.
//!
//! An image has to be painted before another one can show it, and both can't
//! be on the same sheet then. So what stands on the images of one sheet is
//! painted on the next sheet first. When that one is full, or when an image
//! needs what lies below it, the first sheet is painted up to there, and goes
//! on after what was missing.
use super::{Coat, Draw, Image, Lay, Step};
use crate::{pixels::Block, sheet::Rows};
use std::ops::Range;

/// Images whose steps are painted together, without a break.
#[derive(Debug, PartialEq)]
pub(crate) struct Run {
    /// The sheet of the images. The images that they show are on the next one,
    /// and what is below them on the one before.
    pub(crate) sheet: usize,
    /// Whether the sheet starts anew.
    pub(crate) fresh: bool,
    pub(crate) parts: Vec<(usize, Range<usize>)>,
}

/// Where an image is painted.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Spot {
    /// The corner of its block on the tile.
    pub(crate) at: [u32; 2],
    /// The image that shows it.
    pub(crate) below: usize,
    /// The image on the first sheet that shows it in the end, or itself.
    pub(crate) root: usize,
}

#[derive(Debug, Default)]
pub(crate) struct Order {
    pub(crate) runs: Vec<Run>,
    /// How large a block of images gets on each sheet.
    pub(crate) blocks: Vec<[u32; 2]>,
}

/// The pixels that an image takes on a sheet. Each pass moves it by a part of
/// a pixel to the right and down.
pub(crate) fn taken(block: &Block) -> [u32; 2] {
    block.size.map(|side| side + 1)
}

/// The image that a draw shows. No other one shows it.
fn shown(draw: &Draw<'_>) -> Option<usize> {
    match (draw.coat, draw.lay) {
        (Coat::Image(image), _) => Some(image),
        (Coat::Weight(weight), _) | (_, Lay::Rest(Some(weight))) => Some(weight.image),
        _ => None,
    }
}

/// The images of one sheet, and how far each of them is painted.
struct Sheet {
    images: Vec<(usize, usize)>,
    fresh: bool,
    /// How far they can be painted next, once the next sheet is ready.
    stops: Option<Vec<usize>>,
}

/// Order what it takes to paint some images that are on a sheet already.
/// Blocks on the other sheets have no more than `room`. Where each image goes
/// is noted in `spots`.
pub(crate) fn order(
    images: &[Image<'_>],
    first: Vec<usize>,
    block: [u32; 2],
    room: [u32; 2],
    spots: &mut [Spot],
) -> Order {
    let mut order = Order {
        runs: Vec::new(),
        blocks: vec![block],
    };
    let sheet = |images: Vec<usize>| Sheet {
        images: images.into_iter().map(|image| (image, 0)).collect(),
        fresh: true,
        stops: None,
    };
    let mut sheets = vec![sheet(first)];
    while let Some(mut here) = sheets.pop() {
        let depth = sheets.len();
        let Some(stops) = here.stops.take() else {
            let mut rows = Rows::new(room);
            let (shown, stops) = needed(images, &here.images, &mut rows, spots);
            here.stops = Some(stops);
            // What looks at a sheet that nothing is on yet has to find it
            // empty.
            if here.fresh && shown.iter().any(|&image| images[image].looks_down) {
                here.fresh = false;
                order.runs.push(Run {
                    sheet: depth,
                    fresh: true,
                    parts: Vec::new(),
                });
            }
            sheets.push(here);
            if !shown.is_empty() {
                order
                    .blocks
                    .resize(order.blocks.len().max(depth + 2), [0; 2]);
                let block = &mut order.blocks[depth + 1];
                *block = [0, 1].map(|axis| block[axis].max(rows.size()[axis]));
                sheets.push(sheet(shown));
            }
            continue;
        };
        let parts = here.images.iter().zip(&stops);
        order.runs.push(Run {
            sheet: depth,
            fresh: here.fresh,
            parts: parts
                .map(|(&(image, from), &to)| (image, from..to))
                .collect(),
        });
        for ((_, from), to) in here.images.iter_mut().zip(stops) {
            *from = to;
        }
        here.fresh = false;
        if (here.images.iter()).any(|&(image, from)| from < images[image].steps.len()) {
            sheets.push(here);
        }
    }
    order
}

/// Which images have to be painted next, and how far the ones that show them
/// can go on then.
fn needed(
    images: &[Image<'_>],
    here: &[(usize, usize)],
    rows: &mut Rows,
    spots: &mut [Spot],
) -> (Vec<usize>, Vec<usize>) {
    let mut needed = Vec::new();
    let mut full = false;
    let stops = here.iter().map(|&(image, from)| {
        let steps = &images[image].steps;
        for (at, step) in steps.iter().enumerate().skip(from) {
            let Step::Draw(draw) = step else {
                continue;
            };
            let Some(other) = shown(draw) else {
                continue;
            };
            let spot = match images[other].looks_down && at > from {
                true => None,
                false if full => None,
                false => {
                    let spot = rows.place(taken(&images[other].block));
                    full = spot.is_none();
                    spot
                }
            };
            let Some(spot) = spot else {
                return at;
            };
            spots[other] = Spot {
                at: spot,
                below: image,
                root: spots[image].root,
            };
            needed.push(other);
        }
        steps.len()
    });
    let stops = stops.collect();
    (needed, stops)
}

#[cfg(test)]
mod tests {
    use super::super::Form;
    use super::*;
    use nothing_picture::Bounds;

    fn draw<'a>(coat: Coat<'a>) -> Step<'a> {
        Step::Draw(Draw {
            form: Form::All,
            cut: Bounds::NOTHING,
            depth: 0,
            coat,
            tone: None,
            fade: 1.,
            lay: Lay::Replace,
        })
    }

    /// Images that show others, at random. The first ones stand on a texture.
    fn images(seed: u32) -> (Vec<Image<'static>>, Vec<usize>) {
        let mut random = seed;
        let mut next = |below: u32| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (random >> 16) % below
        };
        let first = 1 + next(3) as usize;
        let mut images: Vec<Image<'_>> = Vec::new();
        for number in 0..first + next(30) as usize {
            images.push(Image {
                block: Block {
                    min: [0; 2],
                    size: [5 + next(40), 5 + next(40)],
                },
                looks_down: number >= first && next(4) == 0,
                steps: Vec::new(),
            });
            for _ in 0..next(3) {
                images[number].steps.push(draw(Coat::Below));
            }
            if number >= first {
                let holder = &mut images[next(number as u32) as usize];
                holder.steps.push(draw(Coat::Image(number)));
            }
        }
        (images, (0..first).collect())
    }

    #[test]
    fn everything_is_painted_before_it_is_shown() {
        for seed in 0..500 {
            let (images, first) = images(seed);
            let mut spots = vec![Spot::default(); images.len()];
            let order = order(&images, first.clone(), [60, 200], [70, 60], &mut spots);
            // How far each image is, and which ones are on each sheet.
            let mut painted = vec![0; images.len()];
            let mut sheets: Vec<Vec<usize>> = vec![Vec::new(); order.blocks.len()];
            for run in &order.runs {
                if run.fresh {
                    sheets[run.sheet].clear();
                }
                for (image, steps) in &run.parts {
                    let about = &images[*image];
                    assert_eq!(steps.start, painted[*image], "no step is left out");
                    if steps.start == 0 {
                        sheets[run.sheet].push(*image);
                    }
                    assert!(sheets[run.sheet].contains(image));
                    if about.looks_down && steps.start == 0 {
                        // The next thing that is painted below is this image.
                        let below = spots[*image].below;
                        let there = &sheets[run.sheet - 1];
                        let empty = painted[below] == 0 && there.is_empty();
                        assert!(there.contains(&below) || empty);
                        let next = &images[below].steps[painted[below]];
                        assert!(
                            matches!(next, Step::Draw(draw) if shown(draw) == Some(*image)),
                            "{seed}"
                        );
                    }
                    for step in &about.steps[steps.clone()] {
                        if let Step::Draw(draw) = step
                            && let Some(other) = shown(draw)
                        {
                            assert!(sheets[run.sheet + 1].contains(&other));
                            assert_eq!(painted[other], images[other].steps.len());
                        }
                    }
                    painted[*image] = steps.end;
                }
            }
            for (image, about) in images.iter().enumerate() {
                assert_eq!(painted[image], about.steps.len(), "{seed}: {image}");
            }
        }
    }
}
