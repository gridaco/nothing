//! Cuts triangles at the edges of a box.
use nothing_picture::Bounds;

type Point = [f64; 2];

/// Hand on what of a triangle lies inside an area, as triangles.
///
/// Where a side of the triangle meets an edge depends only on that side. So
/// two triangles that share a side still share it afterwards.
pub(crate) fn within(corners: [Point; 3], area: &Bounds, mut each: impl FnMut([Point; 3])) {
    if corners
        .iter()
        .all(|corner| (0..2).all(|axis| (area.min[axis]..=area.max[axis]).contains(&corner[axis])))
    {
        return each(corners);
    }
    // Each edge adds one corner at most.
    let mut shape = [[0.; 2]; 7];
    shape[..3].copy_from_slice(&corners);
    let mut count = 3;
    for axis in 0..2 {
        for (edge, way) in [(area.min[axis], 1.), (area.max[axis], -1.)] {
            let before = shape;
            let inside = |corner: &Point| (corner[axis] - edge) * way >= 0.;
            let mut kept = 0;
            for at in 0..count {
                let [here, next] = [before[at], before[(at + 1) % count]];
                if inside(&here) {
                    shape[kept] = here;
                    kept += 1;
                }
                if inside(&here) != inside(&next) {
                    shape[kept] = crossing(here, next, axis, edge);
                    kept += 1;
                }
            }
            count = kept;
            if count == 0 {
                return;
            }
        }
    }
    for at in 2..count {
        each([shape[0], shape[at - 1], shape[at]]);
    }
}

/// Where a side meets an edge. It is worked out from the same end, whichever
/// way the side runs.
fn crossing(a: Point, b: Point, axis: usize, edge: f64) -> Point {
    let (a, b) = if a <= b { (a, b) } else { (b, a) };
    let other = 1 - axis;
    let share = (edge - a[axis]) / (b[axis] - a[axis]);
    let mut at = [edge; 2];
    at[other] = a[other] + (b[other] - a[other]) * share;
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size([a, b, c]: [Point; 3]) -> f64 {
        ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])).abs() / 2.
    }

    fn cut(corners: [Point; 3], area: &Bounds) -> Vec<[Point; 3]> {
        let mut all = Vec::new();
        within(corners, area, |triangle| all.push(triangle));
        all
    }

    #[test]
    fn only_what_is_inside_is_left() {
        let area = Bounds {
            min: [0.; 2],
            max: [4., 3.],
        };
        let inside = [[1., 1.], [2., 1.], [1., 2.]];
        assert_eq!(cut(inside, &area), [inside]);
        assert!(cut([[5., 0.], [9., 0.], [5., 9.]], &area).is_empty());
        // One that covers all of it, and one that shows a corner of it.
        let all = cut([[-20., -20.], [30., -20.], [-20., 30.]], &area);
        assert_eq!(all.iter().copied().map(size).sum::<f64>(), 12.);
        let corner = cut([[-2., -2.], [3., -2.], [-2., 3.]], &area);
        assert_eq!(corner.iter().copied().map(size).sum::<f64>(), 0.5);
        for triangle in all.iter().chain(&corner) {
            for [x, y] in triangle {
                assert!((0. ..=4.).contains(x) && (0. ..=3.).contains(y));
            }
        }
    }

    #[test]
    fn triangles_that_share_a_side_still_do() {
        let area = Bounds {
            min: [0.3, -1.7],
            max: [2.9, 3.1],
        };
        let [a, b] = [[-1.234, -5.1], [4.567, 7.3]];
        let on_side = |triangles: Vec<[Point; 3]>| {
            let along = |at: &Point| {
                let away = (b[0] - a[0]) * (at[1] - a[1]) - (b[1] - a[1]) * (at[0] - a[0]);
                away.abs() < 1e-9
            };
            let mut points: Vec<_> = (triangles.into_iter().flatten()).filter(along).collect();
            points.sort_by(|a, b| a.partial_cmp(b).unwrap());
            points.dedup();
            points
        };
        let one = on_side(cut([a, b, [-9., 4.]], &area));
        let other = on_side(cut([b, a, [8., -6.]], &area));
        assert_eq!(one.len(), 2);
        assert_eq!(one, other);
    }
}
