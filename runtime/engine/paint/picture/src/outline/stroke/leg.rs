//! What runs beside a curve, always as far from it.
//!
//! That is no curve that a trace can draw, except beside a line and beside an
//! arc of a circle. So a curve is cut into legs, until what one cubic draws
//! beside each of them is as good.
use super::super::{Curve, Heading};
use crate::vector::{Point, away, cross, dot, length, minus, right, turn};

/// A part of a curve that is short or even enough.
#[derive(Clone, Copy, Debug)]
pub(super) struct Leg {
    from: End,
    middle: Heading,
    to: End,
    shape: Shape,
}

/// Where a leg starts or ends.
#[derive(Clone, Copy, Debug)]
struct End {
    heading: Heading,
    /// How fast it moves, in all of its length.
    speed: f64,
    /// How fast it turns, in radians, clockwise.
    turning: f64,
}

#[derive(Clone, Copy, Debug)]
enum Shape {
    Line,
    /// A conic with this weight.
    Round(f64),
    Curve,
}

/// A quarter of a circle can be one leg, and nothing that turns more.
const BEND: f64 = 1.6;

/// Whatever turns less than this goes straight on.
pub(super) const STRAIGHT: f64 = 1e-7;

/// What runs backward by less than this share of how fast the curve goes stands
/// still.
const STILL: f64 = 1e-6;

impl End {
    fn of(part: &Curve) -> Option<Self> {
        let way = part.way(0.)?;
        Some(Self {
            heading: Heading {
                at: part.start(),
                way,
            },
            speed: length(part.speed(0.)),
            turning: part.turning(),
        })
    }

    /// The same end of the leg that runs the other way.
    fn back(self) -> Self {
        Self {
            heading: self.heading.back(),
            turning: -self.turning,
            ..self
        }
    }

    /// How fast what is so far to its right moves. Less than zero is backward.
    fn beside(&self, far: f64) -> f64 {
        let speed = self.speed - far * self.turning;
        let is_still = speed.abs() <= STILL * self.speed.max((far * self.turning).abs());
        if is_still { 0. } else { speed }
    }

    /// The middle of the circle that it runs along for a moment. The stretches
    /// across it meet there.
    fn pivot(&self) -> Point {
        let Heading { at, way } = self.heading;
        away(at, right(way), self.speed / self.turning)
    }
}

/// The point so far to the right of where something goes.
pub(super) fn beside(Heading { at, way }: Heading, far: f64) -> Point {
    away(at, right(way), far)
}

impl Leg {
    fn new(part: &Curve, shape: Shape) -> Option<Self> {
        let middle = Heading {
            at: part.at(0.5),
            way: part.way(0.5)?,
        };
        Some(Self {
            from: End::of(part)?,
            middle,
            to: End::of(&part.back())?.back(),
            shape,
        })
    }

    /// One that stands still.
    fn still(heading: Heading) -> Self {
        let end = End {
            heading,
            speed: 0.,
            turning: 0.,
        };
        Self {
            from: end,
            middle: heading,
            to: end,
            shape: Shape::Line,
        }
    }

    pub(super) fn start(&self) -> Heading {
        self.from.heading
    }

    pub(super) fn end(&self) -> Heading {
        self.to.heading
    }

    /// Its length, if it is a line and so is what runs so far to its right.
    pub(super) fn line(&self, far: f64) -> Option<f64> {
        let is_line = matches!(self.shape, Shape::Line) && self.pivots(far).is_none();
        is_line.then(|| length(minus(self.to.heading.at, self.from.heading.at)))
    }

    /// What runs so far to its right.
    pub(super) fn beside(&self, far: f64) -> Curve {
        let [start, end] = [self.start(), self.end()];
        let [from, to] = [start, end].map(|end| beside(end, far));
        match self.shape {
            Shape::Line => Curve::line(from, to),
            Shape::Round(weight) => {
                // It bends where the ways at its ends meet.
                let ahead = cross(minus(to, from), end.way) / cross(start.way, end.way);
                Curve::conic(from, away(from, start.way, ahead), to, weight)
            }
            Shape::Curve => {
                // It is as fast at both ends as it would be, more or less, so
                // that it passes the middle at the right distance.
                let [leaves, arrives] = [self.from, self.to].map(|end| end.beside(far));
                let across = right(self.middle.way);
                let pulls = minus(
                    start.way.map(|way| way * leaves),
                    end.way.map(|way| way * arrives),
                );
                let middle = [0, 1].map(|axis| (from[axis] + to[axis]) / 2.);
                let off = minus(beside(self.middle, far), middle);
                let much = 8. * dot(off, across) / dot(pulls, across);
                if !(0.5..2.).contains(&much) {
                    return Curve::line(from, to);
                }
                let [leaves, arrives] = [leaves, arrives].map(|speed| speed * much / 3.);
                let bends = [away(from, start.way, leaves), away(to, end.way, -arrives)];
                Curve::cubic(from, bends[0], bends[1], to)
            }
        }
    }

    /// Along the points where the stretches across it meet, if they do before
    /// they are so far to its right. What runs there runs backward.
    pub(super) fn pivots(&self, far: f64) -> Option<Curve> {
        let speeds = [self.from, self.to].map(|end| end.beside(far));
        if speeds[0].max(speeds[1]) > 0. || speeds == [0.; 2] {
            return None;
        }
        let [start, end] = [self.from, self.to].map(|end| end.pivot());
        // It leaves both ends along the stretches there.
        let [leaves, arrives] = [self.from, self.to].map(|end| right(end.heading.way));
        let ahead = cross(minus(end, start), arrives) / cross(leaves, arrives);
        let bend = away(start, leaves, ahead);
        let is_bent = ahead.is_finite() && ahead != 0.;
        Some(if is_bent {
            Curve::quad(start, bend, end)
        } else {
            Curve::line(start, end)
        })
    }
}

/// Cut a curve into legs. What runs beside them on both sides, `half` away,
/// strays by less than `fine`.
pub(super) fn legs(curve: &Curve, half: f64, fine: f64) -> Vec<Leg> {
    let mut legs = Vec::new();
    if curve.is_line() {
        legs.extend(Leg::new(curve, Shape::Line));
        return legs;
    }
    let is_round = is_round(curve);
    let mut parts = curve.pieces();
    parts.reverse();
    while let Some([from, to]) = parts.pop() {
        let part = curve.part(from, to);
        let start = part.start();
        if (part.frame()).all(|at| length(minus(at, start)) <= fine / 2.) {
            // A line is as good, and all of its turn is in the corners beside
            // that. At an end of the curve there is none yet.
            let still = |share, is_end: bool| {
                let way = part.way(share).filter(|_| is_end)?;
                let at = part.at(share);
                Some(Leg::still(Heading { at, way }))
            };
            legs.extend(still(0., from == 0.));
            legs.extend(Leg::new(&Curve::line(start, part.end()), Shape::Line));
            legs.extend(still(1., to == 1.));
            continue;
        }
        let leg = if is_round {
            round(&part)
        } else {
            simple(&part, half, fine)
        };
        match leg {
            Ok(leg) => legs.push(leg),
            Err(share) => {
                let cut = from + (to - from) * share;
                // Otherwise its numbers have no more digits.
                if from < cut && cut < to {
                    parts.extend([[cut, to], [from, cut]]);
                }
            }
        }
    }
    legs
}

/// Whether a curve is an arc of a circle. What runs beside it then is one, too.
fn is_round(curve: &Curve) -> bool {
    const ROUNDED: f64 = 1e-5;
    let points: Vec<Point> = curve.frame().collect();
    let &[from, bend, to] = &points[..] else {
        return false;
    };
    let [before, after] = [minus(bend, from), minus(to, bend)];
    let long = [before, after].map(length);
    let half = turn(before, after) / 2.;
    (long[0] - long[1]).abs() <= ROUNDED * long[0].max(long[1])
        && (curve.pull() - half.cos()).abs() <= ROUNDED
        && half.abs() > STRAIGHT
}

fn round(part: &Curve) -> Result<Leg, f64> {
    let leg = Leg::new(part, Shape::Round(part.pull())).ok_or(0.5)?;
    let turn = turn(leg.start().way, leg.end().way);
    if turn.abs() <= BEND {
        Ok(leg)
    } else {
        Err(0.5)
    }
}

/// One leg for a part of a curve, or where to cut it.
fn simple(part: &Curve, half: f64, fine: f64) -> Result<Leg, f64> {
    if !is_even(part) {
        return Err(0.5);
    }
    let leg = Leg::new(part, Shape::Curve).ok_or(0.5)?;
    let sides = [half, -half];
    // What runs beside it can turn back only where it is cut.
    for far in sides {
        if let Some(share) = stands_still(part, &leg, far) {
            return Err(share);
        }
    }
    let Some(on_the_way) = on_the_way(part, &leg) else {
        return Err(0.5);
    };
    let fits = |leg: &Leg, fine: f64| {
        sides.iter().all(|&far| {
            let curve = leg.beside(far);
            let off = |heading: &Heading| gap(&curve, beside(*heading, far), heading.way);
            on_the_way.iter().all(|heading| off(heading) <= fine)
        })
    };
    let straight = Leg {
        shape: Shape::Line,
        ..leg
    };
    if fits(&straight, fine / 8.) {
        return Ok(straight);
    }
    let pivots_fit = sides.iter().all(|&far| {
        let middle = End::of(&part.part(0.5, 1.));
        (leg.pivots(far).zip(middle)).is_none_or(|(curve, middle)| {
            gap(&curve, middle.pivot(), right(middle.heading.way)) <= fine
        })
    });
    if fits(&leg, fine) && pivots_fit {
        Ok(leg)
    } else {
        Err(0.5)
    }
}

/// Where to look whether a leg fits its part: evenly along the part and evenly
/// along its turn. All of that can lie in one hair of it.
fn on_the_way(part: &Curve, leg: &Leg) -> Option<Vec<Heading>> {
    const EVENLY: [f64; 3] = [0.25, 0.5, 0.75];
    let along = EVENLY.iter().map(|&share| Some((share, part.way(share)?)));
    let mut headings = along.collect::<Option<Vec<_>>>()?;
    let start = leg.start().way;
    let turned = turn(start, leg.end().way);
    if turned.abs() > STRAIGHT {
        headings.extend(EVENLY.iter().filter_map(|share| {
            let (sine, cosine) = (turned * share).sin_cos();
            let way = away(start.map(|step| step * cosine), right(start), sine);
            Some((part.turns(right(way)).next()?, way))
        }));
    }
    let heading = |(share, way)| Heading {
        at: part.at(share),
        way,
    };
    Some(headings.into_iter().map(heading).collect())
}

/// Whether a part of a curve turns only one way, and not far.
fn is_even(part: &Curve) -> bool {
    let points: Vec<Point> = part.frame().collect();
    let steps: Vec<Point> = (points.windows(2).map(|pair| minus(pair[1], pair[0])))
        .filter(|&step| length(step) > 0.)
        .collect();
    let turns: Vec<f64> = (steps.windows(2).map(|pair| turn(pair[0], pair[1])))
        .filter(|turn| turn.abs() > STRAIGHT)
        .collect();
    let turned: f64 = turns.iter().sum();
    turned.abs() <= BEND && turns.iter().all(|turn| turn * turned > 0.)
}

/// The share of a part at which what runs so far to its right turns back,
/// between its ends.
fn stands_still(part: &Curve, leg: &Leg, far: f64) -> Option<f64> {
    let speed = |share: f64| End::of(&part.part(share, 1.)).map_or(0., |end| end.beside(far));
    let [first, middle, last] = [leg.from.beside(far), speed(0.5), leg.to.beside(far)];
    let [mut from, mut to] = if first * middle < 0. {
        [0., 0.5]
    } else if middle * last < 0. {
        [0.5, 1.]
    } else if first * last < 0. {
        // It stands still in the middle.
        return Some(0.5);
    } else {
        return None;
    };
    let is_back = speed(from) < 0. || (from == 0. && first < 0.);
    for _ in 0..40 {
        let middle = (from + to) / 2.;
        let speed = speed(middle);
        if speed == 0. {
            return Some(middle);
        }
        if (speed < 0.) == is_back {
            from = middle;
        } else {
            to = middle;
        }
    }
    Some((from + to) / 2.)
}

/// How far a point is from the one of a curve that goes this way, across it.
fn gap(curve: &Curve, point: Point, way: Point) -> f64 {
    let across = right(way);
    let off = |at: Point| dot(minus(point, at), across).abs();
    if curve.is_line() {
        // Beyond its ends it is as far as the nearer one.
        let [from, to] = [curve.start(), curve.end()];
        let step = minus(to, from);
        let share = dot(minus(point, from), step) / dot(step, step).max(f64::MIN_POSITIVE);
        return length(minus(point, away(from, step, share.clamp(0., 1.))));
    }
    let ends = [curve.start(), curve.end()].map(|end| length(minus(point, end)));
    let turns = curve.turns(across).map(|share| off(curve.at(share)));
    turns.fold(ends[0].min(ends[1]), f64::min)
}
