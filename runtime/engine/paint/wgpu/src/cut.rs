//! Outlines cut into triangles.
//!
//! A line sweeps down over the outline and stops at each corner and at each
//! crossing. Between two stops the same sides stand beside each other, so what
//! is inside is made of bands with two straight sides. Nothing here can fail
//! or lose a part of a shape: where numbers round, a band becomes a hair
//! wider or narrower than it should be.
mod flatten;
mod kept;

use flatten::{Chains, flatten};
pub(crate) use kept::{Cuts, Shape};
use nothing_picture::{Bounds, Outline, Rule};

/// Triangles that cover the inside of an outline exactly once.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cut {
    /// Three for each triangle, in the outline's units. No corner stands on
    /// the side of another triangle. So where triangles meet, both follow the
    /// same line, and nothing shows between them, however the shape is turned.
    pub(crate) corners: Vec<[f32; 2]>,
    /// The box around all of them.
    pub(crate) bounds: Bounds,
}

impl Cut {
    /// No line strays farther than `stray` from the curve it follows.
    pub(crate) fn new(outline: &Outline, stray: f64) -> Self {
        let (chains, rule) = flatten(outline, stray);
        let mut bands = Vec::new();
        for sides in apart(&chains) {
            sweep(&sides, rule, &mut bands);
        }
        let corners = triangles(bands);
        let edge = |pick: fn(f32, f32) -> f32, from: f32| {
            let pick = |edge: [f32; 2], at: &[f32; 2]| [pick(edge[0], at[0]), pick(edge[1], at[1])];
            corners.iter().fold([from; 2], pick)
        };
        let bounds = Bounds {
            min: edge(f32::min, f32::INFINITY),
            max: edge(f32::max, f32::NEG_INFINITY),
        };
        Self { corners, bounds }
    }

    /// Whether it is a box with level and upright sides.
    pub(crate) fn is_box(&self) -> bool {
        let Bounds { min, max } = self.bounds;
        let corner =
            |at: &[f32; 2]| (0..2).all(|axis| at[axis] == min[axis] || at[axis] == max[axis]);
        self.corners.len() == 6 && self.corners.iter().all(corner)
    }
}

/// A line of an outline that isn't level.
struct Side {
    top: [f64; 2],
    bottom: [f64; 2],
    slope: f64,
    /// 1 where the outline runs down along it, -1 where it runs up.
    turn: i32,
}

impl Side {
    fn new(from: [f32; 2], to: [f32; 2]) -> Option<Self> {
        let [from, to] = [from, to].map(|point| point.map(f64::from));
        let (top, bottom, turn) = if from[1] < to[1] {
            (from, to, 1)
        } else if to[1] < from[1] {
            (to, from, -1)
        } else {
            return None;
        };
        Some(Self {
            top,
            bottom,
            slope: (bottom[0] - top[0]) / (bottom[1] - top[1]),
            turn,
        })
    }

    /// Where it is at a height. Both ends come out exactly.
    fn at(&self, y: f64) -> f64 {
        if y <= self.top[1] {
            self.top[0]
        } else if y >= self.bottom[1] {
            self.bottom[0]
        } else {
            self.top[0] + (y - self.top[1]) * self.slope
        }
    }

    /// Where two sides that stand beside each other at `y` change places
    /// farther down. How they stand where the shorter one ends decides
    /// whether they do. So no crossing is missed, and none comes twice.
    fn crossing(&self, right: &Self, y: f64) -> f64 {
        let end = self.bottom[1].min(right.bottom[1]);
        if self.at(end) <= right.at(end) {
            return f64::INFINITY;
        }
        let gap = right.at(y) - self.at(y);
        let closing = self.slope - right.slope;
        if gap > 0. && closing > 0. {
            (y + gap / closing).min(end)
        } else {
            y
        }
    }

    /// Whether it stands to the left of another one, just below `y`.
    fn before(&self, other: &Self, y: f64) -> bool {
        let end = self.bottom[1].min(other.bottom[1]);
        let [here, there] = [y, end].map(|y| (self.at(y), other.at(y)));
        here.0 < here.1 || here.0 == here.1 && there.0 < there.1
    }
}

/// A part of the inside between two sides.
struct Band {
    /// The heights of its top and its bottom.
    from: f32,
    to: f32,
    /// Its left and its right end, at the top and at the bottom.
    top: [f32; 2],
    bottom: [f32; 2],
}

/// A side that the line crosses right now.
struct Standing {
    side: usize,
    /// The next one to the right, and where the two change places.
    beside: Option<usize>,
    crossing: f64,
    /// The band whose left side it is: the right side, and where it began.
    band: Option<(usize, f64)>,
}

/// Cut everything inside of some closed chains into bands.
fn sweep(sides: &[Side], rule: Rule, bands: &mut Vec<Band>) {
    let mut end = |left: usize, right: usize, from: f64, to: f64| {
        if from < to {
            let at = |y| [left, right].map(|side| sides[side].at(y) as f32);
            bands.push(Band {
                from: from as f32,
                to: to as f32,
                top: at(from),
                bottom: at(to),
            });
        }
    };
    let mut waiting = sides.iter().enumerate().peekable();
    let mut standing = Vec::<Standing>::new();
    loop {
        let next = waiting.peek().map(|(_, side)| side.top[1]);
        let stops = standing
            .iter()
            .map(|it| it.crossing.min(sides[it.side].bottom[1]));
        let Some(y) = stops.chain(next).reduce(f64::min) else {
            return;
        };
        standing.retain(|it| {
            let ends = sides[it.side].bottom[1] <= y;
            if ends && let Some((right, from)) = it.band {
                end(it.side, right, from, y);
            }
            !ends
        });
        while let Some((side, new)) = waiting.next_if(|(_, side)| side.top[1] <= y) {
            let place = standing.partition_point(|it| sides[it.side].before(new, y));
            standing.insert(
                place,
                Standing {
                    side,
                    beside: None,
                    crossing: f64::INFINITY,
                    band: None,
                },
            );
        }
        settle(sides, &mut standing, y);
        for (left, right) in insides(sides, &standing, rule) {
            let it = &mut standing[left];
            if let Some((old, from)) = it.band
                && Some(old) != right
            {
                end(it.side, old, from, y);
                it.band = None;
            }
            if it.band.is_none() {
                it.band = right.map(|right| (right, y));
            }
        }
    }
}

/// Let sides that cross here change places, and find out where the others do.
fn settle(sides: &[Side], standing: &mut [Standing], y: f64) {
    let mut at = 0;
    while at < standing.len() {
        let beside = standing.get(at + 1).map(|it| it.side);
        let it = &mut standing[at];
        if it.beside != beside {
            it.beside = beside;
            it.crossing = beside.map_or(f64::INFINITY, |right| {
                sides[it.side].crossing(&sides[right], y)
            });
        }
        if it.crossing <= y {
            standing.swap(at, at + 1);
            at = at.saturating_sub(1);
        } else {
            at += 1;
        }
    }
}

/// For each standing side, the side that ends the inside to its right, if
/// that begins there.
fn insides(sides: &[Side], standing: &[Standing], rule: Rule) -> Vec<(usize, Option<usize>)> {
    let is_inside = |around: i32| match rule {
        Rule::NonZero => around != 0,
        Rule::EvenOdd => around % 2 != 0,
    };
    let mut found = Vec::with_capacity(standing.len());
    let mut around = 0;
    let mut open = None;
    for (at, it) in standing.iter().enumerate() {
        let was = is_inside(around);
        around += sides[it.side].turn;
        found.push((at, None));
        match (was, is_inside(around)) {
            (false, true) => open = Some(at),
            (true, false) => {
                let left: usize = open.take().expect("what ends has begun");
                found[left].1 = Some(it.side);
            }
            _ => {}
        }
    }
    found
}

/// The sides of chains, from the top down, in groups whose boxes are apart.
/// The letters of a text are swept one by one.
fn apart(chains: &Chains) -> Vec<Vec<Side>> {
    struct Part {
        sides: Vec<Side>,
        min: [f32; 2],
        max: [f32; 2],
    }
    let mut parts = Vec::with_capacity(chains.ends.len());
    let mut from = 0;
    for &end in &chains.ends {
        let points = &chains.points[from..end];
        from = end;
        let next = points.iter().cycle().skip(1);
        let sides: Vec<_> = points
            .iter()
            .zip(next)
            .filter_map(|(&a, &b)| Side::new(a, b))
            .collect();
        if sides.is_empty() {
            continue;
        }
        let edge = |pick: fn(f32, f32) -> f32| {
            [0, 1].map(|axis| points.iter().map(|at| at[axis]).reduce(pick).unwrap())
        };
        parts.push(Part {
            sides,
            min: edge(f32::min),
            max: edge(f32::max),
        });
    }
    parts.sort_by(|a, b| a.min[0].total_cmp(&b.min[0]));
    let mut groups = Vec::<Part>::new();
    // Everything before this one ends to the left of what is still to come.
    let mut done = 0;
    for mut part in parts {
        // A group that grows can reach others that were apart before.
        loop {
            let touches = |other: &Part| {
                (0..2).all(|axis| {
                    other.min[axis] <= part.max[axis] && part.min[axis] <= other.max[axis]
                })
            };
            let Some(at) = groups[done..].iter().position(touches) else {
                break;
            };
            let other = groups.swap_remove(done + at);
            for axis in 0..2 {
                part.min[axis] = part.min[axis].min(other.min[axis]);
                part.max[axis] = part.max[axis].max(other.max[axis]);
            }
            part.sides.extend(other.sides);
        }
        groups.push(part);
        // The next one starts here or farther right.
        let left = groups.last().unwrap().min[0];
        while groups.get(done).is_some_and(|group| group.max[0] < left) {
            done += 1;
        }
    }
    let mut groups: Vec<_> = groups.into_iter().map(|part| part.sides).collect();
    for sides in &mut groups {
        sides.sort_by(|a, b| a.top[1].total_cmp(&b.top[1]));
    }
    groups
}

/// Cut bands into triangles. Where the corner of one band stands on the top or
/// the bottom of another, that one gets a corner there too.
fn triangles(bands: Vec<Band>) -> Vec<[f32; 2]> {
    let ends = bands.iter().flat_map(|band| {
        let [top, bottom] =
            [(band.from, band.top), (band.to, band.bottom)].map(|(y, ends)| ends.map(|x| [y, x]));
        top.into_iter().chain(bottom)
    });
    let mut stops: Vec<[f32; 2]> = ends.collect();
    let order = |a: &[f32; 2], b: &[f32; 2]| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]));
    stops.sort_unstable_by(order);
    stops.dedup();
    let between = |y: f32, [left, right]: [f32; 2]| {
        let from = stops.partition_point(|stop| order(stop, &[y, left]).is_le());
        let to = stops.partition_point(|stop| order(stop, &[y, right]).is_lt());
        let inner = stops.get(from..to).unwrap_or_default();
        let last = (left != right).then_some(right);
        let xs = [left].into_iter().chain(inner.iter().map(|stop| stop[1]));
        xs.chain(last).map(move |x| [x, y])
    };
    let mut corners = Vec::with_capacity(bands.len() * 6);
    let (mut top, mut bottom) = (Vec::new(), Vec::new());
    for band in &bands {
        top.clear();
        top.extend(between(band.from, band.top));
        bottom.clear();
        bottom.extend(between(band.to, band.bottom));
        let (mut above, mut below) = (0, 0);
        // Step along both, always where the next corner is nearer.
        loop {
            let [next_above, next_below] =
                [top.get(above + 1), bottom.get(below + 1)].map(|next| next.copied());
            let steps_above = match (next_above, next_below) {
                (Some(a), Some(b)) => a[0] - top[0][0] <= b[0] - bottom[0][0],
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => break,
            };
            let [a, b] = [top[above], bottom[below]];
            if steps_above {
                corners.extend([a, top[above + 1], b]);
                above += 1;
            } else {
                corners.extend([a, bottom[below + 1], b]);
                below += 1;
            }
        }
    }
    corners
}

#[cfg(test)]
mod tests;
