//! What runs beside a whole contour, on one side of it.
//!
//! Where the contour bends tighter than half the width, the inner end of the
//! stretch across it moves backward, and what it passes there it passes the
//! other way around. Counted that way it would take away from the rest and
//! leave holes. So that part gets a ring of its own, which counts like the rest.
use super::{
    super::{Curve, curve::arc},
    Join,
    leg::{Leg, STRAIGHT, beside},
};
use crate::vector::{Point, away, minus, turn};

pub(super) struct Side {
    /// How far to the right of the contour. Less than zero is on the left.
    far: f64,
    fine: f64,
    limit: f64,
    pub(super) edge: Vec<Curve>,
    /// Around what the stretch passes backward.
    pub(super) rings: Vec<Vec<Curve>>,
    /// What went backward last: where the stretches meet, and what runs beside.
    turned: Vec<[Curve; 2]>,
}

impl Side {
    pub(super) fn new(far: f64, fine: f64, limit: f64) -> Self {
        Self {
            far,
            fine,
            limit,
            edge: Vec::new(),
            rings: Vec::new(),
            turned: Vec::new(),
        }
    }

    /// Draw a line if the pen isn't there already.
    fn go_on(&mut self, to: Point) {
        if let Some(from) = self.edge.last().map(Curve::end)
            && from != to
        {
            self.edge.push(Curve::line(from, to));
        }
    }

    /// Let the last line end somewhere else on its way.
    fn end_line(&mut self, at: Point) {
        if let Some(last) = self.edge.last_mut() {
            *last = last.between(last.start(), at);
        }
    }

    pub(super) fn add(&mut self, leg: &Leg) {
        let curve = leg.beside(self.far);
        if let Some(pivots) = leg.pivots(self.far) {
            if self.turned.is_empty() {
                self.go_on(curve.start());
                self.edge.push(Curve::line(curve.start(), pivots.start()));
            }
            self.edge.push(pivots);
            self.turned.push([pivots, curve]);
            return;
        }
        self.turn_back();
        // A line begins where the corner before it has left the pen.
        let last = self.edge.last().filter(|_| leg.line(self.far).is_some());
        let start = last.map_or(curve.start(), Curve::end);
        self.go_on(start);
        self.edge.push(curve.between(start, curve.end()));
    }

    /// The stretch no longer moves backward.
    fn turn_back(&mut self) {
        let turned = std::mem::take(&mut self.turned);
        let Some(([first, start], [last, end])) = turned.first().zip(turned.last()) else {
            return;
        };
        let end = end.end();
        self.go_on(end);
        let mut ring: Vec<Curve> = turned.iter().map(|[pivots, _]| *pivots).collect();
        ring.push(Curve::line(last.end(), end));
        ring.extend(turned.iter().rev().map(|[_, curve]| curve.back()));
        ring.push(Curve::line(start.start(), first.start()));
        self.rings.push(ring);
    }

    /// The corner between two legs, but not the way on from it.
    pub(super) fn join(&mut self, before: &Leg, after: &Leg, join: Join) {
        let half = self.far.abs();
        let [end, start] = [before.end(), after.start()];
        let turn = turn(end.way, start.way);
        if turn.abs() <= STRAIGHT && end.at == start.at {
            return;
        }
        self.turn_back();
        let [from, to] = [end, start].map(|end| beside(end, self.far));
        let ahead = half * (turn.abs() / 2.).tan();
        let lines = [before, after].map(|leg| leg.line(self.far));
        if turn * self.far > 0. {
            // On the inside the two cross each other. Where both are long
            // enough that is all.
            let is_long = |line: Option<f64>| line.is_some_and(|line| ahead <= line / 2.);
            if lines.into_iter().all(is_long) {
                return self.end_line(away(from, end.way, -ahead));
            }
            self.go_on(end.at);
            self.go_on(start.at);
            return self.go_on(to);
        }
        let cosine = (turn / 2.).cos();
        if half * (1. - cosine) > self.fine / 4. {
            match join {
                Join::Round => self.edge.extend(arc(end.at, minus(from, end.at), turn)),
                Join::Miter | Join::MiterClip if cosine * self.limit >= 1. => {
                    let tip = away(from, end.way, ahead);
                    if lines[0].is_some() {
                        self.end_line(tip);
                    } else {
                        self.go_on(tip);
                    }
                    if lines[1].is_some() {
                        return;
                    }
                }
                Join::MiterClip => {
                    // Project each edge onto the angle bisector. The offset
                    // starts at half * cosine and each unit adds sine.
                    let sine = (turn.abs() / 2.).sin();
                    let distance = (self.limit - cosine).max(0.) * half / sine;
                    self.go_on(away(from, end.way, distance));
                    self.go_on(away(to, start.way, -distance));
                }
                Join::Miter | Join::Bevel => {}
            }
        }
        self.go_on(to);
    }

    /// Close it with the last leg, the first one and the corner between them, or
    /// leave it open.
    pub(super) fn end(&mut self, corner: Option<(&Leg, &Leg, Join)>) {
        self.turn_back();
        if let Some((last, first, join)) = corner {
            self.join(last, first, join);
            // So does the first one.
            if first.line(self.far).is_some()
                && let [start, .., end] = &mut self.edge[..]
            {
                *start = start.between(end.end(), start.end());
            }
        }
    }
}
