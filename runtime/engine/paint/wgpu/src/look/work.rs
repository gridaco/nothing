//! What a look takes to paint: its input as light, and the numbers for its
//! shader.
use super::{
    contract::{READ, bounds, row},
    link::ROWS,
    ready::Ready,
    stop,
};
use crate::{
    average::Quality,
    end::End,
    pixels::Block,
    soften::{Readable, Shown, lit},
    works::{From, Tool, Work, Works, about, bits},
};
use nothing_picture::{Bounds, Look, Place};

/// A look, and where it finds its input.
#[derive(Debug)]
pub(crate) struct Looked<'a> {
    pub(crate) look: &'a Look,
    /// From its units to pixels, and back.
    pub(crate) place: Place,
    pub(crate) back: Place,
    /// The box around what it gets, in its units.
    pub(crate) bounds: Bounds,
    /// It paints in here.
    pub(crate) within: Bounds,
    /// Past this the outermost colors of the input go on.
    pub(crate) end: Option<End>,
    /// All that it most likely reads.
    pub(crate) fine: Input,
    /// Everything that the input has, in the pixels of the fine part.
    pub(crate) all: Block,
    /// If the fine part isn't that: all of it, but smaller, and the way there
    /// from the pixels of the fine one.
    pub(crate) coarse: Option<(Input, Place)>,
    /// Whether nobody can tell its pixels apart.
    pub(crate) rough: bool,
}

/// Where a look finds what it reads.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Input {
    /// A still of the window.
    Still(usize),
    /// Painted before all windows. Counts the studies.
    Study(usize),
}

/// The points of a pixel that a look is asked for.
#[derive(Clone, Copy)]
struct Points {
    /// At most so many. They measure how much of the pixel lies on each side of
    /// an edge.
    count: u32,
    /// From one pair of them to the next, in parts of the pixel. There are
    /// `count` of those.
    step: [u32; 2],
    /// If so many and the corners show the same, there are no more.
    few: u32,
}

const fn points(count: u32, step: [u32; 2], few: u32) -> Points {
    Points { count, step, few }
}

/// Of all steps, these measure edges best. The first few of many lie so that
/// there is no room between them for a thin line.
const POINTS: [Points; 7] = [
    points(65, [8, 14], 17),
    points(33, [10, 4], 9),
    points(17, [1, 4], 17),
    points(9, [1, 4], 9),
    points(5, [1, 2], 5),
    points(3, [1, 1], 3),
    points(1, [0, 0], 1),
];

impl Points {
    /// The ones that a quality needs, if a look takes so many steps for each. So
    /// an edge that it draws gets as smooth as the edge of a shape, unless that
    /// takes too long. A draft has to be there sooner.
    fn new(quality: Quality, rough: bool, steps: u32) -> Self {
        let samples = if rough {
            quality.rough_passes()
        } else {
            4 * quality.passes()
        };
        let most = match quality {
            Quality::Draft => stop::MOST / 8,
            _ => stop::MOST / 2,
        };
        let fits = |points: &Points| {
            // The one in the middle comes on top.
            let is_enough = points.count as usize <= samples + 1;
            is_enough && points.all().saturating_mul(steps) <= most
        };
        let [.., one] = POINTS;
        POINTS.into_iter().find(fits).unwrap_or(one)
    }

    /// How often a look can be asked.
    fn all(&self) -> u32 {
        // The corners are on top.
        self.count + if self.few < self.count { 4 } else { 0 }
    }
}

/// A ray glances at a plane in the time that so many steps take. See
/// [`Works::add_long`].
const GLANCE: u32 = 32;

impl Points {
    /// How often a ray could glance at a plane in the time that a pixel takes, if
    /// one of its points takes so many steps.
    fn glances(&self, steps: u32) -> u64 {
        // The picture is also read once for each point that is asked for.
        let most = (steps + READ).saturating_mul(self.all());
        // A few points were tried, and all others can still take as much as is
        // allowed. Even then a pass is over in an eighth of a second.
        u64::from(most.max(stop::MOST / 8) / GLANCE)
    }
}

/// Ask a look for the color of each pixel that is shown.
pub(crate) fn looked(
    works: &mut Works,
    (looked, ready): (&Looked<'_>, &Ready),
    image: impl Fn(Input) -> Readable,
    (quality, shown): (Quality, &Shown),
) -> From {
    let end = looked.end.as_ref();
    let fine = light(works, image(looked.fine), end);
    let coarse = looked.coarse.map(|(input, to)| {
        let end = end.map(|end| end.on(&to));
        (light(works, image(input), end.as_ref()), to)
    });
    let (all, block) = (looked.all, fine.block);
    let before = [0, 1].map(|axis| all.min[axis] < block.min[axis]);
    let after = [0, 1].map(|axis| all.max()[axis] > block.max()[axis]);
    let goes_on = [before, after].map(|sides| sides.map(|goes_on| f32::from(u8::from(goes_on))));

    let rows = works.numbers.len() as u32;
    let sides = |block: Block| block.size.map(|side| side as f32);
    let [width, height] = sides(fine.block);
    let [mut size, mut scale, mut offset] = [[0.; 2]; 3];
    if let Some((image, to)) = &coarse {
        let at = to.at(fine.block.min.map(f64::from));
        size = sides(image.block);
        scale = [to.across[0], to.down[1]].map(|n| n as f32);
        offset = [0, 1].map(|axis| (at[axis] - f64::from(image.block.min[axis])) as f32);
    }
    works.numbers.extend([
        [width, height, size[0], size[1]],
        [scale[0], scale[1], offset[0], offset[1]],
        [goes_on[0][0], goes_on[0][1], goes_on[1][0], goes_on[1][1]],
        bounds(&looked.bounds),
    ]);
    debug_assert_eq!(works.numbers.len(), rows as usize + ROWS);
    works.numbers.extend(looked.look.values.iter().map(row));

    let Shown { block, stored } = shown;
    let corner = Place::HERE.moved(block.min.map(f64::from));
    let units = looked.back.after(&corner).columns();
    let [across, down, _] = looked.place.columns();
    let Bounds { min, max } = shorter(looked.within);
    let numbers = [across, down, min, max];
    // In the order of `Look` in `look.wgsl`. `Looks::watch` reads the units back,
    // so they stay the first six.
    let numbers = units.iter().chain(&numbers).flatten();
    let mut all: Vec<_> = numbers.map(|&number| bits(number)).collect();
    all.extend([0, 1].map(|axis| (block.min[axis] - fine.block.min[axis]) as u32));
    let points = Points::new(quality, looked.rough, ready.steps);
    let [across, down] = points.step;
    all.extend([rows, points.count, across, down, points.few]);
    all.extend([*stored, end.is_some()].map(u32::from));

    let most = points.glances(ready.steps);
    let work = Work {
        tool: Tool::Look(ready.number),
        size: block.size,
        from: fine.from,
        other: Some(coarse.map_or(fine.from, |(image, _)| image.from)),
        about: about(&all),
    };
    let name = looked.look.shader.file.to_string_lossy();
    works.add_long(work, &name, most * block.count(), most)
}

/// The same box in numbers that have as few digits as those of a shader. Nothing
/// lies outside because of that, and it never goes on without an end.
fn shorter(within: Bounds) -> Bounds {
    // The last digits of what was there come from rounding.
    const ROUNDED: f64 = 1e-12;
    let below = |at: f64| {
        let near = at as f32;
        let is_past = f64::from(near) - at > ROUNDED * at.abs();
        let below = if is_past { near.next_down() } else { near };
        f64::from(below.clamp(f32::MIN, f32::MAX))
    };
    Bounds {
        min: within.min.map(below),
        max: within.max.map(|at| -below(-at)),
    }
}

/// An image as light. If its outermost colors go on, and it ends within pixels,
/// those have the color of the part inside all over.
fn light(works: &mut Works, image: Readable, end: Option<&End>) -> Readable {
    let is_study = matches!(image.from, From::Study(_));
    if is_study || !image.stored && !end.is_some_and(End::cuts) {
        return image;
    }
    lit(works, &image, image.block, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::works::BUSY;

    const QUALITIES: [Quality; 2] = [Quality::Draft, Quality::Finished];

    #[test]
    fn fewer_digits_never_make_the_box_smaller() {
        let within = Bounds {
            min: [0.1, -0.1],
            max: [0.1 + 1., 7.],
        };
        let short = shorter(within);
        assert!(short.holds(&within));
        assert_eq!(short.max[1], 7.);
        assert!(
            (short.min.iter().chain(&short.max)).all(|&at| f64::from(at as f32) == at),
            "{short:?}"
        );
        // Not even if its shaders reach as far as numbers do.
        let far = shorter(within.wider(1e39));
        assert!(
            far.min
                .iter()
                .chain(&far.max)
                .all(|at| (*at as f32).is_finite())
        );
    }

    #[test]
    fn a_dear_look_is_asked_for_fewer_points() {
        let count = |quality, rough, steps| Points::new(quality, rough, steps).count;
        assert_eq!(
            QUALITIES.map(|quality| count(quality, false, 100)),
            [33, 65]
        );
        assert_eq!(QUALITIES.map(|quality| count(quality, true, 100)), [3, 5]);
        for quality in QUALITIES {
            let counts: Vec<_> = (0..20).map(|by| count(quality, false, 1 << by)).collect();
            assert!(counts.is_sorted_by(|one, next| one >= next), "{counts:?}");
            assert_eq!(counts.last(), Some(&1));
        }
    }

    /// Whatever a look takes for the points that were tried, and whatever it can
    /// still take for all others.
    #[test]
    fn a_pass_is_over_soon() {
        for steps in (0..20).map(|by| 1 << by) {
            for (quality, rough) in QUALITIES
                .into_iter()
                .flat_map(|it| [(it, true), (it, false)])
            {
                let points = Points::new(quality, rough, steps);
                assert!(points.all() == 1 || points.all() * steps <= stop::MOST / 2);
                let pixels = BUSY / points.glances(steps);
                // All of them can take all that they may.
                assert!(pixels <= 1 << 17, "{steps}: {pixels} pixels");
            }
        }
    }

    /// No two points of a pixel share a row or a column, and no point lies on
    /// the edge of it.
    #[test]
    fn points_lie_apart() {
        for Points { count, step, few } in POINTS {
            assert!(few <= count && few % 2 == 1 && count % 2 == 1);
            for step in step {
                let half = (count - 1) / 2;
                let mut rows: Vec<_> = (0..=half)
                    .flat_map(|pair| [pair * step % count, (count - pair * step % count) % count])
                    .collect();
                rows.sort_unstable();
                rows.dedup();
                assert_eq!(rows.len(), count as usize, "{count} {step}");
            }
        }
    }
}
