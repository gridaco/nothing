//! Where things land on pixels.
use nothing_picture::{Bounds, Place};

/// To an image that is halved so often, across and down.
pub(crate) fn halving(times: [u32; 2]) -> Place {
    Place::scaled(times.map(|times| 0.5_f64.powi(times as i32)))
}

/// How many pixels a box that lands here is wide where that is least.
pub(crate) fn thickness(to_pixels: &Place, bounds: &Bounds) -> f64 {
    let [across, down, _] = to_pixels.columns();
    let [wide, high] = bounds.sides();
    let [[a, d], [b, e]] = [across.map(|n| n * wide), down.map(|n| n * high)];
    let longest = a.hypot(d).max(b.hypot(e));
    if longest > 0. {
        (a * e - b * d).abs() / longest
    } else {
        0.
    }
}

/// Whether a box that lands here is too thin to be seen. The device rounds
/// corners to a 256th of a pixel, so it could still show bits of it.
pub(crate) fn hides(to_pixels: &Place, bounds: &Bounds) -> bool {
    thickness(to_pixels, bounds) < 1. / 1024.
}

/// Whether a box that lands here has all of an area inside.
pub(crate) fn covers(to_pixels: &Place, bounds: &Bounds, area: &Bounds) -> bool {
    let back = to_pixels.back();
    back.is_some_and(|back| bounds.holds(&back.around(area)))
}

/// No picture and none of its blurs are so large, in pixels. So nothing comes
/// back from farther away.
pub(crate) const FAR: f64 = 16_777_216.;

/// All that a picture can show something of.
pub(crate) const ALL: Bounds = Bounds {
    min: [-FAR; 2],
    max: [FAR; 2],
};

/// A side that is so near to the edge of a pixel lies on it. Numbers round, and
/// the device rounds corners to a 256th of a pixel.
pub(crate) const NEAR: f64 = 1. / 512.;

/// The same box, but a side that is [`NEAR`] to the edge of a pixel lies exactly
/// there.
pub(crate) fn snapped(area: Bounds) -> Bounds {
    let snapped = |at: f64| {
        let edge = at.round();
        let is_near = (at - edge).abs() < NEAR;
        if is_near { edge } else { at }
    };
    Bounds {
        min: area.min.map(snapped),
        max: area.max.map(snapped),
    }
}

/// Whether something between some points could be inside a box. If not, all of
/// them are beyond the same side.
pub(crate) fn may_show(area: &Bounds, points: &[[f32; 2]]) -> bool {
    (0..2).all(|axis| {
        let reaches = |inside: &dyn Fn(f64) -> bool| {
            points.iter().any(|point| inside(f64::from(point[axis])))
        };
        reaches(&|at| at >= area.min[axis]) && reaches(&|at| at <= area.max[axis])
    })
}

/// How much farther something goes to the left and up, and to the right and
/// down, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Growth {
    pub(crate) min: [f64; 2],
    pub(crate) max: [f64; 2],
}

impl Growth {
    /// Farther out on each side.
    pub(crate) fn around(&self, area: Bounds) -> Bounds {
        if area.is_empty() {
            return area;
        }
        Bounds {
            min: [0, 1].map(|axis| area.min[axis] - self.min[axis]),
            max: [0, 1].map(|axis| area.max[axis] + self.max[axis]),
        }
    }

    /// The same on opposite sides.
    pub(crate) fn even(by: [f64; 2]) -> Self {
        Self { min: by, max: by }
    }

    pub(crate) fn then(self, other: Self) -> Self {
        Self {
            min: [0, 1].map(|axis| self.min[axis] + other.min[axis]),
            max: [0, 1].map(|axis| self.max[axis] + other.max[axis]),
        }
    }
}

/// Whole pixels, side by side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Block {
    pub(crate) min: [i32; 2],
    pub(crate) size: [u32; 2],
}

impl Block {
    /// The pixels that a box fills. `None` if it cuts some of them into parts.
    pub(crate) fn filled(area: Bounds) -> Option<Self> {
        let snapped = snapped(area);
        let mut sides = snapped.min.into_iter().chain(snapped.max);
        let is_whole = sides.all(|side| side.fract() == 0.);
        is_whole.then(|| Self::around(snapped))
    }

    /// Every pixel that an area touches, unless it is so far away that no picture
    /// can show something of it. An area can go on farther than pixels count.
    pub(crate) fn around(area: Bounds) -> Self {
        let near = area.within(ALL);
        if area.is_empty() || near.is_empty() {
            return Self::default();
        }
        let min = near.min.map(|at| at.floor() as i32);
        let max = near.max.map(|at| at.ceil() as i32);
        Self::between(min, max)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.size.contains(&0)
    }

    pub(crate) fn area(&self) -> Bounds {
        if self.is_empty() {
            return Bounds::NOTHING;
        }
        let min = self.min.map(f64::from);
        Bounds {
            min,
            max: [0, 1].map(|axis| min[axis] + f64::from(self.size[axis])),
        }
    }

    fn between(min: [i32; 2], max: [i32; 2]) -> Self {
        Self {
            min,
            size: [0, 1].map(|axis| max[axis].saturating_sub(min[axis]).max(0) as u32),
        }
    }

    /// The corner after the last pixel.
    pub(crate) fn max(&self) -> [i32; 2] {
        [0, 1].map(|axis| self.min[axis] + self.size[axis] as i32)
    }

    /// The pixels that it touches where so many of them become one, across and
    /// down.
    pub(crate) fn coarser(self, count: u32) -> Self {
        let count = count as i32;
        Self::between(
            self.min.map(|at| at.div_euclid(count)),
            self.max().map(|at| (at - 1).div_euclid(count) + 1),
        )
    }

    /// The same if each pixel becomes so many, across and down.
    pub(crate) fn finer(self, count: u32) -> Self {
        Self {
            min: self.min.map(|at| at * count as i32),
            size: self.size.map(|side| side * count),
        }
    }

    pub(crate) fn moved(self, by: [i32; 2]) -> Self {
        Self {
            min: [0, 1].map(|axis| self.min[axis] + by[axis]),
            ..self
        }
    }

    /// The smallest block that has both inside.
    pub(crate) fn with(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        let (end, other_end) = (self.max(), other.max());
        Self::between(
            [0, 1].map(|axis| self.min[axis].min(other.min[axis])),
            [0, 1].map(|axis| end[axis].max(other_end[axis])),
        )
    }

    /// The pixels that are in both. Beside the other one, its nearest row or
    /// column is left.
    pub(crate) fn near(self, other: Self) -> Self {
        let (min, max) = (other.min, other.max());
        let first = [0, 1].map(|axis| self.min[axis].clamp(min[axis], max[axis] - 1));
        let end = self.max();
        let end = [0, 1].map(|axis| end[axis].clamp(first[axis] + 1, max[axis]));
        Self::between(first, end)
    }

    /// So many pixels farther out to the left and up, and to the right and
    /// down.
    pub(crate) fn grown(self, min: [i32; 2], max: [i32; 2]) -> Self {
        let end = self.max();
        Self::between(
            [0, 1].map(|axis| self.min[axis] - min[axis]),
            [0, 1].map(|axis| end[axis] + max[axis]),
        )
    }

    /// The pixels that are left of it on an image that is halved so often.
    pub(crate) fn halved(self, times: [u32; 2]) -> Self {
        let end = self.max();
        Self::between(
            [0, 1].map(|axis| self.min[axis] >> times[axis]),
            [0, 1].map(|axis| -(-end[axis] >> times[axis])),
        )
    }

    /// The pixels that it stood for before the image was halved.
    pub(crate) fn doubled(self, halved: [bool; 2]) -> Self {
        let end = self.max();
        Self::between(
            [0, 1].map(|axis| self.min[axis] << i32::from(halved[axis])),
            [0, 1].map(|axis| end[axis] << i32::from(halved[axis])),
        )
    }

    /// Two of about the same size that lie side by side.
    pub(crate) fn halves(self) -> [Self; 2] {
        let along = usize::from(self.size[1] > self.size[0]);
        let half = self.size[along] / 2;
        let [mut first, mut second] = [self; 2];
        first.size[along] = half;
        second.min[along] += half as i32;
        second.size[along] -= half;
        [first, second]
    }

    /// How many pixels it has.
    pub(crate) fn count(&self) -> u64 {
        u64::from(self.size[0]) * u64::from(self.size[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_holds_every_pixel_that_an_area_touches() {
        let area = |min: f64, max: f64| Bounds {
            min: [min; 2],
            max: [max; 2],
        };
        let block = Block::around(area(-0.5, 2.));
        assert_eq!((block.min, block.size), ([-1; 2], [3; 2]));
        assert_eq!(snapped(area(-0.001, 7.99)), area(0., 7.99));
        let filled = [area(-0.001, 8.001), area(0., 7.99), area(0.5, 8.)].map(Block::filled);
        assert_eq!(filled, [Some(Block::between([0; 2], [8; 2])), None, None]);
        assert!(Block::around(Bounds::NOTHING).is_empty());
    }

    /// Pixels are counted in whole numbers. Those end, and an area can go on.
    #[test]
    fn a_block_ends_where_nothing_shows() {
        let last = f64::from(i32::MAX);
        for far in [8000., FAR, FAR + 1., last, last + 2., 1e300] {
            let area = Bounds {
                min: [-far, 10.],
                max: [far, 20.],
            };
            let [min, max] = [-far, far].map(|at| at.clamp(-FAR, FAR) as i32);
            assert_eq!(Block::around(area), Block::between([min, 10], [max, 20]));
        }
        let beyond = |at: f64| Bounds {
            min: [at, 10.],
            max: [at + 1e6, 20.],
        };
        assert!([2. * -FAR, FAR, 1e10].map(|at| Block::around(beyond(at)).is_empty()) == [true; 3]);
    }

    #[test]
    fn halved_pixels_cover_what_was_there() {
        let block = Block::between([-3, 4], [6, 9]);
        let half = block.halved([1, 2]);
        assert_eq!((half.min, half.max()), ([-2, 1], [3, 3]));
        assert_eq!(half.doubled([true, false]).min, [-4, 1]);
        let grown = block.grown([1, 0], [0, 2]);
        assert_eq!((grown.min, grown.max()), ([-4, 4], [6, 11]));
        assert_eq!(grown.near(block), block);
        // It lies to the left of this one, and then above it too.
        let beside = Block::between([6, 0], [9, 9]).near(block);
        assert_eq!(beside.max(), block.max());
        assert_eq!(beside.size[0], 1);
        let above = block.near(Block::between([70, 80], [90, 90]));
        assert_eq!(above, Block::between([70, 80], [71, 81]));
    }
}
