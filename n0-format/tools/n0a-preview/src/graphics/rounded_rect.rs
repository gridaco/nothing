use super::{Point, trim};
use std::{f64::consts::FRAC_PI_2, fmt::Write};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct RoundedRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    radii: [f64; 4],
}

#[derive(Clone, Copy)]
struct Segment {
    start: Point,
    end: Point,
    arc: Option<(f64, Point, Point)>,
}

impl RoundedRect {
    pub(super) fn new(x: f64, y: f64, width: f64, height: f64, radii: [f64; 4]) -> Option<Self> {
        if width == 0.0 || height == 0.0 {
            return None;
        }
        let [tl, tr, br, bl] = radii;
        let ratio = |edge, a: f64, b: f64| {
            let sum = a + b;
            if sum.is_infinite() {
                (edge / 2.0) / (a / 2.0 + b / 2.0)
            } else if sum > edge {
                edge / sum
            } else {
                1.0
            }
        };
        let scale = ratio(width, tl, tr)
            .min(ratio(width, bl, br))
            .min(ratio(height, tl, bl))
            .min(ratio(height, tr, br));
        let radii = radii.map(|r| scale * r);
        radii.iter().any(|&r| r > 0.0).then_some(Self {
            x,
            y,
            width,
            height,
            radii,
        })
    }

    pub(super) fn bounds(self) -> (f64, f64, f64, f64) {
        (self.x, self.y, self.width, self.height)
    }

    pub(super) fn radii(self) -> [f64; 4] {
        self.radii
    }

    pub(super) fn contains_point(self, (x, y): Point) -> bool {
        let (left, top, width, height) = self.bounds();
        let (right, bottom) = (left + width, top + height);
        if x < left || x > right || y < top || y > bottom {
            return false;
        }
        let [tl, tr, br, bl] = self.radii;
        [
            (x - left, y - top, tl),
            (right - x, y - top, tr),
            (right - x, bottom - y, br),
            (x - left, bottom - y, bl),
        ]
        .into_iter()
        .all(|(dx, dy, r)| dx >= r || dy >= r || ((r - dx) / r).hypot((r - dy) / r) <= 1.0)
    }

    pub(super) fn contains_rounded(self, inner: Self) -> bool {
        let left = inner.x - self.x;
        let top = inner.y - self.y;
        let right = self.width - (left + inner.width);
        let bottom = self.height - (top + inner.height);
        if [left, top, right, bottom]
            .into_iter()
            .any(|inset| inset < 0.0)
        {
            return false;
        }
        // Moving both inner edges inward by the smaller inset reduces the
        // required corner radius by that inset. Extra inset only adds clearance.
        let insets = [
            left.min(top),
            right.min(top),
            right.min(bottom),
            left.min(bottom),
        ];
        self.radii
            .into_iter()
            .zip(inner.radii)
            .zip(insets)
            .all(|((outer, inner), inset)| outer - inset <= inner)
    }

    fn segments(self) -> impl Iterator<Item = Segment> {
        let (x, y, width, height) = self.bounds();
        let (right, bottom) = (x + width, y + height);
        let [tl, tr, br, bl] = self.radii;
        let corners = [
            (
                tr,
                (right - tr, y),
                (right, y + tr),
                (right - tr, y + tr),
                (0.0, -1.0),
            ),
            (
                br,
                (right, bottom - br),
                (right - br, bottom),
                (right - br, bottom - br),
                (1.0, 0.0),
            ),
            (
                bl,
                (x + bl, bottom),
                (x, bottom - bl),
                (x + bl, bottom - bl),
                (0.0, 1.0),
            ),
            (tl, (x, y + tl), (x + tl, y), (x + tl, y + tl), (-1.0, 0.0)),
        ];
        let mut previous = (x + tl, y);
        corners
            .into_iter()
            .flat_map(move |(radius, start, end, center, direction)| {
                let side = Segment {
                    start: previous,
                    end: start,
                    arc: None,
                };
                previous = end;
                let arc = Segment {
                    start,
                    end,
                    arc: Some((radius, center, direction)),
                };
                [Some(side), (radius > 0.0).then_some(arc)]
                    .into_iter()
                    .flatten()
            })
    }

    pub(super) fn path(self) -> String {
        let mut path = String::new();
        for segment in self.segments() {
            segment.append(&mut path, 0.0, 1.0);
        }
        path.push('Z');
        path
    }

    /// Use exactly the same straight sides and circular arcs as stroke trim.
    pub(super) fn attachment(self, share: f64) -> Result<(Point, f64), &'static str> {
        let perimeter: f64 = self.segments().map(Segment::length).sum();
        if !perimeter.is_finite() {
            return Err("the point is not finite");
        }
        let distance = share * perimeter;
        let mut offset = 0.0;
        for segment in self.segments() {
            let length = segment.length();
            if distance < offset + length {
                let t = (distance - offset) / length;
                return Ok((segment.point(t), segment.direction(t)));
            }
            offset += length;
        }
        // A share just short of one can round to a full perimeter.
        let first = self
            .segments()
            .find(|s| s.length() > 0.0)
            .ok_or("the point is not finite")?;
        Ok((first.start, first.direction(0.0)))
    }

    pub(super) fn trim(self, path: &str, start: f64, end: f64) -> Result<String, &'static str> {
        if start >= end || path.is_empty() {
            return Ok(String::new());
        }
        if trim::covers_full_turn(start, end) {
            return Ok(path.to_owned());
        }
        let mut length = 0.0;
        let segments: Vec<_> = self
            .segments()
            .map(|segment| {
                let offset = length;
                let size = segment.length();
                length += size;
                (segment, offset, size)
            })
            .collect();
        if !length.is_finite() {
            return Err("contour length exceeds preview precision");
        }

        let mut selected = String::new();
        for (from, to) in trim::turn_ranges(start, end) {
            for &(segment, offset, size) in &segments {
                let left = (from * length).max(offset);
                let right = (to * length).min(offset + size);
                if left < right {
                    segment.append(
                        &mut selected,
                        (left - offset) / size,
                        ((right - offset) / size).min(1.0),
                    );
                }
            }
        }
        Ok(selected)
    }
}

impl Segment {
    fn direction(self, t: f64) -> f64 {
        let (dx, dy) = match self.arc {
            Some((_, _, (dx, dy))) => {
                let (sin, cos) = (t * FRAC_PI_2).sin_cos();
                (-dx * sin - dy * cos, dx * cos - dy * sin)
            }
            None => (self.end.0 - self.start.0, self.end.1 - self.start.1),
        };
        dy.atan2(dx).to_degrees()
    }
    fn length(self) -> f64 {
        match self.arc {
            Some((radius, ..)) => radius * FRAC_PI_2,
            None => (self.end.0 - self.start.0).hypot(self.end.1 - self.start.1),
        }
    }

    fn point(self, t: f64) -> Point {
        if t == 0.0 {
            return self.start;
        }
        if t == 1.0 {
            return self.end;
        }
        match self.arc {
            Some((r, (cx, cy), (dx, dy))) => {
                let (sin, cos) = (t * FRAC_PI_2).sin_cos();
                (
                    cx + r * (dx * cos - dy * sin),
                    cy + r * (dx * sin + dy * cos),
                )
            }
            None => (
                self.start.0 + t * (self.end.0 - self.start.0),
                self.start.1 + t * (self.end.1 - self.start.1),
            ),
        }
    }

    fn append(self, path: &mut String, from: f64, to: f64) {
        if path.is_empty() {
            let (x, y) = self.point(from);
            write!(path, "M{x} {y}").unwrap();
        }
        let (x, y) = self.point(to);
        match self.arc {
            Some((r, ..)) => write!(path, "A{r} {r} 0 0 1 {x} {y}").unwrap(),
            None => write!(path, "L{x} {y}").unwrap(),
        }
    }
}
