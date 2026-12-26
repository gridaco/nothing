//! Blurs, shadows and what is behind glass: everything that works on light.
mod kernel;

use crate::{
    end::End,
    pixels::{Block, FAR, Growth, NEAR},
    works::{About, From, Tool, Work, Works, about, bits, middles},
};
pub(crate) use kernel::Spread;
use kernel::{GROWS, Kernel, Line, half_taps};
use nothing_picture::{Bounds, Color, Place, Shadow};

/// How far a shadow falls, in pixels.
pub(crate) fn falls(shadow: &Shadow, place: &Place) -> [f64; 2] {
    let [x, y] = shadow.offset.map(f64::from);
    let falls = [place.across, place.down].map(|[a, b, _]| a * x + b * y);
    falls.map(|by| by.clamp(-FAR, FAR))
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
    pub(crate) fn of_blur(sigma: f32, place: &Place) -> Self {
        Self {
            spread: Spread::new(sigma, place),
            by: [0.; 2],
            painted: [0; 2],
        }
    }

    pub(crate) fn of_shadow(shadow: &Shadow, place: &Place) -> Self {
        Self {
            by: falls(shadow, place),
            ..Self::of_blur(shadow.sigma, place)
        }
    }

    /// The same for an image that ends somewhere, unless this is `None`.
    pub(crate) fn up_to(self, end: Option<&End>) -> Self {
        match end.filter(|end| !end.goes_on_evenly()) {
            Some(end) => Self {
                spread: self.spread.up_to([end.widest(); 2]),
                ..self
            },
            None => self,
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
    halved: [u32; 2],
    /// Which ways the image is halved each time, and what that leaves. The
    /// first one also makes it light, even if nothing has to be halved.
    halvings: Vec<([bool; 2], Block)>,
    /// What is added up then, and what that leaves.
    lines: Vec<(Line, Block)>,
}

impl Steps {
    fn new(softening: &Softening, shown: Block) -> Self {
        let Softening {
            spread,
            by,
            painted,
        } = softening;
        let Kernel { halved, lines } = spread.kernel(*painted, *by);

        // From the last step back.
        let grows = halved.map(|times| if times > 0 { GROWS } else { 0 });
        let mut block = shown.halved(halved).grown(grows, grows);
        let mut leaves = |takes: &Line| {
            let left = block;
            block = block.grown(takes.min.map(|at| -at), takes.max);
            left
        };
        let lines = lines.into_iter().rev().map(|line| {
            let left = leaves(&line);
            (line, left)
        });
        let mut lines: Vec<_> = lines.collect();
        lines.reverse();
        let left = [0, 1].map(|axis| halved[axis] - painted[axis]);
        let count = left[0].max(left[1]).max(1);
        let mut halvings = Vec::new();
        for step in (0..count).rev() {
            let halves = left.map(|times| step < times);
            halvings.push((halves, block));
            block = before(block, halves);
        }
        halvings.reverse();
        Self {
            halved,
            halvings,
            lines,
        }
    }
}

/// What it takes to halve an image, so that this is left.
fn before(block: Block, halves: [bool; 2]) -> Block {
    let around = halves.map(i32::from);
    block.doubled(halves).grown(around, around)
}

/// Pixels that a work can read. Around them everything is see-through.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Readable {
    pub(crate) from: From,
    pub(crate) block: Block,
    /// Whether its colors are stored ones, and not light.
    pub(crate) stored: bool,
}

/// What is asked for in the end.
pub(crate) struct Shown {
    pub(crate) block: Block,
    /// Whether it takes stored colors, and not light.
    pub(crate) stored: bool,
}

/// An image that was softened, but is still small.
struct Soft {
    from: From,
    /// In its own pixels.
    block: Block,
    halved: [u32; 2],
}

/// Fill all pixels of a scene that its edges cut into parts with the color of
/// the part inside. What its image is painted `on` also says how large that is,
/// beneath.
pub(crate) fn whole(works: &mut Works, on: From, end: &End, block: Block) -> From {
    let image = Readable {
        from: on,
        block,
        // Its colors stay as they are.
        stored: false,
    };
    let uncut = End {
        whole: false,
        ..*end
    };
    works.add(Work {
        tool: Tool::Whole,
        size: block.size,
        from: on,
        other: None,
        about: to_light(&image, block, [false; 2], Some(&uncut)),
    })
}

/// Soften and move an image.
pub(crate) fn softened(
    works: &mut Works,
    image: &Readable,
    how: (&Softening, Option<&End>),
    shown: &Shown,
) -> From {
    let soft = soften(works, image, how, shown.block);
    finish(works, (Tool::Grow, [0.; 4]), &soft, image, shown)
}

/// Lay a shadow of a second image behind the first one, or inside of it.
pub(crate) fn shaded(
    works: &mut Works,
    [image, caster]: [&Readable; 2],
    how: (&Softening, Option<&End>),
    (shadow, inner): (&Shadow, bool),
    shown: &Shown,
) -> From {
    let soft = soften(works, caster, how, shown.block);
    let tool = if inner { Tool::Shade } else { Tool::Drop };
    finish(works, (tool, light(&shadow.color)), &soft, image, shown)
}

/// What glass shows of what is below it. If it ends within pixels, another
/// image shows the same without any softening. Beneath that lies how much of
/// each pixel the glass covers.
pub(crate) fn behind(
    works: &mut Works,
    (below, edge): (&Readable, Option<&Readable>),
    how: (&Softening, Option<&End>),
    shown: &Shown,
) -> From {
    let soft = soften(works, below, how, shown.block);
    let Some(edge) = edge else {
        return finish(works, (Tool::Grow, [0.; 4]), &soft, below, shown);
    };
    let covers = beneath(edge.block, shown.block);
    let [x, y] = [0, 1].map(|axis| (covers.min[axis] - shown.block.min[axis]) as f32);
    finish(works, (Tool::Within, [x, y, 0., 0.]), &soft, edge, shown)
}

/// Where an image says how much of what is shown a glass or a scene covers. One
/// row stays empty above.
pub(crate) fn beneath(image: Block, shown: Block) -> Block {
    let [x, y] = image.min;
    Block {
        min: [x, y + image.size[1] as i32 + 1],
        size: shown.size,
    }
}

/// A color as light. Its alpha stays apart.
pub(crate) fn light(color: &Color) -> [f32; 4] {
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
    image: &Readable,
    (softening, end): (&Softening, Option<&End>),
    shown: Block,
) -> Soft {
    let steps = Steps::new(softening, shown);
    // Far beside an image nothing is worked out, because all pixels of a row or
    // a column are the same there. How far it has spread is known after each
    // step.
    let mut full = image.block;
    let evenly = end.is_none_or(End::goes_on_evenly);
    let mut within = |block: Block, spread: &dyn Fn(Block) -> Block| {
        full = spread(full);
        if evenly { near(block, full) } else { block }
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
        from = works.gather((from, here), next, halves, &half_taps(halves));
        here = next;
    }
    for (line, block) in &steps.lines {
        // As far as this step looks to one side, the image spreads to the
        // other one.
        let spread = |full: Block| full.grown(line.max, line.min.map(|at| -at));
        let next = within(*block, &spread);
        // Otherwise the same pixels only stand elsewhere.
        if !line.is_single() {
            from = works.gather((from, here), next, [false; 2], &line.taps);
        }
        here = next;
    }
    Soft {
        from,
        block: here,
        halved: steps.halved,
    }
}

/// The part of a block that has something in it, with a row of pixels around
/// it. Whatever lies farther away reads those: nothing, or the outermost
/// colors.
fn near(block: Block, full: Block) -> Block {
    block.near(full.grown([1; 2], [1; 2]))
}

/// A part of an image as light. If the image has an end, its outermost colors go
/// on past that.
pub(crate) fn lit(works: &mut Works, image: &Readable, part: Block, end: Option<&End>) -> Readable {
    let from = works.add(Work {
        tool: Tool::Light,
        size: part.size,
        from: image.from,
        other: None,
        about: to_light(image, part, [false; 2], end),
    });
    Readable {
        from,
        block: part,
        stored: false,
    }
}

/// See `Light` in `soften.wgsl`.
fn to_light(image: &Readable, here: Block, halves: [bool; 2], end: Option<&End>) -> About {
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
        all.extend(numbers.map(|&part| bits(part)));
    }
    about(&all)
}

/// The way from the units of an end to the pixels of a block, and back. With
/// the box of those units that lie only in pixels that count: the ones which the
/// end doesn't cut into parts, or all that it touches.
fn inside(end: &End, block: Block) -> Option<(Place, Place, Bounds)> {
    let there = end.place.moved(block.min.map(|min| -f64::from(min)));
    let back = there.back()?;
    let inner = if there.is_upright() {
        let Bounds { min, max } = there.around(&end.area);
        let (min, max) = if end.whole {
            let min = min.map(|at| (at + NEAR).floor());
            (min, max.map(|at| (at - NEAR).ceil()))
        } else {
            (min.map(f64::ceil), max.map(f64::floor))
        };
        back.around(&Bounds {
            min: min.map(|at| at + 0.5),
            max: max.map(|at| at - 0.5),
        })
    } else {
        // A pixel goes so far across and down in them. The middle of one that is
        // only touched lies up to half of that outside.
        let pixel = [back.across, back.down].map(|[a, b, _]| a.abs() + b.abs());
        let much = if end.whole { 0.5 } else { -1. };
        Growth::even(pixel.map(|far| far * much)).around(end.area)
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
    let inner = Bounds {
        min: [0, 1].map(|axis| pick(axis, inner.min[axis])),
        max: [0, 1].map(|axis| pick(axis, inner.max[axis])),
    };
    Some((there, back, inner))
}

/// Bring a soft image back to its size, with what a tool does to it then. See
/// `Finish` in `soften.wgsl`.
fn finish(
    works: &mut Works,
    (tool, color): (Tool, [f32; 4]),
    soft: &Soft,
    image: &Readable,
    Shown { block, stored }: &Shown,
) -> From {
    let scale = soft.halved.map(|times| 1. / f64::from(1_u32 << times));
    let offset = [0, 1]
        .map(|axis| f64::from(block.min[axis]) * scale[axis] - f64::from(soft.block.min[axis]));
    let numbers = [scale, offset].concat();
    let mut all: Vec<_> = numbers.into_iter().map(bits).collect();
    all.extend(middles(soft.block).map(bits));
    all.extend(color.map(f32::to_bits));
    all.extend([0, 1].map(|axis| (block.min[axis] - image.block.min[axis]) as u32));
    all.extend(image.block.size);
    all.extend([image.stored, *stored].map(u32::from));
    all.extend(soft.halved);
    works.add(Work {
        tool,
        size: block.size,
        from: soft.from,
        other: tool.reads_two().then_some(image.from),
        about: about(&all),
    })
}
