//! Where the columns of tonal artwork land along a stroke, and how much work
//! that gives whoever lays them.
use super::{
    artwork::Tone,
    contour::{Corner, Section},
    fit::{Fit, ToneSample},
    polygons::Budget,
    progressive::Window,
};
use anyhow::{Result, ensure};
use nothing_picture::{Column, Piece, Ribbon, Run, Shared, Strips, Turn};
use skia_safe::ContourMeasure;
use std::mem::take;

/// Fewest and most rows across a piece.
const ROWS: [usize; 2] = [2, 48];
/// Fit units of stroke width per row, before the limits.
const ROW_SPAN: f32 = 6.;
/// Pixels a painter lays the artwork past its own edge, so that the hard edge
/// of its triangles never shows.
const MARGIN: f32 = 1.5;

/// The distances along one smooth run where a column stands: its ends, every
/// change of its bend and every knot of the width. None if a reveal hides it.
pub(super) fn stations(
    fit: &Fit<'_>,
    ends: [f32; 2],
    sections: &[Section],
    knots: &[f32],
) -> Vec<f32> {
    // Keep distances before mapping to artwork x. A collapsed slice
    // cannot be inverted. Never lay artwork on a hidden interval.
    let lo = ends[0].max(fit.visible[0]);
    let hi = ends[1].min(fit.visible[1]);
    let mut run = Vec::new();
    if hi > lo {
        run.reserve(sections.len() + 1);
        run.extend([lo, hi]);
        run.extend(
            sections
                .iter()
                .map(|s| s.to)
                .filter(|&at| at > lo && at < hi),
        );
        run.extend(knots.iter().copied().filter(|&at| at > lo && at < hi));
        run.sort_by(f32::total_cmp);
        run.dedup();
    }
    run
}

/// The columns along one contour. `stations` lists the distances along each
/// smooth run where one stands, and none for a hidden run.
pub(super) fn piece(
    contour: &ContourMeasure,
    fit: &Fit<'_>,
    corners: &[Corner],
    stations: &[Vec<f32>],
) -> Piece {
    let open = !contour.is_closed();
    let [start, end] = fit.visible;
    let mut runs = Vec::with_capacity(stations.len());
    for (index, stations) in stations.iter().enumerate() {
        let (Some(&lo), Some(&hi)) = (stations.first(), stations.last()) else {
            continue;
        };
        let ends = [
            lo == start && (open || start > 0.),
            hi == end && (open || end < fit.length),
        ];
        let entering = index
            .checked_sub(1)
            .map(|index| &corners[index])
            .filter(|corner| corner.at == lo);
        let leaving = corners.get(index).filter(|corner| corner.at == hi);
        let last = stations.len() - 1;
        let mut columns = Vec::with_capacity(stations.len());
        let mut run_ends = [false; 2];
        for (index, &distance) in stations.iter().enumerate() {
            let frame = match (entering, leaving) {
                (Some(corner), _) if index == 0 => Some((corner.vertex, corner.after)),
                (_, Some(corner)) if index == last => Some((corner.vertex, corner.before)),
                _ => contour.pos_tan(distance),
            };
            let Some((at, along)) = frame else { continue };
            let column = |ToneSample { x, width }| Column {
                at: [at.x, at.y],
                along: [along.x, along.y],
                x,
                width,
            };
            let [incoming, outgoing] = fit.tone_samples(distance);
            run_ends[1] = index == last && ends[1];
            if incoming != outgoing {
                // Artwork must not stretch across a jump. The next run starts
                // on the far side of it.
                columns.push(column(incoming));
                keep(&mut runs, take(&mut columns), take(&mut run_ends));
            }
            run_ends[0] |= index == 0 && ends[0];
            columns.push(column(outgoing));
        }
        keep(&mut runs, columns, run_ends);
    }
    Piece {
        // Two flat triangles in each row miss the bend between two columns by
        // about a quarter of the row times how far the stroke turns there.
        rows: ((fit.widest() / ROW_SPAN).ceil() as usize).clamp(ROWS[0], ROWS[1]),
        runs,
        turns: corners
            .iter()
            .filter(|corner| corner.sweep)
            .map(|corner| turn(corner, fit))
            .collect(),
    }
}

/// A single column shows nothing unless the mark ends there.
fn keep(runs: &mut Vec<Run>, mut columns: Vec<Column>, ends: [bool; 2]) {
    if columns.len() > 1 || ends != [false; 2] {
        columns.shrink_to_fit();
        runs.extend(Run::new(columns, ends));
    }
}

/// At a corner the artwork column turns about the vertex.
fn turn(corner: &Corner, fit: &Fit<'_>) -> Turn {
    let [arrival, sample] = fit.tone_samples(corner.at);
    // When the protected ends meet at the vertex, every column in the
    // collapsed middle turns here. At any artwork y, tone is linear between
    // pixel centers. Its maximum is at one endpoint or an intervening center.
    let first = (arrival.x + 0.5).floor() as usize;
    let end = (sample.x - 0.5).ceil() as usize;
    let centers = (first..end).map(|index| index as f32 + 0.5);
    let other = (arrival.x != sample.x).then_some(arrival.x);
    Turn {
        at: [corner.vertex.x, corner.vertex.y],
        along: [corner.before, corner.after].map(|along| [along.x, along.y]),
        angle: corner.turn,
        width: sample.width,
        columns: std::iter::once(sample.x)
            .chain(centers)
            .chain(other)
            .collect(),
    }
}

/// The artwork on all its strips. A contour that a reveal ends early has its
/// own artwork, limited by how far its bristles have come.
pub(super) fn ribbons(
    tone: &Tone,
    scale: f32,
    pieces: Vec<(Piece, Option<Window>)>,
) -> Vec<Ribbon> {
    let whole = |pieces| Ribbon {
        artwork: tone.artwork.clone(),
        strips: Shared::new(Strips { scale, pieces }),
    };
    let mut ribbons = Vec::new();
    let mut together = Vec::new();
    for (piece, limit) in pieces {
        if let Some(limit) = limit {
            // Only the last visible contour can end early. The contours
            // before it keep their artwork, even where the two cross.
            ribbons.push(whole(take(&mut together)));
            ribbons.push(Ribbon {
                artwork: tone.limited(limit),
                ..whole(vec![piece])
            });
        } else {
            together.push(piece);
        }
    }
    ribbons.push(whole(together));
    ribbons.retain(|ribbon| !ribbon.strips.pieces.is_empty());
    ribbons
}

/// Refuse strips that take too many triangles, or that leave the coordinates
/// a painter can hold. `pixel` is the length of one pixel in local units.
pub(super) fn check(strips: &Strips, pixel: f32, budget: &mut Budget) -> Result<()> {
    let margin = MARGIN * pixel / strips.scale;
    for piece in &strips.pieces {
        let band = 6. * (piece.rows + 2) as f64;
        for run in &piece.runs {
            let ends = run.ends().iter().filter(|&&end| end).count();
            budget.spend(band * (run.columns().len() - 1 + ends) as f64, 0.)?;
        }
        for turn in &piece.turns {
            let steps = turn.steps(margin) as f64;
            // A column holds two points a row, and a band two triangles.
            budget.spend((steps + 1.) * (2 * piece.rows + 6) as f64, 0.)?;
            budget.spend(band * steps * turn.columns.len() as f64, 0.)?;
        }
    }
    let within = |[x, y]: [f32; 2], [dx, dy]: [f32; 2], beyond: f32, width: f32| {
        let reach = width / 2. + margin;
        let (x, y) = (x + dx * beyond, y + dy * beyond);
        [reach, -reach].iter().all(|offset| {
            let corner = [x - dy * offset, y + dx * offset];
            corner.iter().all(|n| (n * strips.scale).is_finite())
        })
    };
    let columns_fit = strips.pieces.iter().all(|piece| {
        let runs = piece.runs.iter().all(|run| {
            let edges = [run.columns().first(), run.columns().last()];
            let beyond = edges.into_iter().flatten().zip([-margin, margin]);
            run.columns()
                .iter()
                .all(|column| within(column.at, column.along, 0., column.width))
                && beyond.zip(run.ends()).all(|((column, beyond), end)| {
                    !end || within(column.at, column.along, beyond, column.width)
                })
        });
        runs && piece.turns.iter().all(|turn| {
            turn.along
                .iter()
                .all(|&along| within(turn.at, along, 0., turn.width))
        })
    });
    ensure!(columns_fit, "brushed stroke exceeds native coordinates");
    Ok(())
}

/// The memory that strips hold.
pub(super) fn bytes(strips: &Strips) -> usize {
    let pieces = strips.pieces.iter().map(|piece| {
        let runs = piece
            .runs
            .iter()
            .map(|run| size_of::<Run>() + size_of_val(run.columns()));
        let turns = piece
            .turns
            .iter()
            .map(|turn| size_of::<Turn>() + turn.columns.capacity() * size_of::<f32>());
        size_of::<Piece>() + runs.sum::<usize>() + turns.sum::<usize>()
    });
    size_of::<Strips>() + pieces.sum::<usize>()
}

#[cfg(test)]
mod tests {
    use super::super::{
        Artwork, Brush, Kind, Profile,
        samples::{Stroke, coverage},
        tone,
    };
    use super::*;
    use skia_safe::Path;

    fn bent(mark: nothing_picture::Mark) -> Vec<Ribbon> {
        match mark.tone {
            nothing_picture::Tone::Bent(ribbons) => ribbons,
            nothing_picture::Tone::Scattered { .. } => panic!("a stretched mark"),
        }
    }

    #[test]
    fn an_open_stroke_ends_and_a_closed_lap_does_not() {
        let art = coverage(|_, _| 255);
        let [ribbon] = &bent(Stroke::new(&art, "M10 20H110", 20.).mark(None))[..] else {
            panic!("one artwork")
        };
        let column = |at, x| Column {
            at: [at, 20.],
            along: [1., 0.],
            x,
            width: 20.,
        };
        let straight = Run::new(vec![column(10., 0.), column(110., 100.)], [true; 2]).unwrap();
        assert_eq!(ribbon.artwork, art);
        assert_eq!(ribbon.strips.pieces.len(), 1);
        assert_eq!(ribbon.strips.pieces[0].rows, 4);
        assert_eq!(ribbon.strips.pieces[0].runs, [straight]);
        let lap = "M60 20A40 40 0 0 1 60 100A40 40 0 0 1 60 20Z";
        let ribbons = bent(Stroke::new(&art, lap, 20.).mark(None));
        let runs = &ribbons[0].strips.pieces[0].runs;
        assert!(runs.iter().all(|run| run.ends() == [false; 2]));
    }

    #[test]
    fn the_column_turns_at_a_corner_between_two_runs() {
        let art = coverage(|_, _| 255);
        let ribbons = bent(Stroke::new(&art, "M10 20H60V70", 20.).mark(None));
        let piece = &ribbons[0].strips.pieces[0];
        let [first, second] = &piece.runs[..] else {
            panic!("a run on each side")
        };
        assert_eq!(
            (first.ends(), second.ends()),
            ([true, false], [false, true])
        );
        let [turn] = &piece.turns[..] else {
            panic!("one corner")
        };
        let (arrives, leaves) = (first.columns().last().unwrap(), second.columns()[0]);
        assert_eq!((arrives.at, leaves.at), ([60., 20.], [60., 20.]));
        assert_eq!((arrives.along, leaves.along), ([1., 0.], [0., 1.]));
        assert_eq!((turn.at, turn.along), ([60., 20.], [[1., 0.], [0., 1.]]));
        assert_eq!(turn.columns, [arrives.x]);
        assert!((turn.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn a_jump_in_width_separates_the_columns_on_both_sides() -> Result<()> {
        let art = Artwork::Tone(Tone::new(vec![255; 2000], [100, 20])?);
        let brush = Brush {
            art: &art,
            kind: Kind::Stretch,
            profile: Some(Profile {
                stops: vec![[0., 1.], [0.5, 1.], [0.5, 0.25], [1., 0.25]],
            }),
            ends: [0.; 2],
        };
        let path = Path::from_svg("M0 40H100").unwrap();
        let ribbons = bent(tone(&brush, &path, 40., 1., None, None)?.unwrap().mark);
        let runs = &ribbons[0].strips.pieces[0].runs;
        let widths = |run: &Run| {
            run.columns()
                .iter()
                .map(|c| (c.x, c.width))
                .collect::<Vec<_>>()
        };
        assert_eq!(runs.len(), 2);
        assert_eq!(widths(&runs[0]), [(0., 40.), (50., 40.)]);
        assert_eq!(widths(&runs[1]), [(50., 10.), (100., 10.)]);
        assert_eq!(
            [runs[0].ends(), runs[1].ends()],
            [[true, false], [false, true]]
        );
        Ok(())
    }

    #[test]
    fn a_reveal_limits_the_artwork_only_where_it_ends() {
        let art = coverage(|x, y| if y < 10 && x >= 90 { 0 } else { 128 });
        let stroke = |window| Stroke {
            ends: [0., 20.],
            reveal: Some(window),
            ..Stroke::new(&art, "M20 50H120M20 140H120", 20.)
        };
        let ribbons = bent(stroke([0.1, 0.75]).mark(None));
        assert_eq!(ribbons.len(), 2);
        assert!(ribbons[0].artwork == art && ribbons[1].artwork != art);
        let starts = |ribbon: &Ribbon| ribbon.strips.pieces[0].runs[0].columns()[0].at;
        assert_eq!(starts(&ribbons[0]), [40., 50.]);
        assert_eq!(starts(&ribbons[1]), [20., 140.]);
        // At a pen lift nothing is cut short.
        let whole = bent(stroke([0., 0.5]).mark(None));
        assert_eq!(whole.len(), 1);
        assert_eq!(whole[0].artwork, art);
    }

    #[test]
    fn strips_beyond_the_work_limit_or_the_coordinates_are_refused() {
        let art = coverage(|_, _| 255);
        let ribbons = bent(Stroke::new(&art, "M10 20H60V70", 20.).mark(None));
        let strips = &ribbons[0].strips;
        let spent = |points| Budget {
            points,
            ..Budget::default()
        };
        let mut budget = spent(0.);
        check(strips, 1., &mut budget).unwrap();
        // Three bands of columns and two ends in six rows, then the turn.
        let bands = strips.pieces[0]
            .runs
            .iter()
            .map(|run| run.columns().len() - 1);
        let bands = bands.sum::<usize>() + 2;
        let steps = strips.pieces[0].turns[0].steps(MARGIN);
        let turn = (steps + 1) * 14 + 36 * steps;
        assert_eq!(budget.points, (36 * bands + turn) as f64);
        let error = check(strips, 1., &mut spent(super::super::polygons::POINTS)).unwrap_err();
        assert_eq!(error.to_string(), "a brushed stroke needs too many points");
        let straight = bent(Stroke::new(&art, "M10 20H110", 20.).mark(None));
        let error = check(&straight[0].strips, f32::MAX, &mut spent(0.)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "brushed stroke exceeds native coordinates"
        );
    }
}
