//! Sums with points, and with the ways between them.

/// A point, or the way from one to another.
pub type Point = [f64; 2];

pub(crate) fn minus(to: Point, from: Point) -> Point {
    [to[0] - from[0], to[1] - from[1]]
}

pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

pub(crate) fn length([x, y]: Point) -> f64 {
    x.hypot(y)
}
