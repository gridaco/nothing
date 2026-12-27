//! What a contour does along its way: where it turns a corner, and where it
//! bends so tightly that artwork on it folds over.
use super::{
    fit::{CHORD, Fit, STEP},
    progressive,
};
use nothing_picture::{
    Heading, Point, Route,
    vector::{self, away, cross, dot, minus, right},
};
use std::f64::consts::PI;

/// Smallest turn, in radians, that counts as a corner of the contour.
const CORNER: f64 = 0.01;
/// Share of the half width a bend's radius may fall to before the fit
/// checks for folded artwork.
const TIGHT: f64 = 0.9;

/// A place where the contour's direction jumps.
pub(super) struct Corner {
    pub(super) at: f64,
    pub(super) vertex: Point,
    pub(super) before: Point,
    pub(super) after: Point,
    pub(super) turn: f64,
    /// Whether the mark shows before it, and after it.
    pub(super) shown: [bool; 2],
}

impl Corner {
    /// Whether the column of the artwork that lands on it turns about it.
    pub(super) fn sweeps(&self) -> bool {
        self.shown == [true; 2]
    }

    /// In how many steps a point of that column turns that lies so far aside.
    pub(super) fn steps(&self, offset: f64) -> usize {
        ((self.turn.abs() / (8. * CHORD / offset.abs()).sqrt()).ceil() as usize).max(1)
    }

    /// The path of such a point, from one share of the turn to another.
    pub(super) fn sweep(&self, offset: f64, from: f64, to: f64) -> Vec<Point> {
        if offset == 0. {
            return vec![self.vertex];
        }
        let steps = self.steps(offset);
        let [x, y] = right(self.before);
        (0..=steps)
            .map(|step| {
                let share = from + (to - from) * step as f64 / steps as f64;
                let (sin, cos) = (self.turn * share).sin_cos();
                away(self.vertex, [x * cos - y * sin, x * sin + y * cos], offset)
            })
            .collect()
    }
}

/// The corners between the ends of a contour. Where a closed one begins, the
/// artwork has its own two ends.
pub(super) fn corners(route: &Route, fit: &Fit<'_>) -> Vec<Corner> {
    let inside = route.joints().filter(|joint| joint.distance < fit.length);
    let corners = inside.map(|joint| {
        let (before, after) = (joint.before, joint.after);
        // A contour that doubles back has no side to turn toward. Read it
        // as a clockwise half turn.
        let turn = if dot(before, after) < 0. && cross(before, after).abs() <= 1e-6 {
            PI
        } else {
            vector::turn(before, after)
        };
        let shows = |window: progressive::Window| {
            // The numbers of a file have about seven digits.
            window.shows(joint.distance, joint.at, f64::from(f32::EPSILON))
        };
        Corner {
            at: joint.distance,
            vertex: joint.at,
            before,
            after,
            turn,
            shown: fit.reveal.map_or([true; 2], shows),
        }
    });
    corners
        .filter(|corner| corner.turn.abs() > CORNER)
        .collect()
}

/// Part of a smooth run of the contour, in distance from the piece's start.
pub(super) struct Section {
    pub(super) from: f64,
    pub(super) to: f64,
    /// A bend tight enough to need short slabs.
    tight: bool,
    /// How far the run turns along the section, either way, in radians.
    bend: f64,
    /// Signed offsets, at `from` and at `to`, where the normals at the two
    /// ends meet. Past that point the fit turns the artwork over.
    pub(super) fold: Option<[f64; 2]>,
}

/// Where a run between two corners is so far along the contour. On a corner it
/// faces the way that the run itself has there.
pub(super) fn frame(route: &Route, [from, to]: [f64; 2], at: f64) -> Heading {
    if at - from < to - at {
        route.at(at)
    } else {
        route.arriving(at)
    }
}

/// Where the normals of two nearby frames meet, as a signed offset along
/// each. Normals of a circular arc meet at its center whatever the distance
/// between them, so the split does not lean on an estimate of curvature.
fn meeting(from: Heading, to: Heading) -> Option<[f64; 2]> {
    let (n0, n1) = (right(from.way), right(to.way));
    let (sine, between) = (cross(n0, n1), minus(to.at, from.at));
    let offsets = [cross(between, n1) / sine, cross(between, n0) / sine];
    // A short slab of a tight bend turns one way from end to end.
    (offsets[0].is_finite() && offsets[1].is_finite() && offsets[0] * offsets[1] > 0.)
        .then_some(offsets)
}

/// Divide a smooth run into sections whose chords stay within `CHORD` of
/// the true image out to the edge of the mark, so that a mesh with a column
/// at every section end follows the run, and so that folded artwork can be
/// told from the rest.
pub(super) fn sections(route: &Route, run: [f64; 2], width: f64) -> Vec<Section> {
    sample_sections(run, width, |at| frame(route, run, at))
}

fn sample_sections(
    [from, to]: [f64; 2],
    width: f64,
    mut frame: impl FnMut(f64) -> Heading,
) -> Vec<Section> {
    let span = to - from;
    let count = (span / STEP).ceil().max(1.) as usize;
    let mut out: Vec<Section> = Vec::new();
    // Adjacent steps share a boundary. Compute each distance from the run
    // origin to avoid cumulative drift.
    let mut previous = (from, frame(from));
    for index in 1..=count {
        let (a, left) = previous;
        let b = if index == count {
            to
        } else {
            from + span * index as f64 / count as f64
        };
        let right = frame(b);
        previous = (b, right);
        let turn = vector::turn(left.way, right.way);
        let curvature = turn / (b - a);
        let outer = 1. / curvature.abs().max(f64::MIN_POSITIVE) + width / 2.;
        let folds = curvature.abs() * width / 2. >= TIGHT;
        if !folds && turn * turn * outer / 8. <= CHORD {
            // Gentle steps join one section until the chord across it, at
            // the outer edge of the mark, would stray more than CHORD from
            // the arc. An arc of length l that turns by t strays l t / 8.
            let joins = |last: &Section| {
                let bend = last.bend + turn.abs();
                (b - last.from + width / 2. * bend) * bend / 8. <= CHORD
            };
            match out.last_mut() {
                Some(last) if !last.tight && joins(last) => {
                    last.to = b;
                    last.bend += turn.abs();
                }
                _ => out.push(Section {
                    from: a,
                    to: b,
                    tight: false,
                    bend: turn.abs(),
                    fold: None,
                }),
            }
            continue;
        }
        let parts = (turn.abs() / (8. * CHORD / outer).sqrt()).ceil().max(1.) as usize;
        let (mut start, mut first) = (a, left);
        for part in 1..=parts {
            let (end, last) = if part == parts {
                (b, right)
            } else {
                let end = a + (b - a) * part as f64 / parts as f64;
                (end, frame(end))
            };
            out.push(Section {
                from: start,
                to: end,
                tight: true,
                bend: turn.abs() / parts as f64,
                fold: meeting(first, last),
            });
            (start, first) = (end, last);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn section_boundaries_are_sampled_once() {
        let mut visits = Vec::new();
        let straight = sample_sections([3., 5.], 8., |s| {
            visits.push(s);
            Heading {
                at: [s, 0.],
                way: [1., 0.],
            }
        });
        assert_eq!(visits, [3., 3.5, 4., 4.5, 5.]);
        assert_eq!(straight.len(), 1);
        assert_eq!([straight[0].from, straight[0].to], [3., 5.]);

        visits.clear();
        let turn = sample_sections([0., STEP], 8., |s| {
            visits.push(s);
            let (sin, cos) = s.sin_cos();
            Heading {
                at: [cos, sin],
                way: [-sin, cos],
            }
        });
        assert!(turn.len() > 1);
        assert_eq!(visits.len(), turn.len() + 1);
        for part in turn {
            let offsets = part.fold.expect("normals meet at the center");
            assert!(offsets.iter().all(|d| (*d - 1.).abs() < 1e-9));
        }
    }
}
