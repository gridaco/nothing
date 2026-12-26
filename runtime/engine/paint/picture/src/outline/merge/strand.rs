//! Parts of curves that run from left to right all the way, and where they
//! cross.
use super::super::{
    Curve,
    point::{Point, length, minus},
};

/// A part of a curve that has one point at each x between its ends.
#[derive(Clone, Copy, Debug)]
pub(super) struct Strand {
    /// From left to right.
    pub(super) curve: Curve,
    /// Between which heights it stays.
    heights: [f64; 2],
    /// The number of the curve that it is a part of.
    pub(super) of: usize,
    /// The shares of that curve at its left end and at its right end.
    pub(super) shares: [f64; 2],
}

/// Where a strand is at one x.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Level {
    pub(super) height: f64,
    /// How much of a height counts across the strand there. Beside something
    /// steep most of it runs along.
    flat: f64,
}

impl Level {
    /// How far two strands are from each other.
    pub(super) fn gap(&self, other: &Self) -> f64 {
        (self.height - other.height).abs() * self.flat.max(other.flat)
    }
}

impl Strand {
    /// All strands of a curve. A part of it that runs up or down has none.
    pub(super) fn of(curve: &Curve, number: usize) -> impl Iterator<Item = Self> + use<> {
        let curve = *curve;
        let mut cuts = vec![0., 1.];
        cuts.extend(curve.turns([1., 0.]));
        cuts.sort_by(f64::total_cmp);
        let parts: Vec<[f64; 2]> = cuts.windows(2).map(|ends| [ends[0], ends[1]]).collect();
        parts.into_iter().filter_map(move |[from, to]| {
            let part = curve.part(from, to);
            let [left, right] = [part.start()[0], part.end()[0]];
            let (curve, shares) = if left < right {
                (part, [from, to])
            } else if right < left {
                (part.back(), [to, from])
            } else {
                return None;
            };
            let heights = part.frame().map(|at| at[1]);
            Some(Self {
                curve,
                heights: heights.fold([f64::INFINITY, f64::NEG_INFINITY], |[least, most], at| {
                    [least.min(at), most.max(at)]
                }),
                of: number,
                shares,
            })
        })
    }

    /// The xs of its ends.
    pub(super) fn ends(&self) -> [f64; 2] {
        [self.curve.start()[0], self.curve.end()[0]]
    }

    /// Whether the curve that it is a part of runs to the right on it.
    pub(super) fn runs_right(&self) -> bool {
        self.shares[0] < self.shares[1]
    }

    /// Where it is at an x, or at the nearer end beyond it.
    pub(super) fn level(&self, x: f64) -> Level {
        let share = share(&self.curve, x);
        let [across, down] = self.curve.speed(share);
        let flat = across.abs() / length([across, down]);
        Level {
            height: self.curve.at(share)[1],
            flat: if flat.is_nan() { 1. } else { flat },
        }
    }

    /// The xs at which it crosses another one. Between two of them the same one of
    /// the two is above all the time, but they can touch.
    pub(super) fn crossings(&self, other: &Self, tiny: f64, found: &mut Vec<f64>) {
        let [mine, others] = [self.ends(), other.ends()];
        let [from, to] = [mine[0].max(others[0]), mine[1].min(others[1])];
        if to - from <= tiny
            || self.heights[0] > other.heights[1]
            || other.heights[0] > self.heights[1]
            || self.curve == other.curve
        {
            return;
        }
        let mut parts = vec![[self, other].map(|strand| {
            let shares = [from, to].map(|x| share(&strand.curve, x));
            strand.curve.part(shares[0], shares[1])
        })];
        while let Some([a, b]) = parts.pop() {
            let [from, to] = [a.start(), a.end()];
            let off = [from[1] - b.start()[1], to[1] - b.end()[1]];
            let changes_places = off[0] * off[1] < 0.;
            if is_same(&a, &b, tiny) {
                // Nobody can tell where in there they do.
                found.extend(changes_places.then_some((from[0] + to[0]) / 2.));
                continue;
            }
            let bows = [bow(&a), bow(&b)];
            if off[0].min(off[1]) + bows[0][0] - bows[1][1] > 0.
                || off[0].max(off[1]) + bows[0][1] - bows[1][0] < 0.
            {
                continue;
            }
            let slopes = [slopes(&a), slopes(&b)];
            // One of them is steeper all the way, so they meet once at most.
            let is_steady = slopes[0][1] <= slopes[1][0] || slopes[1][1] <= slopes[0][0];
            let wide = to[0] - from[0];
            let flat = wide / length([wide, to[1] - from[1]]);
            let is_small = |bow: [f64; 2]| (bow[1] - bow[0]) * flat <= tiny / 8.;
            if is_steady || wide <= tiny || bows.into_iter().all(is_small) {
                found.extend(changes_places.then(|| meet(&a, &b, off)));
                continue;
            }
            let middle = from[0] + wide / 2.;
            let [a, b] = [a, b].map(|part| {
                let share = share(&part, middle);
                [part.part(0., share), part.part(share, 1.)]
            });
            if a[0].end()[1] == b[0].end()[1] {
                // Neither half can tell that they change places there.
                found.push(middle);
            }
            parts.extend([[a[0], b[0]], [a[1], b[1]]]);
        }
    }
}

/// The share of a curve that runs from left to right at an x.
pub(super) fn share(curve: &Curve, x: f64) -> f64 {
    let [left, right] = [curve.start()[0], curve.end()[0]];
    if x <= left {
        return 0.;
    }
    if x >= right {
        return 1.;
    }
    let mut share = (x - left) / (right - left);
    if curve.is_line() {
        return share;
    }
    if let &[a, b, c] = curve.points() {
        // How far each point is to the right counts as often as the point does.
        let [a, b, c] = [a, b, c].map(|[across, _, weight]| across - x * weight);
        // Right beside an end, rounding can put that on the x.
        if a >= 0. {
            return 0.;
        }
        if c <= 0. {
            return 1.;
        }
        let root = (b * b - a * c).sqrt();
        let [done, left] = if b > 0. {
            [-a, b + root]
        } else {
            [root - b, c]
        };
        return done / (done + left);
    }
    let &[a, b, c, d] = curve.points() else {
        return share;
    };
    // How far it is to the right of the x, as a sum of powers of the share.
    let [a, b, c, d] = [a, b, c, d].map(|point| point[0]);
    let powers = [
        a - x,
        3. * (b - a),
        3. * (c - 2. * b + a),
        d - a - 3. * (c - b),
    ];
    // Newton's method, between two shares that the right one lies between.
    let [mut least, mut most] = [0., 1.];
    for _ in 0..60 {
        let off = ((powers[3] * share + powers[2]) * share + powers[1]) * share + powers[0];
        if off == 0. {
            break;
        }
        if off > 0. {
            most = share;
        } else {
            least = share;
        }
        let speed = (3. * powers[3] * share + 2. * powers[2]) * share + powers[1];
        let next = share - off / speed;
        let next = if least < next && next < most {
            next
        } else {
            (least + most) / 2.
        };
        if (next - share).abs() <= f64::EPSILON {
            return next;
        }
        share = next;
    }
    share
}

/// Whether two curves can't be told apart. Between the same ends a curve of one
/// kind is only drawn one way, so its points say it.
fn is_same(a: &Curve, b: &Curve, tiny: f64) -> bool {
    let is_near = |(a, b): (Point, Point)| length(minus(a, b)) <= tiny / 2.;
    let reach = length(minus(a.end(), a.start()));
    a.frame().count() == b.frame().count()
        && a.frame().zip(b.frame()).all(is_near)
        && (a.frame().count() != 3 || (a.pull() - b.pull()).abs() * reach <= tiny / 2.)
}

/// How far a curve can be above and below the line between its ends. It stays
/// between its points.
fn bow(curve: &Curve) -> [f64; 2] {
    let [from, to] = [curve.start(), curve.end()];
    let slope = (to[1] - from[1]) / (to[0] - from[0]);
    let off = |at: Point| at[1] - from[1] - slope * (at[0] - from[0]);
    let count = curve.frame().count();
    let bends = curve.frame().take(count - 1).skip(1).map(off);
    bends.fold([0., 0.], |[least, most], off| {
        [least.min(off), most.max(off)]
    })
}

/// The least and the greatest slope of a curve that runs from left to right.
fn slopes(curve: &Curve) -> [f64; 2] {
    // What goes back by less than this share of how wide it is was rounded.
    const ROUNDED: f64 = 1e-9;
    let back = -ROUNDED * (curve.end()[0] - curve.start()[0]);
    let mut slopes = [f64::INFINITY, f64::NEG_INFINITY];
    for (from, to) in curve.frame().zip(curve.frame().skip(1)) {
        let [across, down] = minus(to, from);
        if across < back {
            // Its points go back where it doesn't, so it can be steeper there
            // than any step between them.
            return [f64::NEG_INFINITY, f64::INFINITY];
        }
        if across > 0. || down != 0. {
            let slope = down / across.max(0.);
            slopes = [slopes[0].min(slope), slopes[1].max(slope)];
        }
    }
    slopes
}

/// The x where two curves cross, if `off` is how far the first one is below the
/// second one at their ends.
fn meet(a: &Curve, b: &Curve, off: [f64; 2]) -> f64 {
    let [mut from, mut to] = [a.start()[0], a.end()[0]];
    let mut x = from + (to - from) * off[0] / (off[0] - off[1]);
    for _ in 0..60 {
        let [here, there] = [a, b].map(|curve| {
            let share = share(curve, x);
            let [across, down] = curve.speed(share);
            (curve.at(share)[1], down / across)
        });
        let below = here.0 - there.0;
        if below == 0. {
            break;
        }
        if (below > 0.) == (off[0] > 0.) {
            from = x;
        } else {
            to = x;
        }
        let next = x - below / (here.1 - there.1);
        let next = if from < next && next < to {
            next
        } else {
            (from + to) / 2.
        };
        if (next - x).abs() <= f64::EPSILON * x.abs() {
            return next;
        }
        x = next;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_share_beside_an_end_is_a_number() {
        for size in 1..400 {
            let size = f64::from(size) / 7.;
            // It turns back halfway, and each half ends there.
            let bow = Curve::conic([size, 0.], [size * 3., size], [size, size * 2.], 0.7);
            let [first, second] = bow.halves();
            for half in [first, second.back()] {
                let [mut left, mut right] = [half.start()[0], half.end()[0]];
                for _ in 0..4 {
                    (left, right) = (left.next_up(), right.next_down());
                    let shares = [left, right].map(|x| share(&half, x));
                    assert!(shares[0] < 1e-6 && shares[1] > 0.999, "{shares:?}");
                }
            }
        }
    }
}
