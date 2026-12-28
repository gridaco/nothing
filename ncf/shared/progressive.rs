//! Progressive stretch brushes. Keep the fit on the authored contour.
//! Clip the ink in the artwork box, before the bend merges crossing passes.
//! A bristle's reach determines what can show, never what gets added.

type Point = [f64; 2];
type Ring = Vec<Point>;
type Result<T> = std::result::Result<T, &'static str>;
const TOO_LARGE: &str = "progressive brush needs too many intersections";

#[derive(Clone, Copy, Debug)]
pub struct Window {
    use_tip: bool,
    w: f64,
    length: f64,
    head: f64,
    tail: f64,
    scale: f64,
    near: f64,
    far: f64,
    start: f64,
    end: f64,
}

impl Window {
    /// Bounds are fractions of this particular original contour. All
    /// distances, including width and length, use the same units.
    pub fn new(
        [w, h]: Point,
        length: f64,
        width: f64,
        [head, tail]: Point,
        [lo, hi]: Point,
    ) -> Self {
        let protected = head + tail;
        let scale = width / h;
        let (scale, near, far) = if protected == 0. {
            (0., 0., length)
        } else if scale >= length / protected {
            let scale = length / protected;
            let join = if tail == 0. { length } else { head * scale };
            (scale, join, join)
        } else {
            (scale, head * scale, length - tail * scale)
        };
        Self {
            use_tip: true,
            w,
            length,
            head,
            tail,
            scale,
            near,
            far,
            start: lo * length,
            end: hi * length,
        }
    }

    /// The mesh footprint for a PNG only needs the two straight cuts.
    /// The texture carries the actual bristle limits.
    #[allow(dead_code)] // Only Nothing builds a separate mesh footprint.
    pub fn without_tip(mut self) -> Self {
        // Preserve both slices for the inverse fit.
        self.use_tip = false;
        self
    }

    /// Whether the reveal shows something before a turn, and after it.
    /// Only a turn strictly inside the reveal sweeps its column. The
    /// same decimal station can round differently when measured along
    /// the path and when sampled as a fraction of its total length.
    pub fn shows(self, at: f64, [x, y]: Point, precision: f64) -> [bool; 2] {
        let error = 2. * precision * at.max(x.abs()).max(y.abs());
        [
            self.start == 0. || at - self.start > error,
            self.end == self.length || self.end - at > error,
        ]
    }

    fn distance(self, x: f64) -> f64 {
        if x <= self.head {
            x * self.scale
        } else if x >= self.w - self.tail {
            self.length - (self.w - x) * self.scale
        } else {
            self.near + (x - self.head) * (self.far - self.near) / (self.w - self.head - self.tail)
        }
    }

    /// When the ends meet, the collapsed middle is a jump. At the cut
    /// keep only the side that extends into the selected interval.
    fn x(self, d: f64, after: bool) -> f64 {
        if d <= 0. {
            return 0.;
        }
        if d >= self.length {
            return self.w;
        }
        if d < self.near || (d == self.near && !after && self.scale > 0.) {
            return d / self.scale;
        }
        if d > self.far || (d == self.far && after && self.scale > 0.) {
            return self.w - (self.length - d) / self.scale;
        }
        self.head + (d - self.near) * (self.w - self.head - self.tail) / (self.far - self.near)
    }

    /// Limit source alpha by how much the advancing bristles have
    /// uncovered. Scan each source row once from the right. Interpolating
    /// the suffix maximum keeps it monotone even across a hole in the tip.
    /// The sweep also clips at the exact trim distances, independently
    /// of the resolution of the mask.
    pub fn limit_alpha(self, alpha: &[u8], [w, h]: [usize; 2]) -> Vec<u8> {
        let mut out = alpha.to_vec();
        if !self.shaped() || w == 0 || h == 0 {
            return out;
        }
        let mut maxima = vec![0u8; w];
        for row in out.chunks_exact_mut(w) {
            let mut highest = 0;
            for (i, &a) in row.iter().enumerate().rev() {
                highest = highest.max(a);
                maxima[i] = highest;
            }
            for (i, a) in row.iter_mut().enumerate().rev() {
                let remaining = self.end - self.distance(i as f64 + 0.5);
                if remaining >= self.tail * self.scale {
                    break;
                }
                // End-slice coordinates are in the original PNG pixel grid.
                let x = (self.w - remaining / self.scale - 0.5).clamp(0., (w - 1) as f64);
                let j = x as usize;
                let here = f64::from(maxima[j]);
                let next = f64::from(maxima[(j + 1).min(w - 1)]);
                let limit = (here + (next - here) * (x - j as f64)).round() as u8;
                *a = (*a).min(limit);
            }
        }
        out
    }

    fn shaped(self) -> bool {
        self.use_tip && self.end < self.length && self.tail > 0. && self.scale > 0.
    }

    /// Intersect the resolved, nonzero ink with a horizontal interval
    /// per row. Each exterior span is projected onto the corresponding
    /// boundary. This preserves winding, including holes and separated
    /// islands, without turning separate bristles into overlapping coats.
    pub fn clip(self, rings: &[Ring]) -> Result<Vec<Ring>> {
        if self.end <= self.start {
            return Ok(Vec::new());
        }
        let left = self.x(self.start, true);
        let right = self.x(self.end, false);
        let early = if self.shaped() {
            self.x(self.end - self.tail * self.scale, false)
        } else {
            right
        };
        let front = self.front(rings)?;
        let mut out = Vec::new();
        let mut work = 0usize;
        for ring in rings {
            if ring.len() < 3 {
                continue;
            }
            let mut polygon = Vec::new();
            let mut push = |p: Point| {
                if polygon.last() != Some(&p) {
                    polygon.push(p)
                }
            };
            let mut previous = *ring.last().unwrap();
            for &point in ring {
                let [a, b] = [previous, point];
                previous = point;
                if a[1] == b[1] {
                    // At a jump the incoming and outgoing edges trace the
                    // horizontal ledge. Keep both ends on the same side.
                    let i = front.partition_point(|e| e.b[1] <= a[1]);
                    let high = front.get(i).or(front.last()).map_or(right, |e| e.x(a[1]));
                    push([a[0].clamp(left, high), a[1]]);
                    push([b[0].clamp(left, high), b[1]]);
                    continue;
                }
                let straight = Edge::new([right, a[1]], [right, b[1]]);
                let cuts = if a[0].max(b[0]) <= early || front.is_empty() {
                    std::slice::from_ref(&straight)
                } else {
                    let first = front.partition_point(|e| e.b[1] <= straight.a[1]);
                    let last = front.partition_point(|e| e.a[1] < straight.b[1]);
                    &front[first..last]
                };
                work += cuts.len();
                if work > 16_777_216 {
                    return Err(TOO_LARGE);
                }
                let edge = Edge::new(a, b);
                for j in 0..cuts.len() {
                    let limit = cuts[if a[1] < b[1] { j } else { cuts.len() - 1 - j }];
                    let y0 = a[1].clamp(limit.a[1], limit.b[1]);
                    let y1 = b[1].clamp(limit.a[1], limit.b[1]);
                    if y0 == y1 {
                        continue;
                    }
                    let mut ts = [0., 1., 1., 1.];
                    // A segment is linear until it meets either cut.
                    for (i, [p, q]) in [
                        [edge.x(y0) - left, edge.x(y1) - left],
                        [edge.x(y0) - limit.x(y0), edge.x(y1) - limit.x(y1)],
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        if (p < 0.) != (q < 0.) {
                            ts[i + 2] = p / (p - q);
                        }
                    }
                    ts.sort_by(f64::total_cmp);
                    for t in ts {
                        let y = if t == 1. { y1 } else { y0 + t * (y1 - y0) };
                        let x = edge.x(y);
                        let high = limit.x(y);
                        push([x.min(high).max(left), y]);
                    }
                }
            }
            if polygon.len() > 1 && polygon.first() == polygon.last() {
                polygon.pop();
            }
            if polygon.len() >= 3 {
                // An entire ring outside the selection projects onto its
                // boundary in both directions. Discard that zero-area loop.
                let area = polygon
                    .iter()
                    .zip(polygon.iter().cycle().skip(1))
                    .map(|(a, b)| (a[0] - left + b[0] - left) * (b[1] - a[1]))
                    .sum::<f64>();
                if area != 0. {
                    out.push(polygon);
                }
            }
        }
        Ok(out)
    }

    /// Where each row of the ink ends if that follows the protected end,
    /// from the top down. Otherwise it is empty, and all rows end at the
    /// same x.
    ///
    /// In the resolved SVG outline, edges do not cross. Between two
    /// successive vertex heights the rightmost edge gives the exact
    /// reach of the ink in the protected end. Retain discontinuities
    /// between bristles, rather than joining across empty rows.
    pub fn front(self, rings: &[Ring]) -> Result<Vec<Edge>> {
        if !self.shaped() {
            return Ok(Vec::new());
        }
        let left = self.x(self.start, true);
        let mut edges = Vec::new();
        // Only the end can change the frontier. Include the vertical
        // extent of the rest so rows without a tip still get a cut.
        let mut heights = Vec::new();
        let (mut top, mut bottom) = (f64::INFINITY, f64::NEG_INFINITY);
        for ring in rings {
            let Some(mut prev) = ring.last().copied() else {
                continue;
            };

            for &p in ring {
                if !p.iter().all(|v| v.is_finite()) {
                    return Err("nonfinite progressive brush outline");
                }
                top = top.min(p[1]);
                bottom = bottom.max(p[1]);
                if prev[1] != p[1] && prev[0].max(p[0]) >= self.w - self.tail {
                    heights.extend([prev[1], p[1]]);
                    edges.push(Edge::new(prev, p));
                }
                prev = p;
            }
        }
        if top >= bottom {
            return Ok(Vec::new());
        }
        heights.extend([top, bottom]);
        heights.sort_unstable_by(f64::total_cmp);
        heights.dedup();
        edges.sort_unstable_by(|l, r| l.a[1].total_cmp(&r.a[1]));
        let mut pending = edges.into_iter().peekable();
        let mut active = Vec::<Edge>::new();
        let mut visits = 0;
        let mut front = Vec::new();
        let root = self.end - self.tail * self.scale;
        for band in heights.windows(2) {
            let (lo, hi) = (band[0], band[1]);
            active.retain(|edge| edge.b[1] > lo);
            while pending.peek().is_some_and(|e| e.a[1] <= lo) {
                active.push(pending.next().unwrap());
            }
            visits += active.len();
            if visits > 67_108_864 {
                return Err(TOO_LARGE);
            }
            let mid = (lo + hi) * 0.5;
            let outer = active.iter().max_by(|a, b| a.x(mid).total_cmp(&b.x(mid)));
            let reveal =
                |y| outer.map_or(root, |edge| self.end - (self.w - edge.x(y)) * self.scale);
            let (d0, d1) = (reveal(lo), reveal(hi));
            // Map the front through the inverse full-contour fit. Break
            // at the end of a slice, the visible start and empty rows.
            let mut knots = [0., 1., 1., 1., 1., 1.];
            for (i, station) in [root, self.start, self.near, self.far]
                .into_iter()
                .enumerate()
            {
                if d0.min(d1) < station && station < d0.max(d1) {
                    knots[i + 2] = (station - d0) / (d1 - d0);
                }
            }
            knots.sort_by(f64::total_cmp);
            for t in knots.windows(2) {
                if t[0] == t[1] {
                    continue;
                }
                let at = |t: f64, after| {
                    let y = if t == 1. { hi } else { lo + t * (hi - lo) };
                    let distance = (d0 + t * (d1 - d0)).max(root);
                    [self.x(distance, after).max(left), y]
                };
                let a = at(t[0], d0 < d1);
                let b = at(t[1], d1 < d0);
                if a[1] < b[1] {
                    front.push(Edge { a, b });
                }
            }
        }
        Ok(front)
    }
}

/// Its first point is never lower than its second one.
#[derive(Clone, Copy)]
pub struct Edge {
    pub a: Point,
    pub b: Point,
}
impl Edge {
    pub fn new(a: Point, b: Point) -> Self {
        if a[1] < b[1] {
            Self { a, b }
        } else {
            Self { a: b, b: a }
        }
    }
    pub fn x(self, y: f64) -> f64 {
        if y <= self.a[1] {
            return self.a[0];
        }
        if y >= self.b[1] {
            return self.b[0];
        }
        self.a[0] + (self.b[0] - self.a[0]) * ((y - self.a[1]) / (self.b[1] - self.a[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covers(rings: &[Ring], [x, y]: Point) -> bool {
        let mut winding = 0;
        for ring in rings {
            for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                if (a[1] > y) != (b[1] > y) && a[0] + (y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]) > x
                {
                    winding += if a[1] < b[1] { 1 } else { -1 };
                }
            }
        }
        winding != 0
    }

    #[test]
    fn sloping_tip_and_diagonal_cut_keep_holes_and_islands() -> Result<()> {
        // The upper bristle falls short by y. The lower has no ink
        // in the protected region. An interior ring cuts out paper.
        let art = [
            vec![[0., 0.], [20., 0.], [16., 4.], [4., 4.]],
            vec![[6., 1.], [6., 3.], [8., 3.], [8., 1.]],
            vec![[0., 5.], [14., 5.], [14., 6.], [0., 6.]],
        ];
        for tail in [0., 5.] {
            let cut = Window::new([20., 6.], 20., 6., [0., tail], [0.1, 0.6]).clip(&art)?;
            for i in 0..80 {
                for j in 0..24 {
                    let p = [i as f64 * 0.25 + 0.08, j as f64 * 0.25 + 0.13];
                    let lag = p[1].min(tail);
                    let expected = covers(&art, p) && p[0] >= 2. && p[0] < 12. - lag;
                    assert_eq!(covers(&cut, p), expected, "tail {tail}, point {p:?}");
                }
            }
        }
        Ok(())
    }

    #[test]
    fn advancing_soft_end_does_not_erase_or_darken_ink() {
        let alpha = [255, 0, 255, 255, 255, 128, 0, 64];
        let reveal =
            |end| Window::new([8., 1.], 8., 1., [0., 3.], [0., end]).limit_alpha(&alpha, [8, 1]);
        let mut previous = vec![0; alpha.len()];
        for i in 0..=32 {
            let current = reveal(i as f64 / 32.);
            for j in 0..alpha.len() {
                assert!(previous[j] <= current[j] && current[j] <= alpha[j]);
            }
            previous = current;
        }
        // A fractional sample between the two running maxima, 64 and 128.
        assert_eq!(reveal(4.5 / 8.)[2], 96);
        assert_eq!(reveal(7.99 / 8.)[5], 127);
        assert_eq!(previous, alpha);
    }
}
