//! How one picture lies in another one: moved, turned and scaled.

/// Rows of a linear map.
type Rows = [[f64; 2]; 2];

fn apply(rows: Rows, [x, y]: [f64; 2]) -> [f64; 2] {
    rows.map(|[a, b]| a * x + b * y)
}

fn product(left: Rows, right: Rows) -> Rows {
    left.map(|[x, y]| {
        [
            x * right[0][0] + y * right[1][0],
            x * right[0][1] + y * right[1][1],
        ]
    })
}

/// Quarter turns come out exact, so that pixels stay on pixels.
fn rotation_axes(degrees: f64) -> (f64, f64) {
    match degrees.rem_euclid(360.) {
        0. => (1., 0.),
        90. => (0., 1.),
        180. => (-1., 0.),
        270. => (0., -1.),
        a => {
            let (s, c) = a.to_radians().sin_cos();
            (c, s)
        }
    }
}

/// A map with its inverse. Both are put together from what was written, step by
/// step. Inverting a finished map would subtract numbers that are nearly equal.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SampledTransform {
    rows: Rows,
    inverse: Rows,
    offset: [f64; 2],
}

impl SampledTransform {
    pub(crate) const IDENTITY: Self = Self {
        rows: [[1., 0.], [0., 1.]],
        inverse: [[1., 0.], [0., 1.]],
        offset: [0.; 2],
    };

    /// `None` if that changes nothing.
    pub(super) fn scale([x, y]: [f64; 2]) -> Option<Self> {
        (x != 1. || y != 1.).then_some(Self {
            rows: [[x, 0.], [0., y]],
            inverse: [[x.recip(), 0.], [0., y.recip()]],
            offset: [0.; 2],
        })
    }

    /// Turns clockwise and scales around a point, and then moves. `None` if
    /// that changes nothing.
    pub(crate) fn around(
        [x, y]: [f64; 2],
        degrees: f64,
        scale: f64,
        [dx, dy]: [f64; 2],
    ) -> Option<Self> {
        let (c, s) = rotation_axes(degrees);
        if c == 1. && s == 0. && scale == 1. && dx == 0. && dy == 0. {
            return None;
        }
        let rows = [[c * scale, -s * scale], [s * scale, c * scale]];
        Some(Self {
            rows,
            inverse: [[c / scale, s / scale], [-s / scale, c / scale]],
            offset: [
                (1. - rows[0][0]) * x - rows[0][1] * y + dx,
                (1. - rows[1][1]) * y - rows[1][0] * x + dy,
            ],
        })
    }

    /// This one first, and then `next`.
    pub(super) fn then(self, next: Self) -> Self {
        Self {
            rows: product(next.rows, self.rows),
            inverse: product(self.inverse, next.inverse),
            offset: next.map_point(self.offset),
        }
    }

    pub(crate) fn map_point(self, point: [f64; 2]) -> [f64; 2] {
        let [x, y] = apply(self.rows, point);
        [x + self.offset[0], y + self.offset[1]]
    }

    /// Where a point comes from.
    #[cfg(any(test, feature = "host-audio"))]
    pub(crate) fn unmap_point(self, [x, y]: [f64; 2]) -> [f64; 2] {
        apply(self.inverse, [x - self.offset[0], y - self.offset[1]])
    }

    pub(super) fn inverse_rows(self) -> Rows {
        self.inverse
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: [f64; 2], b: [f64; 2]) {
        let apart = (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
        assert!(apart < 1e-9, "{a:?} is not {b:?}");
    }

    #[test]
    fn one_map_after_another_can_be_undone() {
        let turned = SampledTransform::around([5., 3.], 90., 2., [1., -2.]).unwrap();
        // The point beside the pivot goes below it, twice as far, and moves.
        close(turned.map_point([6., 3.]), [6., 3.]);
        close(turned.map_point([5., 3.]), [6., 1.]);
        let small = SampledTransform::scale([0.5, 0.25]).unwrap();
        let both = turned.then(small);
        close(both.map_point([6., 3.]), [3., 0.75]);
        for point in [[0., 0.], [40., -7.], [-3.5, 18.25]] {
            close(both.unmap_point(both.map_point(point)), point);
        }
    }

    #[test]
    fn what_changes_nothing_is_no_map() {
        assert!(SampledTransform::scale([1.; 2]).is_none());
        assert!(SampledTransform::around([5., 3.], 720., 1., [0.; 2]).is_none());
        assert!(SampledTransform::around([5., 3.], 0., 1., [0., 0.5]).is_some());
    }
}
