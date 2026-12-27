use crate::Point;

/// An upright box. Its sides can be anywhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// The top left corner.
    pub min: Point,
    /// The bottom right corner.
    pub max: Point,
}

impl Bounds {
    /// The box around no point. It grows with the first one that it meets.
    pub const NOTHING: Self = Self {
        min: [f64::INFINITY; 2],
        max: [f64::NEG_INFINITY; 2],
    };
    /// It has every point inside that numbers reach.
    pub const EVERYWHERE: Self = Self {
        min: [f64::MIN; 2],
        max: [f64::MAX; 2],
    };

    /// So wide and so high, from the zero point on.
    pub fn of(sides: [f64; 2]) -> Self {
        Self {
            min: [0.; 2],
            max: sides,
        }
    }

    /// Whether there is nothing inside. A line has nothing inside.
    pub fn is_empty(&self) -> bool {
        !(0..2).all(|axis| self.min[axis] < self.max[axis])
    }

    /// How wide and how high it is.
    pub fn sides(&self) -> [f64; 2] {
        [0, 1].map(|axis| self.max[axis] - self.min[axis])
    }

    pub fn middle(&self) -> Point {
        [0, 1].map(|axis| self.min[axis].midpoint(self.max[axis]))
    }

    /// Clockwise from the top left.
    pub fn corners(&self) -> [Point; 4] {
        let ([left, top], [right, bottom]) = (self.min, self.max);
        [[left, top], [right, top], [right, bottom], [left, bottom]]
    }

    /// Go on as far as a point.
    #[inline]
    pub fn meet(&mut self, point: Point) {
        for (axis, at) in point.into_iter().enumerate() {
            self.min[axis] = self.min[axis].min(at);
            self.max[axis] = self.max[axis].max(at);
        }
    }

    /// The box around both. One that has nothing inside adds nothing.
    pub fn with(self, other: Self) -> Self {
        if other.is_empty() {
            return self;
        }
        Self {
            min: [0, 1].map(|axis| self.min[axis].min(other.min[axis])),
            max: [0, 1].map(|axis| self.max[axis].max(other.max[axis])),
        }
    }

    /// Where both are.
    pub fn within(self, other: Self) -> Self {
        let both = Self {
            min: [0, 1].map(|axis| self.min[axis].max(other.min[axis])),
            max: [0, 1].map(|axis| self.max[axis].min(other.max[axis])),
        };
        if both.is_empty() { Self::NOTHING } else { both }
    }

    /// Whether all of another one is inside.
    pub fn holds(&self, other: &Self) -> bool {
        other.is_empty()
            || (0..2)
                .all(|axis| self.min[axis] <= other.min[axis] && other.max[axis] <= self.max[axis])
    }

    pub fn moved(self, by: Point) -> Self {
        Self {
            min: [0, 1].map(|axis| self.min[axis] + by[axis]),
            max: [0, 1].map(|axis| self.max[axis] + by[axis]),
        }
    }

    /// So much farther out on each side.
    pub fn wider(self, by: f64) -> Self {
        if self.is_empty() {
            return self;
        }
        Self {
            min: self.min.map(|at| at - by),
            max: self.max.map(|at| at + by),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_meet_and_grow() {
        let square = |min: f64, max: f64| Bounds {
            min: [min; 2],
            max: [max; 2],
        };
        let two = square(0., 2.);
        assert!(two.within(square(2., 3.)).is_empty());
        assert_eq!(two.within(square(1., 3.)), square(1., 2.));
        assert_eq!(two.with(Bounds::NOTHING), two);
        assert_eq!(Bounds::NOTHING.with(two), two);
        assert_eq!(two.with(square(5., 5.)), two);
        assert!(two.holds(&square(1., 2.)) && !two.holds(&square(1., 3.)));
        assert!(Bounds::EVERYWHERE.holds(&two) && two.holds(&Bounds::NOTHING));
        assert_eq!(two.wider(1.).moved([1.; 2]), square(0., 4.));
        assert_eq!(Bounds::NOTHING.wider(1.), Bounds::NOTHING);
        assert_eq!(
            (Bounds::of([3., 4.]).sides(), two.sides()),
            ([3., 4.], [2.; 2])
        );
        assert_eq!(Bounds::of([3., 4.]).middle(), [1.5, 2.]);
        let mut around = Bounds::NOTHING;
        for point in [[1., 5.], [-1., 2.]] {
            around.meet(point);
        }
        assert_eq!(around.corners()[0], [-1., 2.]);
        assert_eq!(around.corners()[2], [1., 5.]);
    }
}
