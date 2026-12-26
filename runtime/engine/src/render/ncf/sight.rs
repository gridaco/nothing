//! How the editor sees something flat: on the picture itself, or on a plane
//! that stands in space.
use nothing_picture::{Place, Point};

/// From the units of something flat to the picture. A row says how much each
/// unit across and each unit down adds, and where that begins. A point lands on
/// the first two sums, divided by the third, which is how far ahead it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sight {
    rows: [[f64; 3]; 3],
}

impl Sight {
    pub(super) fn new(rows: [[f64; 3]; 3]) -> Self {
        Self { rows }
    }

    /// For what stands in the thing itself: first how it is seen from there,
    /// then this.
    pub(super) fn after(&self, first: impl Into<Self>) -> Self {
        let first = first.into().rows;
        Self {
            rows: self.rows.map(|row| {
                [0, 1, 2].map(|column| (0..3).map(|at| row[at] * first[at][column]).sum())
            }),
        }
    }

    fn sums(&self, [x, y]: Point) -> [f64; 3] {
        self.rows.map(|[a, b, c]| a * x + b * y + c)
    }

    /// Where a point shows. One that is level with the camera doesn't.
    pub(crate) fn at(&self, point: Point) -> Option<Point> {
        let [across, down, ahead] = self.sums(point);
        let at = [across / ahead, down / ahead];
        (ahead.abs() > 1e-9 && at.iter().all(|at| at.is_finite())).then_some(at)
    }

    /// How far ahead a point is. On the picture itself it is always 1.
    pub(crate) fn ahead(&self, point: Point) -> f64 {
        self.sums(point)[2]
    }

    /// From the picture to the thing. One that is seen from its edge has none.
    pub(crate) fn back(&self) -> Option<Self> {
        let [first, second, third] = self.rows;
        let cross = |[a, b, c]: [f64; 3], [d, e, f]: [f64; 3]| {
            [b * f - c * e, c * d - a * f, a * e - b * d]
        };
        let columns = [
            cross(second, third),
            cross(third, first),
            cross(first, second),
        ];
        let size: f64 = (0..3).map(|at| first[at] * columns[0][at]).sum();
        let rows = [0, 1, 2].map(|row| columns.map(|column| column[row] / size));
        let is_finite = rows.as_flattened().iter().all(|n| n.is_finite());
        is_finite.then_some(Self { rows })
    }

    /// Whether it stands in space. Then `place` isn't all there is to it.
    pub(crate) fn is_in_space(&self) -> bool {
        self.rows[2] != [0., 0., 1.]
    }

    pub(crate) fn place(&self) -> Place {
        let [across, down, _] = self.rows;
        Place { across, down }
    }
}

impl From<Place> for Sight {
    fn from(place: Place) -> Self {
        Self::new([place.across, place.down, [0., 0., 1.]])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: Point, b: Point) -> bool {
        (0..2).all(|axis| (a[axis] - b[axis]).abs() < 1e-9)
    }

    #[test]
    fn what_stands_farther_away_is_smaller() {
        // Each unit down lies half a unit farther ahead.
        let floor = Sight::new([[100., 0., 0.], [0., 100., 0.], [0., 0.5, 2.]]);
        assert_eq!(floor.at([1., 0.]), Some([50., 0.]));
        assert_eq!(floor.at([1., 4.]), Some([25., 100.]));
        assert_eq!(floor.ahead([1., 4.]), 4.);
        // Level with the camera.
        assert_eq!(floor.at([1., -4.]), None);
        assert!(floor.is_in_space());
        let back = floor.back().unwrap();
        assert!(close(back.at([25., 100.]).unwrap(), [1., 4.]));
        // Something on it, seen in a picture that is moved.
        let there = Sight::from(Place::HERE.moved([7., 0.])).after(floor);
        let there = there.after(Place::scaled([2.; 2]));
        assert!(close(there.at([0.5, 2.]).unwrap(), [32., 100.]));
    }

    #[test]
    fn a_flat_thing_is_seen_where_it_stands() {
        let place = Place {
            across: [0., -2., 5.],
            down: [3., 0., 7.],
        };
        let sight = Sight::from(place);
        assert!(!sight.is_in_space());
        assert_eq!(sight.place(), place);
        assert_eq!(sight.at([1., 2.]), Some(place.at([1., 2.])));
        assert!(close(
            sight.back().unwrap().at([1., 10.]).unwrap(),
            [1., 2.]
        ));
        assert!(Sight::from(Place::scaled([1., 0.])).back().is_none());
    }
}
