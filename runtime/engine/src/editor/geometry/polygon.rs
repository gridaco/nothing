//! Points, boxes and polygons in the pixels of the picture.
pub(super) type Point = [f64; 2];
/// Left, top, right, bottom.
pub(super) type Bounds = [f64; 4];

/// Clockwise from the top left.
pub(super) fn corners([l, t, r, b]: Bounds) -> [Point; 4] {
    [[l, t], [r, t], [r, b], [l, b]]
}

pub(super) fn bounds_of(points: impl IntoIterator<Item = Point>) -> Option<Bounds> {
    let mut points = points.into_iter();
    let [x, y] = points.next()?;
    Some(points.fold([x, y, x, y], |[l, t, r, b], [x, y]| {
        [l.min(x), t.min(y), r.max(x), b.max(y)]
    }))
}

/// What lies of a convex polygon inside of a box.
pub(super) fn cut(mut polygon: Vec<Point>, bounds: Bounds) -> Vec<Point> {
    for (side, edge) in bounds.into_iter().enumerate() {
        let Some(&last) = polygon.last() else { break };
        // How far inside of this side a point lies.
        let inside = |point: Point| {
            let along = point[side % 2];
            if side < 2 { along - edge } else { edge - along }
        };
        let mut previous = last;
        let mut before = inside(last);
        let mut kept = Vec::with_capacity(polygon.len() + 1);
        for point in polygon {
            let after = inside(point);
            if (before < 0.) != (after < 0.) {
                let t = before / (before - after);
                kept.push(std::array::from_fn(|i| {
                    previous[i] + t * (point[i] - previous[i])
                }));
            }
            if after >= 0. {
                kept.push(point);
            }
            previous = point;
            before = after;
        }
        polygon = kept;
    }
    polygon
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_polygon_keeps_what_lies_in_the_box() {
        let diamond = vec![[10., 0.], [20., 10.], [10., 20.], [0., 10.]];
        let whole = cut(diamond.clone(), [-5., 0., 25., 20.]);
        assert_eq!(whole, diamond);
        assert_eq!(cut(diamond.clone(), [21., 0., 25., 20.]), [[0.; 2]; 0]);
        let without_its_left_corner = [[5., 5.], [10., 0.], [20., 10.], [10., 20.], [5., 15.]];
        assert_eq!(cut(diamond, [5., 0., 25., 20.]), without_its_left_corner);
    }
}
