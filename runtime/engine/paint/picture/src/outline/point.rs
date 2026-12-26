//! Sums with points, and with the ways between them.

/// A point, or the way from one to another.
pub type Point = [f64; 2];

pub(crate) fn minus(to: Point, from: Point) -> Point {
    [to[0] - from[0], to[1] - from[1]]
}

/// A point that lies so far along a way.
pub(crate) fn away(from: Point, way: Point, far: f64) -> Point {
    [from[0] + way[0] * far, from[1] + way[1] * far]
}

pub(crate) fn dot(a: Point, b: Point) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

/// Above zero if the second way turns clockwise from the first one, as seen
/// with y running down.
pub(crate) fn cross(a: Point, b: Point) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}

pub(crate) fn length([x, y]: Point) -> f64 {
    x.hypot(y)
}

/// A quarter turn clockwise.
pub(crate) fn right([x, y]: Point) -> Point {
    [-y, x]
}

/// How far one way turns into another one, in radians, clockwise.
pub(crate) fn turn(from: Point, to: Point) -> f64 {
    cross(from, to).atan2(dot(from, to))
}
