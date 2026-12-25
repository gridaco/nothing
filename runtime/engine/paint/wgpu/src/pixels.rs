//! Where things land on pixels.
use nothing_picture::{Bounds, Place};

/// From the units that a thing is written in to pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ToPixels {
    pub(crate) across: [f64; 3],
    pub(crate) down: [f64; 3],
}

impl ToPixels {
    /// Units that are so many pixels long, from the same corner.
    pub(crate) fn scaled([x, y]: [f64; 2]) -> Self {
        Self {
            across: [x, 0., 0.],
            down: [0., y, 0.],
        }
    }

    /// To an image that is halved so often, across and down.
    pub(crate) fn halving(times: [u32; 2]) -> Self {
        Self::scaled(times.map(|times| 0.5_f64.powi(times as i32)))
    }

    /// From the units of a thing that stands here.
    pub(crate) fn stand(&self, place: &Place) -> Self {
        self.after(&Self {
            across: place.across.map(f64::from),
            down: place.down.map(f64::from),
        })
    }

    /// First the other one, then this one.
    pub(crate) fn after(&self, first: &Self) -> Self {
        let row = |[a, b, c]: [f64; 3]| {
            let part = |at: usize| a * first.across[at] + b * first.down[at];
            [part(0), part(1), part(2) + c]
        };
        Self {
            across: row(self.across),
            down: row(self.down),
        }
    }

    pub(crate) fn moved(mut self, by: [f64; 2]) -> Self {
        self.across[2] += by[0];
        self.down[2] += by[1];
        self
    }

    pub(crate) fn at(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        [self.across, self.down].map(|[a, b, c]| a * x + b * y + c)
    }

    /// The same numbers by columns, as shaders take them.
    pub(crate) fn columns(&self) -> [[f64; 2]; 3] {
        [0, 1, 2].map(|column| [self.across[column], self.down[column]])
    }

    /// The way back. A thing that is squeezed to a line has none.
    pub(crate) fn back(&self) -> Option<Self> {
        let ([a, b, c], [d, e, f]) = (self.across, self.down);
        let area = a * e - b * d;
        let back = Self {
            across: [e / area, -b / area, (b * f - c * e) / area],
            down: [-d / area, a / area, (c * d - a * f) / area],
        };
        let known = |row: [f64; 3]| row.iter().all(|n| n.is_finite());
        (known(back.across) && known(back.down)).then_some(back)
    }

    /// How many pixels a unit takes where it is longest.
    pub(crate) fn stretch(&self) -> f64 {
        let ([a, b, _], [d, e, _]) = (self.across, self.down);
        let half = (a * a + b * b + d * d + e * e) / 2.;
        let area = a * e - b * d;
        (half + (half * half - area * area).max(0.).sqrt()).sqrt()
    }

    /// Whether level and upright lines stay so.
    pub(crate) fn is_upright(&self) -> bool {
        let ([a, b, _], [d, e, _]) = (self.across, self.down);
        b == 0. && d == 0. || a == 0. && e == 0.
    }

    /// How many pixels a box that lands here is wide where that is least.
    pub(crate) fn thickness(&self, area: &Area) -> f64 {
        let [across, down, _] = self.columns();
        let side = |axis: usize| area.max[axis] - area.min[axis];
        let [[a, d], [b, e]] = [across.map(|n| n * side(0)), down.map(|n| n * side(1))];
        let longest = a.hypot(d).max(b.hypot(e));
        if longest > 0. {
            (a * e - b * d).abs() / longest
        } else {
            0.
        }
    }

    /// Whether a box that lands here is too thin to be seen. The device rounds
    /// corners to a 256th of a pixel, so it could still show bits of it.
    pub(crate) fn hides(&self, bounds: &Bounds) -> bool {
        self.thickness(&Area::from(*bounds)) < 1. / 1024.
    }

    /// The box around a box that lands here.
    pub(crate) fn area(&self, bounds: &Bounds) -> Area {
        self.area_of(&Area::from(*bounds))
    }

    pub(crate) fn area_of(&self, area: &Area) -> Area {
        let Area { min, max } = *area;
        let mut around = Area::NOTHING;
        if (0..2).all(|axis| min[axis] <= max[axis]) {
            for corner in area.corners() {
                around.reach(self.at(corner));
            }
        }
        around
    }

    /// Whether a box that lands here has all of an area inside.
    pub(crate) fn covers(&self, bounds: &Bounds, area: &Area) -> bool {
        let inside = Area::from(*bounds);
        self.back()
            .is_some_and(|back| inside.holds(&back.area_of(area)))
    }
}

/// No picture and none of its blurs are so large, in pixels. So nothing comes
/// back from farther away.
pub(crate) const FAR: f64 = 16_777_216.;

/// An upright box in pixels. Its edges can stand between them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Area {
    pub(crate) min: [f64; 2],
    pub(crate) max: [f64; 2],
}

impl Area {
    pub(crate) const NOTHING: Self = Self {
        min: [f64::INFINITY; 2],
        max: [f64::NEG_INFINITY; 2],
    };
    pub(crate) const EVERYWHERE: Self = Self {
        min: [f64::MIN; 2],
        max: [f64::MAX; 2],
    };
    /// All that a picture can show something of.
    pub(crate) const ALL: Self = Self {
        min: [-FAR; 2],
        max: [FAR; 2],
    };
    /// A side that is so near to the edge of a pixel lies on it. Numbers round,
    /// and the device rounds corners to a 256th of a pixel.
    pub(crate) const NEAR: f64 = 1. / 512.;

    pub(crate) fn is_empty(&self) -> bool {
        !(0..2).all(|axis| self.min[axis] < self.max[axis])
    }

    /// Clockwise from the top left.
    pub(crate) fn corners(&self) -> [[f64; 2]; 4] {
        let ([left, top], [right, bottom]) = (self.min, self.max);
        [[left, top], [right, top], [right, bottom], [left, bottom]]
    }

    /// Go on as far as a point.
    pub(crate) fn reach(&mut self, point: [f64; 2]) {
        for (axis, at) in point.into_iter().enumerate() {
            self.min[axis] = self.min[axis].min(at);
            self.max[axis] = self.max[axis].max(at);
        }
    }

    /// The box around both.
    pub(crate) fn with(self, other: Self) -> Self {
        if other.is_empty() {
            return self;
        }
        Self {
            min: [0, 1].map(|axis| self.min[axis].min(other.min[axis])),
            max: [0, 1].map(|axis| self.max[axis].max(other.max[axis])),
        }
    }

    /// Where both are.
    pub(crate) fn within(self, other: Self) -> Self {
        let both = Self {
            min: [0, 1].map(|axis| self.min[axis].max(other.min[axis])),
            max: [0, 1].map(|axis| self.max[axis].min(other.max[axis])),
        };
        if both.is_empty() { Self::NOTHING } else { both }
    }

    pub(crate) fn holds(&self, other: &Self) -> bool {
        other.is_empty()
            || (0..2)
                .all(|axis| self.min[axis] <= other.min[axis] && other.max[axis] <= self.max[axis])
    }

    /// The same, but a side that is [near](Self::NEAR) to the edge of a pixel lies
    /// exactly there.
    pub(crate) fn snapped(self) -> Self {
        let snapped = |at: f64| {
            let edge = at.round();
            let is_near = (at - edge).abs() < Self::NEAR;
            if is_near { edge } else { at }
        };
        Self {
            min: self.min.map(snapped),
            max: self.max.map(snapped),
        }
    }

    /// The pixels that it fills. `None` if it cuts some of them into parts.
    pub(crate) fn filled(&self) -> Option<Block> {
        let snapped = self.snapped();
        let mut sides = snapped.min.into_iter().chain(snapped.max);
        let is_whole = sides.all(|side| side.fract() == 0.);
        is_whole.then(|| Block::around(snapped))
    }

    /// Whether something between some points could be inside. If not, all of
    /// them are beyond the same side.
    pub(crate) fn may_show(&self, points: &[[f32; 2]]) -> bool {
        (0..2).all(|axis| {
            let reaches = |inside: &dyn Fn(f64) -> bool| {
                points.iter().any(|point| inside(f64::from(point[axis])))
            };
            reaches(&|at| at >= self.min[axis]) && reaches(&|at| at <= self.max[axis])
        })
    }

    pub(crate) fn moved(self, by: [f64; 2]) -> Self {
        Self {
            min: [0, 1].map(|axis| self.min[axis] + by[axis]),
            max: [0, 1].map(|axis| self.max[axis] + by[axis]),
        }
    }

    /// So much farther out on each side.
    pub(crate) fn wider(self, by: f64) -> Self {
        self.grown(Growth::even([by; 2]))
    }

    /// Farther out on each side.
    pub(crate) fn grown(self, by: Growth) -> Self {
        if self.is_empty() {
            return self;
        }
        Self {
            min: [0, 1].map(|axis| self.min[axis] - by.min[axis]),
            max: [0, 1].map(|axis| self.max[axis] + by.max[axis]),
        }
    }
}

impl From<Bounds> for Area {
    fn from(bounds: Bounds) -> Self {
        Self {
            min: bounds.min.map(f64::from),
            max: bounds.max.map(f64::from),
        }
    }
}

/// How much farther something goes to the left and up, and to the right and
/// down, in pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Growth {
    pub(crate) min: [f64; 2],
    pub(crate) max: [f64; 2],
}

impl Growth {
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
    /// Every pixel that an area touches, unless it is so far away that no picture
    /// can show something of it. An area can go on farther than pixels count.
    pub(crate) fn around(area: Area) -> Self {
        let near = area.within(Area::ALL);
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

    pub(crate) fn area(&self) -> Area {
        if self.is_empty() {
            return Area::NOTHING;
        }
        let min = self.min.map(f64::from);
        Area {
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

    fn turned(degrees: f64, by: [f64; 2]) -> ToPixels {
        let (s, c) = degrees.to_radians().sin_cos();
        ToPixels {
            across: [c, -s, by[0]],
            down: [s, c, by[1]],
        }
    }

    #[test]
    fn a_place_and_its_way_back_cancel() {
        let there = ToPixels::scaled([3., 2.]).after(&turned(30., [5., -7.]));
        let back = there.back().unwrap();
        let [x, y] = back.at(there.at([11., 13.]));
        assert!((x - 11.).abs() < 1e-12 && (y - 13.).abs() < 1e-12);
        assert!(ToPixels::scaled([3., 0.]).back().is_none());
    }

    #[test]
    fn a_thing_stands_in_the_units_of_what_holds_it() {
        let place = Place {
            across: [0., -1., 4.],
            down: [1., 0., 5.],
        };
        let there = ToPixels::scaled([10., 100.]).stand(&place);
        assert_eq!(there.at([1., 2.]), [10. * (-2. + 4.), 100. * (1. + 5.)]);
        assert!(there.is_upright());
        assert_eq!(there.stretch(), 100.);
        assert!((turned(33., [0.; 2]).stretch() - 1.).abs() < 1e-12);
    }

    #[test]
    fn areas_meet_and_grow() {
        let area = |min: f64, max: f64| Area {
            min: [min; 2],
            max: [max; 2],
        };
        assert!(area(0., 2.).within(area(2., 3.)).is_empty());
        assert_eq!(area(0., 2.).within(area(1., 3.)), area(1., 2.));
        assert_eq!(area(0., 2.).with(Area::NOTHING), area(0., 2.));
        assert_eq!(Area::NOTHING.with(area(0., 2.)), area(0., 2.));
        assert!(area(0., 2.).holds(&area(1., 2.)) && !area(0., 2.).holds(&area(1., 3.)));
        let block = Block::around(area(-0.5, 2.));
        assert_eq!((block.min, block.size), ([-1; 2], [3; 2]));
        assert_eq!(area(-0.001, 7.99).snapped(), area(0., 7.99));
        let filled = [area(-0.001, 8.001), area(0., 7.99), area(0.5, 8.)].map(|area| area.filled());
        assert_eq!(filled, [Some(Block::between([0; 2], [8; 2])), None, None]);
        assert!(Block::around(Area::NOTHING).is_empty());
    }

    /// Pixels are counted in whole numbers. Those end, and an area can go on.
    #[test]
    fn a_block_ends_where_nothing_shows() {
        let last = f64::from(i32::MAX);
        for far in [8000., FAR, FAR + 1., last, last + 2., 1e300] {
            let area = Area {
                min: [-far, 10.],
                max: [far, 20.],
            };
            let [min, max] = [-far, far].map(|at| at.clamp(-FAR, FAR) as i32);
            assert_eq!(Block::around(area), Block::between([min, 10], [max, 20]));
        }
        let beyond = |at: f64| Area {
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
