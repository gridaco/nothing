//! A line sweeps down over an outline and cuts what is inside into bands.
//!
//! It stops wherever a side begins or ends and wherever two sides cross.
//! Between two stops the same sides stand beside each other. A stop looks only
//! at the sides that change there, so a long row of shapes takes no longer than
//! the same shapes one by one.
use nothing_picture::Rule;
use std::{cmp::Ordering, collections::BinaryHeap};

/// A line of an outline that isn't level.
pub(super) struct Side {
    top: [f64; 2],
    bottom: [f64; 2],
    slope: f64,
    /// 1 where the outline runs down along it, -1 where it runs up.
    turn: i32,
    /// The one that goes on where this one ends.
    below: Option<usize>,
}

impl Side {
    /// Add the sides of a chain that a last line closes.
    pub(super) fn add(points: &[[f32; 2]], sides: &mut Vec<Self>) {
        let first = sides.len();
        let next = points.iter().cycle().skip(1);
        let lines = points.iter().zip(next);
        sides.extend(lines.filter_map(|(&from, &to)| Self::new(from, to)));
        let count = sides.len() - first;
        for at in 0..count {
            let side = &sides[first + at];
            let along = if side.turn > 0 {
                at + 1
            } else {
                at + count - 1
            };
            let below = first + along % count;
            let goes_on = sides[below].turn == side.turn && sides[below].top == side.bottom;
            sides[first + at].below = goes_on.then_some(below);
        }
    }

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
            below: None,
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
pub(super) struct Band {
    /// The heights of its top and its bottom.
    pub(super) from: f32,
    pub(super) to: f32,
    /// Its left and its right end, at the top and at the bottom.
    pub(super) top: [f32; 2],
    pub(super) bottom: [f32; 2],
}

/// Cut everything inside of some closed chains into bands.
pub(super) fn sweep(sides: &[Side], rule: Rule) -> Vec<Band> {
    let mut goes_on = vec![false; sides.len()];
    for below in sides.iter().filter_map(|side| side.below) {
        goes_on[below] = true;
    }
    let mut begins: Vec<_> = (0..sides.len()).filter(|&side| !goes_on[side]).collect();
    let order = |a: [f64; 2], b: [f64; 2]| a[1].total_cmp(&b[1]).then(a[0].total_cmp(&b[0]));
    begins.sort_by(|&a, &b| order(sides[a].top, sides[b].top));
    let mut begins = begins.into_iter().peekable();
    let mut line = Line::new(sides, rule);
    loop {
        let next = begins.peek().map(|&side| sides[side].top[1]);
        let stop = line.stops.peek().map(|stop| stop.y);
        let Some(y) = next.into_iter().chain(stop).reduce(f64::min) else {
            return line.bands;
        };
        while line.stops.peek().is_some_and(|stop| stop.y <= y) {
            let stop = line.stops.pop().expect("there is one");
            line.stop(stop);
        }
        line.settle(y);
        while let Some(side) = begins.next_if(|&side| sides[side].top[1] <= y) {
            line.begin(side, y);
        }
        line.settle(y);
        line.count(y);
        line.find_edges(y);
        line.pair(y);
    }
}

/// The ends of the row, and any side that isn't there.
const NONE: usize = 0;

/// A line that lies across some of the sides.
struct Line<'a> {
    sides: &'a [Side],
    rule: Rule,
    /// All sides that it crosses are linked to a row, in places that they keep.
    /// The place before the first one and after the last is [`NONE`].
    row: Vec<Standing>,
    free: Vec<usize>,
    stops: BinaryHeap<Stop>,
    bands: Vec<Band>,
    /// Where a side began last. The next one often begins close by.
    last: usize,
    /// Places whose neighbor on the right has changed.
    moved: Vec<usize>,
    /// Places where the outline may run around another number of times than
    /// what is to their left says.
    uncounted: Vec<usize>,
    /// Places where it runs around another number of times now.
    counted: Vec<usize>,
    /// Edges that may have no band.
    loose: Vec<usize>,
}

/// A side that the line crosses.
#[derive(Clone, Copy)]
struct Standing {
    /// It is `None` in places that are free.
    side: Option<usize>,
    left: usize,
    right: usize,
    /// How often the outline runs around what is to its right.
    around: i32,
    edge: Edge,
    /// The side on the other edge of its band, and where the band began.
    band: Option<(usize, f64)>,
}

/// What a side is for the bands beside it.
#[derive(Clone, Copy, PartialEq)]
enum Edge {
    None,
    Left,
    Right,
}

/// A height at which something happens to a side.
struct Stop {
    y: f64,
    at: usize,
    side: usize,
    /// The side to its right that it changes places with. It ends otherwise.
    meets: Option<usize>,
}

impl<'a> Line<'a> {
    fn new(sides: &'a [Side], rule: Rule) -> Self {
        let end = Standing {
            side: None,
            left: NONE,
            right: NONE,
            around: 0,
            edge: Edge::None,
            band: None,
        };
        Self {
            sides,
            rule,
            row: vec![end],
            free: Vec::new(),
            stops: BinaryHeap::new(),
            bands: Vec::new(),
            last: NONE,
            moved: Vec::new(),
            uncounted: Vec::new(),
            counted: Vec::new(),
            loose: Vec::new(),
        }
    }

    /// The side that stands in a place.
    fn side(&self, at: usize) -> Option<&'a Side> {
        self.row[at].side.map(|side| &self.sides[side])
    }

    fn link(&mut self, left: usize, right: usize) {
        self.row[left].right = right;
        self.row[right].left = left;
    }

    fn stop(&mut self, stop: Stop) {
        let Stop { y, at, side, meets } = stop;
        let Standing { left, right, .. } = self.row[at];
        if self.row[at].side != Some(side) {
            return;
        }
        if meets.is_some() {
            if self.row[right].side == meets {
                self.swap(at, right, y);
            }
            return;
        }
        if let Some(below) = self.sides[side].below {
            // Only its slope changes.
            self.cut(at, y);
            self.stand(at, below);
            self.moved.extend([left, at]);
            return;
        }
        self.part(at, y);
        self.link(left, right);
        self.row[at].side = None;
        self.free.push(at);
        self.moved.push(left);
        self.uncounted.push(right);
    }

    /// Let a side stand in a place.
    fn stand(&mut self, at: usize, side: usize) {
        self.row[at].side = Some(side);
        self.stops.push(Stop {
            y: self.sides[side].bottom[1],
            at,
            side,
            meets: None,
        });
    }

    /// Let a side begin between the ones that it belongs between.
    fn begin(&mut self, side: usize, y: f64) {
        let new = &self.sides[side];
        let before = |at: usize| self.side(at).map(|side| side.before(new, y));
        let mut left = if self.side(self.last).is_some() {
            self.last
        } else {
            NONE
        };
        while before(self.row[left].right) == Some(true) {
            left = self.row[left].right;
        }
        while before(left) == Some(false) {
            left = self.row[left].left;
        }
        let right = self.row[left].right;
        let at = self.free.pop().unwrap_or(self.row.len());
        if at == self.row.len() {
            self.row.push(self.row[NONE]);
        }
        self.row[at].around = self.row[left].around + new.turn;
        self.row[at].edge = Edge::None;
        self.stand(at, side);
        self.link(left, at);
        self.link(at, right);
        self.last = at;
        self.moved.extend([left, at]);
        self.counted.push(at);
        self.uncounted.push(right);
    }

    /// Let two neighbors change places. Others can cross in the same point, so
    /// either may find another side across its band.
    fn swap(&mut self, left: usize, right: usize, y: f64) {
        self.part(left, y);
        self.part(right, y);
        let (before, after) = (self.row[left].left, self.row[right].right);
        self.link(before, right);
        self.link(right, left);
        self.link(left, after);
        let both = self.row[right].around;
        self.row[right].around = both - self.side(left).map_or(0, |side| side.turn);
        self.row[left].around = both;
        self.moved.extend([before, right, left]);
        self.counted.extend([right, left]);
        self.uncounted.push(right);
    }

    /// Let sides that cross here change places, and find out where the others
    /// do.
    fn settle(&mut self, y: f64) {
        while let Some(at) = self.moved.pop() {
            let right = self.row[at].right;
            let (Some(side), Some(beside)) = (self.side(at), self.side(right)) else {
                continue;
            };
            let crossing = side.crossing(beside, y);
            if crossing <= y {
                self.swap(at, right, y);
            } else if crossing.is_finite() {
                let side = self.row[at].side.expect("a side stands here");
                self.stops.push(Stop {
                    y: crossing,
                    at,
                    side,
                    meets: self.row[right].side,
                });
            }
        }
    }

    /// Count again where a side began or ended. That changes everything to its
    /// right, as far as another one that began or ended there.
    fn count(&mut self, y: f64) {
        let mut uncounted = std::mem::take(&mut self.uncounted);
        let place = |at: usize| self.side(at).map_or(0., |side| side.at(y));
        uncounted.sort_by(|&a, &b| place(a).total_cmp(&place(b)));
        for mut at in uncounted.drain(..) {
            while let Some(side) = self.side(at) {
                let around = self.row[self.row[at].left].around + side.turn;
                if self.row[at].around == around {
                    break;
                }
                self.row[at].around = around;
                self.counted.push(at);
                at = self.row[at].right;
            }
        }
        self.uncounted = uncounted;
    }

    /// Find out where bands begin and end now.
    fn find_edges(&mut self, y: f64) {
        let rule = self.rule;
        let is_inside = |around: i32| match rule {
            Rule::NonZero => around != 0,
            Rule::EvenOdd => around % 2 != 0,
        };
        while let Some(at) = self.counted.pop() {
            let it = &self.row[at];
            let beside = [self.row[it.left].around, it.around];
            let edge = match beside.map(is_inside) {
                [false, true] => Edge::Left,
                [true, false] => Edge::Right,
                _ => Edge::None,
            };
            if it.edge != edge {
                self.part(at, y);
                self.row[at].edge = edge;
            }
            if self.row[at].band.is_none() {
                self.loose.push(at);
            }
        }
    }

    /// Find the other edge for each band that has only one.
    fn pair(&mut self, y: f64) {
        while let Some(at) = self.loose.pop() {
            let it = &self.row[at];
            if it.side.is_none() || it.band.is_some() {
                continue;
            }
            let [left, right] = match it.edge {
                Edge::Left => [at, self.find(at, Edge::Right, |it| it.right)],
                Edge::Right => [self.find(at, Edge::Left, |it| it.left), at],
                Edge::None => continue,
            };
            self.part(left, y);
            self.part(right, y);
            self.row[left].band = Some((right, y));
            self.row[right].band = Some((left, y));
        }
    }

    /// The next edge of a kind. What a step leads to is beside a side.
    fn find(&self, mut at: usize, edge: Edge, step: fn(&Standing) -> usize) -> usize {
        while self.row[at].edge != edge {
            at = step(&self.row[at]);
            assert_ne!(at, NONE, "a band that begins has to end");
        }
        at
    }

    /// End the band beside a side, so that both its edges need another one.
    fn part(&mut self, at: usize, y: f64) {
        self.cut(at, y);
        if let Some((other, _)) = self.row[at].band.take() {
            self.row[other].band = None;
            self.loose.extend([at, other]);
        }
    }

    /// End the band beside a side, and begin the next one there.
    fn cut(&mut self, at: usize, y: f64) {
        let Some((other, from)) = self.row[at].band else {
            return;
        };
        let is_left = self.row[at].edge == Edge::Left;
        let edges = if is_left { [at, other] } else { [other, at] };
        if from < y {
            let ends = |y| edges.map(|at| self.side(at).map_or(0., |side| side.at(y)) as f32);
            let (top, bottom) = (ends(from), ends(y));
            self.bands.push(Band {
                from: from as f32,
                to: y as f32,
                top,
                bottom,
            });
        }
        self.row[at].band = Some((other, y));
        self.row[other].band = Some((at, y));
    }
}

/// The highest one is the greatest. Of those at one height, the ends come
/// first.
impl Ord for Stop {
    fn cmp(&self, other: &Self) -> Ordering {
        let kind = self.meets.is_some().cmp(&other.meets.is_some());
        self.y.total_cmp(&other.y).then(kind).reverse()
    }
}

impl PartialOrd for Stop {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Stop {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Stop {}
