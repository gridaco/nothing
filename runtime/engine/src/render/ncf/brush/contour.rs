//! What a contour does along its way: where it turns a corner, and where it
//! bends so tightly that artwork on it folds over.
use super::fit::{CHORD, Fit, STEP};
use skia_safe::{ContourMeasure, Point};
use std::f32::consts::PI;

/// Smallest turn, in radians, that counts as a corner of the contour.
const CORNER: f32 = 0.01;
/// Share of the half width a bend's radius may fall to before the fit
/// checks for folded artwork.
const TIGHT: f32 = 0.9;

/// A place where the contour's direction jumps.
pub(super) struct Corner {
    pub(super) at: f32,
    pub(super) vertex: Point,
    pub(super) before: Point,
    pub(super) after: Point,
    pub(super) turn: f32,
    pub(super) sweep: bool,
}

pub(super) fn corners(contour: &ContourMeasure, fit: &Fit<'_>) -> Vec<Corner> {
    let length = contour.length();
    let reach = (length * 1e-4).clamp(1e-4, 1e-2);
    let mut corners = Vec::new();
    for verb in contour.verbs() {
        let at = verb.distance();
        if at <= reach || at >= length - reach {
            continue;
        }
        let (Some((vertex, _)), Some((_, before)), Some((_, after))) = (
            contour.pos_tan(at),
            contour.pos_tan(at - reach),
            contour.pos_tan(at + reach),
        ) else {
            continue;
        };
        let cross = before.cross(after);
        let dot = before.dot(after);
        // A contour that doubles back has no side to turn toward. Read it
        // as a clockwise half turn.
        let turn = if dot < 0. && cross.abs() <= 1e-6 {
            PI
        } else {
            cross.atan2(dot)
        };
        if turn.abs() > CORNER {
            corners.push(Corner {
                at,
                vertex,
                before,
                after,
                turn,
                sweep: fit.reveal.is_none_or(|window| {
                    window.sweeps(
                        f64::from(at),
                        [f64::from(vertex.x), f64::from(vertex.y)],
                        f64::from(f32::EPSILON),
                    )
                }),
            });
        }
    }
    corners
}

/// Part of a smooth run of the contour, in distance from the piece's start.
pub(super) struct Section {
    pub(super) from: f32,
    pub(super) to: f32,
    /// A bend tight enough to need short slabs.
    tight: bool,
    /// How far the run turns along the section, either way, in radians.
    bend: f32,
    /// Signed offsets, at `from` and at `to`, where the normals at the two
    /// ends meet. Past that point the fit turns the artwork over.
    pub(super) fold: Option<[f32; 2]>,
}

/// Where the normals of two nearby frames meet, as a signed offset along
/// each. Normals of a circular arc meet at its center whatever the distance
/// between them, so the split does not lean on an estimate of curvature.
fn meeting((p0, t0): (Point, Point), (p1, t1): (Point, Point)) -> Option<[f32; 2]> {
    let (n0, n1) = (Point::new(-t0.y, t0.x), Point::new(-t1.y, t1.x));
    let (sine, between) = (n0.cross(n1), p1 - p0);
    let offsets = [between.cross(n1) / sine, between.cross(n0) / sine];
    // A short slab of a tight bend turns one way from end to end.
    (offsets[0].is_finite() && offsets[1].is_finite() && offsets[0] * offsets[1] > 0.)
        .then_some(offsets)
}

/// Divide a smooth run into sections whose chords stay within `CHORD` of
/// the true image out to the edge of the mark, so that a mesh with a column
/// at every section end follows the run, and so that folded artwork can be
/// told from the rest.
pub(super) fn sections(contour: &ContourMeasure, from: f32, to: f32, width: f32) -> Vec<Section> {
    sample_sections(from, to, width, |at| contour.pos_tan(at))
}

fn sample_sections(
    from: f32,
    to: f32,
    width: f32,
    mut sample: impl FnMut(f32) -> Option<(Point, Point)>,
) -> Vec<Section> {
    let span = to - from;
    let count = (span / STEP).ceil().max(1.) as usize;
    let inset = span * 1e-3 / count as f32;
    let mut frame = |at: f32| sample(at.clamp(from + inset, to - inset));
    let mut out: Vec<Section> = Vec::new();
    // Adjacent steps share a boundary, including its inset at a corner.
    // Compute each distance from the run origin to avoid cumulative drift.
    let mut previous = (from, frame(from));
    for index in 1..=count {
        let (a, left) = previous;
        let b = if index == count {
            to
        } else {
            from + span * index as f32 / count as f32
        };
        let right = frame(b);
        previous = (b, right);
        let turn = match (left, right) {
            (Some((_, p)), Some((_, q))) => p.cross(q).atan2(p.dot(q)),
            _ => 0.,
        };
        let curvature = turn / (b - a);
        let outer = 1. / curvature.abs().max(f32::MIN_POSITIVE) + width / 2.;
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
                let end = a + (b - a) * part as f32 / parts as f32;
                (end, frame(end))
            };
            out.push(Section {
                from: start,
                to: end,
                tight: true,
                bend: turn.abs() / parts as f32,
                fold: first.zip(last).and_then(|(a, b)| meeting(a, b)),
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
        let straight = sample_sections(3., 5., 8., |s| {
            visits.push(s);
            Some((Point::new(s, 0.), Point::new(1., 0.)))
        });
        assert_eq!(visits, [3.0005, 3.5, 4., 4.5, 4.9995]);
        assert_eq!(straight.len(), 1);
        assert_eq!([straight[0].from, straight[0].to], [3., 5.]);

        visits.clear();
        let turn = sample_sections(0., STEP, 8., |s| {
            visits.push(s);
            let (sin, cos) = s.sin_cos();
            Some((Point::new(cos, sin), Point::new(-sin, cos)))
        });
        assert!(turn.len() > 1);
        assert_eq!(visits.len(), turn.len() + 1);
        for part in turn {
            let offsets = part.fold.expect("normals meet at the center");
            assert!(offsets.iter().all(|d| (*d - 1.).abs() < 1e-5));
        }
    }
}
