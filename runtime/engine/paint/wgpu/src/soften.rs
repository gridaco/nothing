//! Blurs, shadows and what is behind glass: everything that works on light.
mod kernel;

use crate::{
    pixels::{Area, Block, Growth, ToPixels},
    plan::nodes::End,
    works::{About, From, Tool, Work, Works},
};
pub(crate) use kernel::Spread;
use kernel::{GROWS, Kernel, half_taps, line, pairs};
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

fn moved(reach: Growth, by: [f64; 2]) -> Growth {
    // A shadow between two pixels takes some of both.
    let part = by.map(|by| f64::from(u8::from(by.fract() != 0.)));
    Growth {
        min: [0, 1].map(|axis| reach.min[axis] - by[axis] + part[axis]),
        max: [0, 1].map(|axis| reach.max[axis] + by[axis] + part[axis]),
    }
}

/// How something is softened and moved.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Softening {
    pub(crate) spread: Spread,
    /// How far it falls, in pixels.
    pub(crate) by: [f64; 2],
    /// How often the image for it was halved, across and down, compared with
    /// what shows it.
    pub(crate) painted: [u32; 2],
}

impl Softening {
    pub(crate) fn of_blur(sigma: f32, place: &ToPixels) -> Self {
        Self {
            spread: Spread::new(sigma, place),
            by: [0.; 2],
            painted: [0; 2],
        }
    }

    pub(crate) fn of_shadow(shadow: &Shadow, place: &ToPixels) -> Self {
        Self {
            by: falls(shadow, place),
            ..Self::of_blur(shadow.sigma, place)
        }
    }

    /// Which pixels of the image it reads for what is shown.
    pub(crate) fn looks(&self, shown: Block) -> Block {
        let (halves, block) = Steps::new(self, shown).halvings[0];
        before(block, halves)
    }
}

/// What the works leave one after another while they soften something.
struct Steps {
    kernel: Kernel,
    /// What lies on a line across is added up first, see [`line()`].
    columns: (i32, Vec<f64>),
    /// And then what lies on a line down, which can go to the right with each
    /// row.
    rows: Vec<([f64; 2], f64)>,
    /// Which ways the image is halved each time, and what that leaves. The
    /// first one also makes it light, even if nothing has to be halved.
    halvings: Vec<([bool; 2], Block)>,
    across: Block,
    down: Block,
}

impl Steps {
    fn new(softening: &Softening, shown: Block) -> Self {
        let Softening {
            spread,
            by,
            painted,
        } = softening;
        let kernel = spread.kernel(*painted);
        let times = kernel.halved;
        let middle = [0, 1].map(|axis| -by[axis] / f64::from(1_u32 << times[axis]));
        let columns = line(kernel.across, middle[0]);
        let (top, rows) = line(kernel.down, middle[1]);
        let slanted = |row: i32| (f64::from(row) - middle[1]) * kernel.slant;
        let bottom = top + rows.len() as i32 - 1;
        let right = columns.0 + columns.1.len() as i32 - 1;

        // From the last step back.
        let grows = times.map(|times| if times > 0 { GROWS } else { 0 });
        let down = shown.halved(times).grown(grows, grows);
        let slants = [slanted(top), slanted(bottom)];
        let across = down.grown(
            [-slants[0].min(slants[1]).floor() as i32, -top],
            [slants[0].max(slants[1]).ceil() as i32, bottom],
        );
        let mut block = across.grown([-columns.0, 0], [right, 0]);
        let left = [0, 1].map(|axis| times[axis].saturating_sub(painted[axis]));
        let count = left[0].max(left[1]).max(1);
        let mut halvings = Vec::new();
        for step in (0..count).rev() {
            let halves = left.map(|times| step < times);
            halvings.push((halves, block));
            block = before(block, halves);
        }
        halvings.reverse();
        let rows = if kernel.slant == 0. {
            pairs(top, &rows)
                .map(|(at, share)| ([0., at], share))
                .collect()
        } else {
            (top..)
                .zip(&rows)
                .map(|(row, &share)| ([slanted(row), f64::from(row)], share))
                .collect()
        };
        Self {
            kernel,
            columns,
            rows,
            halvings,
            across,
            down,
        }
    }
}

/// What it takes to halve an image, so that this is left.
fn before(block: Block, halves: [bool; 2]) -> Block {
    let around = halves.map(i32::from);
    block.doubled(halves).grown(around, around)
}

/// Pixels that a work can read. Around them everything is see-through.
#[derive(Clone, Copy)]
pub(crate) struct Image {
    pub(crate) from: From,
    pub(crate) block: Block,
    /// Whether its colors are stored ones, and not light.
    pub(crate) stored: bool,
}

/// An image that was softened, but is still small.
struct Soft {
    from: From,
    /// In its own pixels.
    block: Block,
    halved: [u32; 2],
}

/// Soften and move an image. This and the others fill a block with stored
/// colors, or with light.
pub(crate) fn softened(
    works: &mut Works,
    image: &Image,
    softening: &Softening,
    shown: (Block, bool),
) -> From {
    let soft = soften(works, image, softening, shown.0, None);
    finish(works, (Tool::Grow, [0.; 4]), &soft, image, shown)
}

/// Lay a shadow of a second image behind the first one, or inside of it.
pub(crate) fn shaded(
    works: &mut Works,
    [image, caster]: [&Image; 2],
    softening: &Softening,
    (shadow, inner): (&Shadow, bool),
    shown: (Block, bool),
) -> From {
    let soft = soften(works, caster, softening, shown.0, None);
    let tool = if inner { Tool::Shade } else { Tool::Drop };
    finish(works, (tool, light(shadow)), &soft, image, shown)
}

/// What glass shows of what is below it. If it ends within pixels, another
/// image shows the same without any softening. Beneath that lies how much of
/// each pixel the glass covers.
pub(crate) fn behind(
    works: &mut Works,
    (below, edge): (&Image, Option<&Image>),
    softening: &Softening,
    end: Option<&End>,
    shown: (Block, bool),
) -> From {
    let soft = soften(works, below, softening, shown.0, end);
    let Some(edge) = edge else {
        return finish(works, (Tool::Grow, [0.; 4]), &soft, below, shown);
    };
    let covers = beneath(edge.block, shown.0);
    let [x, y] = [0, 1].map(|axis| (covers.min[axis] - shown.0.min[axis]) as f32);
    finish(works, (Tool::Within, [x, y, 0., 0.]), &soft, edge, shown)
}

/// Where an image says how much of what is shown a glass covers. One row stays
/// empty above.
pub(crate) fn beneath(image: Block, shown: Block) -> Block {
    let [x, y] = image.min;
    Block {
        min: [x, y + image.size[1] as i32 + 1],
        size: shown.size,
    }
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
/// this leaves. Past its end the outermost colors go on.
fn soften(
    works: &mut Works,
    image: &Image,
    softening: &Softening,
    shown: Block,
    end: Option<&End>,
) -> Soft {
    let steps = Steps::new(softening, shown);
    // Nothing is worked out where nothing can be. How far the image has spread
    // is known after each step.
    let mut full = image.block;
    let mut within = |block: Block, spread: &dyn Fn(Block) -> Block| {
        full = spread(full);
        if end.is_some() {
            block
        } else {
            near(block, full)
        }
    };
    let halved = |halves: [bool; 2]| {
        let around = halves.map(i32::from);
        move |full: Block| full.halved(halves.map(u32::from)).grown(around, around)
    };

    let (halves, block) = steps.halvings[0];
    let mut here = within(block, &halved(halves));
    let mut from = works.add(Work {
        tool: Tool::Light,
        size: here.size,
        from: image.from,
        other: None,
        about: to_light(image, here, halves, end),
    });
    for &(halves, block) in &steps.halvings[1..] {
        let next = within(block, &halved(halves));
        from = gather(works, (from, here), next, halves, &half_taps(halves));
        here = next;
    }
    let (left, columns) = &steps.columns;
    let right = left + columns.len() as i32 - 1;
    if columns.len() == 1 {
        // The same pixels stand elsewhere.
        here = within(steps.across, &|full| full.moved([-left, 0]));
    } else {
        let next = within(steps.across, &|full| full.grown([right, 0], [-left, 0]));
        let taps: Vec<_> = pairs(*left, columns)
            .map(|(at, share)| ([at, 0.], share))
            .collect();
        from = gather(works, (from, here), next, [false; 2], &taps);
        here = next;
    }
    if let [([0., top], _)] = steps.rows[..] {
        here = within(steps.down, &|full| full.moved([0, -top as i32]));
    } else {
        // As far as this step looks to one side, the image spreads to the
        // other one.
        let ([x, y], [end_x, end_y]) = (steps.across.min, steps.across.max());
        let ([left, top], [right, bottom]) = (steps.down.min, steps.down.max());
        let next = within(steps.down, &|full| {
            full.grown([end_x - right, end_y - bottom], [left - x, top - y])
        });
        from = gather(works, (from, here), next, [false; 2], &steps.rows);
        here = next;
    }
    Soft {
        from,
        block: here,
        halved: steps.kernel.halved,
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

/// Bring a soft image back to its size, with what a tool does to it then. See
/// `Finish` in `soften.wgsl`.
fn finish(
    works: &mut Works,
    (tool, color): (Tool, [f32; 4]),
    soft: &Soft,
    image: &Image,
    (shown, stores): (Block, bool),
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
