//! Blurs, shadows and what is behind glass: everything that works on light.
mod kernel;

use crate::{
    pixels::{Area, Block, Growth, ToPixels},
    plan::nodes::End,
    works::{About, From, Tool, Work, Works},
};
pub(crate) use kernel::Spread;
use kernel::{GROWS, half_taps, line, pairs};
use nothing_picture::{Effect, Shadow};

/// How far a shadow falls, in pixels.
pub(crate) fn falls(shadow: &Shadow, place: &ToPixels) -> [f64; 2] {
    let [x, y] = shadow.offset.map(f64::from);
    [place.across, place.down].map(|[a, b, _]| a * x + b * y)
}

/// Where the shadow of something falls.
pub(crate) fn cast(area: Area, shadow: &Shadow, place: &ToPixels) -> Area {
    area.grown(Spread::new(shadow.sigma, place).reach())
        .moved(falls(shadow, place))
}

/// Whether an effect leaves everything as it is.
fn is_idle(effect: &Effect) -> bool {
    match effect {
        Effect::Blur { sigma } => *sigma == 0.,
        Effect::DropShadow(shadow) | Effect::InnerShadow(shadow) => shadow.color.alpha == 0.,
    }
}

/// The effects, unless none of them changes anything.
pub(crate) fn busy(effects: &[Effect]) -> &[Effect] {
    if effects.iter().all(is_idle) {
        &[]
    } else {
        effects
    }
}

/// How much farther an effect paints than the image it changes.
pub(crate) fn spreads(effect: &Effect, place: &ToPixels) -> Growth {
    match effect {
        Effect::Blur { sigma } => Spread::new(*sigma, place).reach(),
        Effect::DropShadow(shadow) => around(
            Spread::new(shadow.sigma, place).reach(),
            falls(shadow, place),
        ),
        Effect::InnerShadow(_) => Growth::default(),
    }
}

/// How much farther an effect reads than it is seen.
pub(crate) fn reads(effect: &Effect, place: &ToPixels) -> Growth {
    reads_by(effect, place, Spread::reach)
}

/// The same as the description has it.
pub(crate) fn may_read(effect: &Effect, place: &ToPixels) -> Growth {
    reads_by(effect, place, Spread::deviations)
}

fn reads_by(effect: &Effect, place: &ToPixels, reach: fn(&Spread) -> Growth) -> Growth {
    match effect {
        Effect::Blur { sigma } => reach(&Spread::new(*sigma, place)),
        Effect::DropShadow(shadow) | Effect::InnerShadow(shadow) => around(
            reach(&Spread::new(shadow.sigma, place)),
            falls(shadow, place).map(|by| -by),
        ),
    }
}

/// How much farther something soft goes than what it is made of, when both
/// count and it has been moved.
fn around(reach: Growth, by: [f64; 2]) -> Growth {
    let Growth { min, max } = moved(reach, by);
    Growth {
        min: min.map(|by| by.max(0.)),
        max: max.map(|by| by.max(0.)),
    }
}

/// How much farther away than a soft shadow lies what casts it.
pub(crate) fn casts(spread: &Spread, by: [f64; 2]) -> Growth {
    moved(spread.reach(), by.map(|by| -by))
}

fn moved(reach: Growth, by: [f64; 2]) -> Growth {
    // A shadow between two pixels takes some of both.
    let part = by.map(|by| f64::from(u8::from(by.fract() != 0.)));
    Growth {
        min: [0, 1].map(|axis| reach.min[axis] - by[axis] + part[axis]),
        max: [0, 1].map(|axis| reach.max[axis] + by[axis] + part[axis]),
    }
}

/// Pixels that a work can read. Around them everything is see-through.
#[derive(Clone, Copy)]
struct Image {
    from: From,
    block: Block,
    /// Whether its colors are stored ones, and not light.
    stored: bool,
}

/// An image that was softened, but is still small.
struct Soft {
    from: From,
    /// In its own pixels.
    block: Block,
    halved: [u32; 2],
}

/// What effects leave of the image that was painted for a still.
pub(crate) fn changed(
    works: &mut Works,
    (still, image): (usize, Block),
    effects: &[Effect],
    place: &ToPixels,
    shown: Block,
) -> From {
    // What each effect has to leave for those after it, and how far the image
    // has spread by then.
    let mut needed = vec![shown.area()];
    for effect in effects.iter().skip(1).rev() {
        needed.push(needed[needed.len() - 1].grown(reads(effect, place)));
    }
    let mut spread = image.area();
    let mut image = Image {
        from: From::Image(still),
        block: image,
        stored: true,
    };
    for (at, effect) in effects.iter().enumerate() {
        let last = at + 1 == effects.len();
        spread = spread.grown(spreads(effect, place));
        let block = if last {
            shown
        } else {
            near(
                Block::around(needed[effects.len() - 1 - at]),
                Block::around(spread),
            )
        };
        let (sigma, by, tool, color) = match effect {
            Effect::Blur { sigma } => (*sigma, [0.; 2], Tool::Grow, [0.; 4]),
            Effect::DropShadow(shadow) => {
                let by = falls(shadow, place);
                (shadow.sigma, by, Tool::Drop, light(shadow))
            }
            Effect::InnerShadow(shadow) => {
                let by = falls(shadow, place);
                (shadow.sigma, by, Tool::Shade, light(shadow))
            }
        };
        let spread = Spread::new(sigma, place);
        let soft = soften(works, &image, &spread, by, block, None);
        image = Image {
            from: finish(works, tool, &soft, &image, color, block, last),
            block,
            stored: false,
        };
    }
    image.from
}

/// The soft shadow of what was painted for a still. Only its alpha counts.
pub(crate) fn shadow(
    works: &mut Works,
    (still, image): (usize, Block),
    spread: &Spread,
    by: [f64; 2],
    shown: Block,
) -> From {
    let image = Image {
        from: From::Image(still),
        block: image,
        stored: true,
    };
    let soft = soften(works, &image, spread, by, shown, None);
    finish(works, Tool::Grow, &soft, &image, [0.; 4], shown, true)
}

/// What glass shows of what was painted for a still. So far away from each
/// pixel the still says how much of it lies in the glass, unless all do.
pub(crate) fn behind(
    works: &mut Works,
    (still, image): (usize, Block),
    spread: &Spread,
    end: Option<&End>,
    covers: Option<[i32; 2]>,
    shown: Block,
) -> From {
    let image = Image {
        from: From::Image(still),
        block: image,
        stored: true,
    };
    let soft = soften(works, &image, spread, [0.; 2], shown, end);
    let (tool, [x, y]) = match covers {
        Some(away) => (Tool::Within, away.map(|by| by as f32)),
        None => (Tool::Grow, [0.; 2]),
    };
    finish(works, tool, &soft, &image, [x, y, 0., 0.], shown, true)
}

/// A shadow's color as light. Its alpha stays apart.
fn light(shadow: &Shadow) -> [f32; 4] {
    let color = &shadow.color;
    let light = |stored: f32| {
        if stored <= 0.04045 {
            stored / 12.92
        } else {
            ((stored + 0.055) / 1.055).powf(2.4)
        }
    };
    [
        light(color.red),
        light(color.green),
        light(color.blue),
        color.alpha,
    ]
}

/// Soften an image and move it. What is `shown` of it can be grown from what
/// this leaves.
fn soften(
    works: &mut Works,
    image: &Image,
    spread: &Spread,
    by: [f64; 2],
    shown: Block,
    end: Option<&End>,
) -> Soft {
    let kernel = spread.kernel();
    let times = kernel.halved;
    let middle = [0, 1].map(|axis| -by[axis] / f64::from(1_u32 << times[axis]));
    let (left, columns) = line(kernel.across, middle[0]);
    let (top, rows) = line(kernel.down, middle[1]);
    let right = left + columns.len() as i32 - 1;
    let bottom = top + rows.len() as i32 - 1;
    let slanted = |row: i32| (f64::from(row) - middle[1]) * kernel.slant;
    let slants = [slanted(top), slanted(bottom)];
    let aside = [
        slants[0].min(slants[1]).floor() as i32,
        slants[0].max(slants[1]).ceil() as i32,
    ];

    // Which pixels each step has to leave, from the last one back.
    let grows = times.map(|times| if times > 0 { GROWS } else { 0 });
    let soft = shown.halved(times).grown(grows, grows);
    let across = soft.grown([-aside[0], -top], [aside[1], bottom]);
    let small = across.grown([-left, 0], [right, 0]);
    let steps = times[0].max(times[1]).max(1);
    let halves = |step: u32| times.map(|times| step < times);
    let mut blocks = vec![small];
    for step in (1..steps).rev() {
        let [wide, high] = halves(step).map(i32::from);
        let block = blocks[blocks.len() - 1].doubled(halves(step));
        blocks.push(block.grown([wide, high], [wide, high]));
    }
    let mut full = image.block;
    let mut within = |block: Block, spreads: &dyn Fn(Block) -> Block| {
        full = spreads(full);
        if end.is_some() {
            block
        } else {
            near(block, full)
        }
    };

    let mut here = blocks.pop().unwrap_or(small);
    let halve = |halves: [bool; 2]| {
        move |full: Block| {
            let [wide, high] = halves.map(i32::from);
            full.halved(halves.map(u32::from))
                .grown([wide, high], [wide, high])
        }
    };
    here = within(here, &halve(halves(0)));
    let mut from = works.add(Work {
        tool: Tool::Light,
        size: here.size,
        from: image.from,
        other: None,
        about: to_light(image, here, halves(0), end),
    });
    for step in 1..steps {
        let next = within(blocks.pop().unwrap_or(small), &halve(halves(step)));
        from = gather(
            works,
            (from, here),
            next,
            halves(step),
            &half_taps(halves(step)),
        );
        here = next;
    }
    if columns.len() > 1 || left != 0 {
        let next = within(across, &|full| full.grown([right, 0], [-left, 0]));
        let taps = pairs(left, &columns).map(|(at, share)| ([at, 0.], share));
        from = gather(
            works,
            (from, here),
            next,
            [false; 2],
            &taps.collect::<Vec<_>>(),
        );
        here = next;
    }
    if rows.len() > 1 || top != 0 {
        let next = within(soft, &|full| {
            full.grown([aside[1], bottom], [-aside[0], -top])
        });
        let taps: Vec<_> = if kernel.slant == 0. {
            pairs(top, &rows)
                .map(|(at, share)| ([0., at], share))
                .collect()
        } else {
            (top..)
                .zip(&rows)
                .map(|(row, &share)| ([slanted(row), f64::from(row)], share))
                .collect()
        };
        from = gather(works, (from, here), next, [false; 2], &taps);
        here = next;
    }
    Soft {
        from,
        block: here,
        halved: times,
    }
}

/// The part of a block that can hold something, with a row of empty pixels
/// around it. Whatever lies farther away reads those.
fn near(block: Block, full: Block) -> Block {
    let full = full.grown([1; 2], [1; 2]);
    let both = block.within(full);
    if both.is_empty() {
        // One of the empty ones.
        return Block {
            size: [1; 2],
            ..full
        };
    }
    both
}

fn number(number: f64) -> u32 {
    (number as f32).to_bits()
}

/// Lay out the numbers of a shader one after another.
fn about(numbers: &[u32]) -> About {
    let mut about = About::default();
    about[..numbers.len()].copy_from_slice(numbers);
    about
}

/// See `Light` in `soften.wgsl`.
fn to_light(image: &Image, here: Block, halves: [bool; 2], end: Option<&End>) -> About {
    let step = halves.map(|halves| 1 + i32::from(halves));
    let first = [0, 1].map(|axis| here.min[axis] * step[axis] - image.block.min[axis]);
    let mut all = vec![
        first[0] as u32,
        first[1] as u32,
        step[0] as u32,
        step[1] as u32,
        image.block.size[0],
        image.block.size[1],
        u32::from(image.stored),
    ];
    if let Some((there, back, inner)) = end.and_then(|end| inside(end, image.block)) {
        all.push(1);
        let ways = [back.columns(), there.columns()];
        let corners = [inner.min, inner.max];
        let numbers = ways.as_flattened().iter().chain(&corners).flatten();
        all.extend(numbers.map(|&part| number(part)));
    }
    about(&all)
}

/// The way from the units of an end to the pixels of a block, and back. With
/// the box of those units that lie in the middle of a pixel, or farther in,
/// where the end cuts no pixel into parts.
fn inside(end: &End, block: Block) -> Option<(ToPixels, ToPixels, Area)> {
    let there = end.place.moved(block.min.map(|min| -f64::from(min)));
    let back = there.back()?;
    let inner = if there.is_upright() {
        let pixels = there.area_of(&end.area);
        back.area_of(&Area {
            min: pixels.min.map(|at| at.ceil() + 0.5),
            max: pixels.max.map(|at| at.floor() - 0.5),
        })
    } else {
        // No pixel is longer than that from its middle to a corner, and back
        // again on the other side.
        let [[a, d], [b, e], _] = there.columns();
        let pixel = [a.hypot(d), b.hypot(e)].map(|long| -1. / long);
        end.area.grown(Growth {
            min: pixel,
            max: pixel,
        })
    };
    // Something may be thinner than a pixel.
    let middle = [0, 1].map(|axis| (end.area.min[axis] + end.area.max[axis]) / 2.);
    let pick = |axis: usize, side: f64| {
        if inner.min[axis] <= inner.max[axis] {
            side
        } else {
            middle[axis]
        }
    };
    let inner = Area {
        min: [0, 1].map(|axis| pick(axis, inner.min[axis])),
        max: [0, 1].map(|axis| pick(axis, inner.max[axis])),
    };
    Some((there, back, inner))
}

/// See `Gather` in `soften.wgsl`.
fn gather(
    works: &mut Works,
    (from, read): (From, Block),
    here: Block,
    halves: [bool; 2],
    taps: &[([f64; 2], f64)],
) -> From {
    let first = works.numbers.len() as u32;
    let tap = |&([x, y], share): &([f64; 2], f64)| [x, y, share, 0.].map(|n| n as f32);
    works.numbers.extend(taps.iter().map(tap));
    let scale = halves.map(|halves| if halves { 2. } else { 1. });
    let offset =
        [0, 1].map(|axis| f64::from(here.min[axis]) * scale[axis] - f64::from(read.min[axis]));
    let numbers = [scale, offset].concat();
    let mut all: Vec<_> = numbers.into_iter().map(number).collect();
    all.extend(middles(read).map(number));
    all.extend([first, taps.len() as u32]);
    works.add(Work {
        tool: Tool::Gather,
        size: here.size,
        from,
        other: None,
        about: about(&all),
    })
}

/// Average an image that has so many points in a row for each pixel. An even
/// number is read at once, from the middle between them.
pub(crate) fn points(works: &mut Works, from: From, shown: Block, points: u32) -> From {
    let there = Block {
        size: shown.size.map(|side| side * points),
        ..Block::default()
    };
    let here = Block {
        min: [0; 2],
        ..shown
    };
    gather(works, (from, there), here, [true; 2], &[([0.; 2], 1.)])
}

/// The middles of the outermost pixels of a block, from its corner.
fn middles(block: Block) -> [f64; 4] {
    let [width, height] = block.size.map(f64::from);
    [0.5, 0.5, width - 0.5, height - 0.5]
}

/// See `Finish` in `soften.wgsl`.
fn finish(
    works: &mut Works,
    tool: Tool,
    soft: &Soft,
    image: &Image,
    color: [f32; 4],
    shown: Block,
    stores: bool,
) -> From {
    let scale = soft.halved.map(|times| 1. / f64::from(1_u32 << times));
    let offset = [0, 1]
        .map(|axis| f64::from(shown.min[axis]) * scale[axis] - f64::from(soft.block.min[axis]));
    let numbers = [scale, offset].concat();
    let mut all: Vec<_> = numbers.into_iter().map(number).collect();
    all.extend(middles(soft.block).map(number));
    all.extend(color.map(f32::to_bits));
    all.extend([0, 1].map(|axis| (shown.min[axis] - image.block.min[axis]) as u32));
    all.extend(image.block.size);
    all.extend([u32::from(image.stored), u32::from(stores)]);
    all.extend(soft.halved);
    works.add(Work {
        tool,
        size: shown.size,
        from: soft.from,
        other: tool.reads_two().then_some(image.from),
        about: about(&all),
    })
}
