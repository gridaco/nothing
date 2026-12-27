use crate::{Bounds, Point};

/// Where a thing stands in what holds it: moved, scaled, turned or slanted.
///
/// The point `[x, y]` of the thing lands on `[a x + b y + c, d x + e y + f]`,
/// where `across` is `[a, b, c]` and `down` is `[d, e, f]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub across: [f64; 3],
    pub down: [f64; 3],
}

impl Place {
    /// The thing uses the units of what holds it, from the same corner.
    pub const HERE: Self = Self {
        across: [1., 0., 0.],
        down: [0., 1., 0.],
    };

    /// Each unit is so many units of the holder long, from the same corner.
    pub fn scaled([x, y]: Point) -> Self {
        Self {
            across: [x, 0., 0.],
            down: [0., y, 0.],
        }
    }

    /// Turned clockwise about its corner. Quarter turns are exact.
    pub fn turned(degrees: f64) -> Self {
        let quarters = degrees.rem_euclid(360.) / 90.;
        let (sine, cosine) = match quarters {
            0. | 4. => (0., 1.),
            1. => (1., 0.),
            2. => (0., -1.),
            3. => (-1., 0.),
            _ => degrees.to_radians().sin_cos(),
        };
        Self {
            across: [cosine, -sine, 0.],
            down: [sine, cosine, 0.],
        }
    }

    /// What stands in the thing itself: first where that stands, then this.
    pub fn after(&self, first: &Self) -> Self {
        let row = |[a, b, c]: [f64; 3]| {
            let part = |at: usize| a * first.across[at] + b * first.down[at];
            [part(0), part(1), part(2) + c]
        };
        Self {
            across: row(self.across),
            down: row(self.down),
        }
    }

    pub fn moved(mut self, by: Point) -> Self {
        self.across[2] += by[0];
        self.down[2] += by[1];
        self
    }

    /// Where a point of the thing lands.
    #[inline]
    pub fn at(&self, [x, y]: Point) -> Point {
        [self.across, self.down].map(|[a, b, c]| a * x + b * y + c)
    }

    /// The same way in the units of the holder, wherever it begins.
    #[inline]
    pub fn way(&self, [x, y]: Point) -> Point {
        [self.across, self.down].map(|[a, b, _]| a * x + b * y)
    }

    /// The box around a box of the thing.
    pub fn around(&self, bounds: &Bounds) -> Bounds {
        let mut around = Bounds::NOTHING;
        if (0..2).all(|axis| bounds.min[axis] <= bounds.max[axis]) {
            for corner in bounds.corners() {
                around.meet(self.at(corner));
            }
        }
        around
    }

    /// The same numbers by columns, as shaders take them.
    pub fn columns(&self) -> [Point; 3] {
        [0, 1, 2].map(|column| [self.across[column], self.down[column]])
    }

    /// The way back. A thing that is squeezed to a line has none.
    pub fn back(&self) -> Option<Self> {
        let ([a, b, c], [d, e, f]) = (self.across, self.down);
        let area = a * e - b * d;
        let back = Self {
            across: [e / area, -b / area, (b * f - c * e) / area],
            down: [-d / area, a / area, (c * d - a * f) / area],
        };
        back.is_finite().then_some(back)
    }

    /// How long a unit of the thing is where that is most.
    pub fn stretch(&self) -> f64 {
        let ([a, b, _], [d, e, _]) = (self.across, self.down);
        let half = (a * a + b * b + d * d + e * e) / 2.;
        let area = a * e - b * d;
        (half + (half * half - area * area).max(0.).sqrt()).sqrt()
    }

    /// Whether level and upright lines stay so.
    pub fn is_upright(&self) -> bool {
        let ([a, b, _], [d, e, _]) = (self.across, self.down);
        b == 0. && d == 0. || a == 0. && e == 0.
    }

    pub fn is_finite(&self) -> bool {
        let mut all = self.across.iter().chain(&self.down);
        all.all(|n| n.is_finite())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_and_its_way_back_cancel() {
        let there = Place::scaled([3., 2.]).after(&Place::turned(30.).moved([5., -7.]));
        let back = there.back().unwrap();
        let [x, y] = back.at(there.at([11., 13.]));
        assert!((x - 11.).abs() < 1e-12 && (y - 13.).abs() < 1e-12);
        assert!(Place::scaled([3., 0.]).back().is_none());
    }

    #[test]
    fn quarter_turns_are_exact() {
        for (degrees, way) in [
            (0., [1., 0.]),
            (90., [0., 1.]),
            (-90., [0., -1.]),
            (540., [-1., 0.]),
            (-360., [1., 0.]),
            (-1e-30, [1., 0.]),
        ] {
            let turned = Place::turned(degrees);
            assert_eq!(turned.way([1., 0.]), way);
            assert!(turned.is_upright());
        }
        let [x, y] = Place::turned(30.).way([1., 0.]);
        assert!((x - 0.75_f64.sqrt()).abs() < 1e-15 && (y - 0.5).abs() < 1e-15);
        assert!(!Place::turned(90.000001).is_upright());
    }

    #[test]
    fn a_thing_stands_in_the_units_of_what_holds_it() {
        let place = Place {
            across: [0., -1., 4.],
            down: [1., 0., 5.],
        };
        let there = Place::scaled([10., 100.]).after(&place);
        assert_eq!(there.at([1., 2.]), [10. * (-2. + 4.), 100. * (1. + 5.)]);
        assert_eq!(there.way([1., 2.]), [10. * -2., 100.]);
        assert!(there.is_upright());
        assert_eq!(there.stretch(), 100.);
        assert!((Place::turned(33.).stretch() - 1.).abs() < 1e-12);
        let sides = Bounds::of([2., 3.]);
        assert_eq!(place.around(&sides).corners()[0], [1., 5.]);
        assert_eq!(place.around(&sides).corners()[2], [4., 7.]);
        assert_eq!(place.around(&Bounds::NOTHING), Bounds::NOTHING);
    }
}
