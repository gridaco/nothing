//! Cuts the strips of a mark into triangles.
use super::{Corner, On};
use crate::pixels::ToPixels;
use nothing_picture::{Piece, Ribbon};

/// How many pixels the triangles reach past the artwork, so that their own
/// edge never shows.
const MARGIN: f64 = 1.5;

type Point = [f32; 2];

/// A row of corners across the stroke, each with its place on the artwork.
type Row = Vec<(Point, Point)>;

/// Add the triangles of a ribbon, and those `beyond` it, where the outermost
/// tone goes on.
pub(super) fn cut(ribbon: &Ribbon, on: &On, strips: &mut Vec<Corner>, beyond: &mut Vec<Corner>) {
    let scale = ribbon.strips.scale;
    let height = ribbon.artwork.size()[1] as f32;
    let margin = margin(&on.place, scale);
    let mut lay = |[a, b]: [&[(Point, Point)]; 2], past: bool| {
        let corners = [a[0], a[1], b[0], b[1]].map(|(at, artwork)| {
            let at = at.map(|at| f64::from(at) * f64::from(scale));
            (on.place.at(at), artwork.map(f64::from))
        });
        on.quad(corners, if past { beyond } else { strips });
    };
    for piece in &ribbon.strips.pieces {
        cut_piece(piece, height, &margin, &mut lay);
    }
}

/// How far something has to go on straight ahead, in the units of the strips,
/// to end so many pixels past an edge that runs in a direction. A mark can be
/// squeezed, so that is another length for each.
fn margin(place: &ToPixels, scale: f32) -> impl Fn(Point) -> f32 {
    let ([a, b, _], [d, e, _]) = (place.across, place.down);
    let area = (a * e - b * d).abs() * f64::from(scale);
    move |edge| {
        let [x, y] = edge.map(f64::from);
        let long = (a * x + b * y).hypot(d * x + e * y);
        let margin = (MARGIN * long / area) as f32;
        // What is squeezed to a line shows nothing.
        if margin.is_finite() { margin } else { 0. }
    }
}

/// Lay everything between the columns of one contour, in the units of its
/// strips. The outer rows go on past the artwork, and so do its ends.
fn cut_piece(
    piece: &Piece,
    height: f32,
    margin: &impl Fn(Point) -> f32,
    lay: &mut impl FnMut([&[(Point, Point)]; 2], bool),
) {
    let rows = piece.rows;
    let row = |at: Point, along: Point, x: f32, width: f32| -> Row {
        let aside = |by: f32| [at[0] - along[1] * by, at[1] + along[0] * by];
        let half = width / 2.;
        let margin = margin(along);
        let inside = (0..=rows).map(|row| {
            let y = height * row as f32 / rows as f32;
            (aside((y - height / 2.) * width / height), [x, y])
        });
        let first = (aside(-half - margin), [x, 0.]);
        let last = (aside(half + margin), [x, height]);
        [first].into_iter().chain(inside).chain([last]).collect()
    };
    let mut band = |near: &Row, far: &Row, past: bool| {
        for at in 0..=rows + 1 {
            let past = past || at == 0 || at == rows + 1;
            lay([&near[at..at + 2], &far[at..at + 2]], past);
        }
    };

    for run in &piece.runs {
        let mut before: Option<Row> = None;
        let (columns, ends) = (run.columns(), run.ends());
        for (number, column) in columns.iter().enumerate() {
            let [x, y] = column.along;
            let here = |by: f32| {
                let at = [column.at[0] + x * by, column.at[1] + y * by];
                row(at, column.along, column.x, column.width)
            };
            let margin = margin([-y, x]);
            let current = here(0.);
            if number == 0 && ends[0] {
                band(&here(-margin), &current, true);
            }
            if let Some(before) = &before {
                band(before, &current, false);
            }
            if number + 1 == columns.len() && ends[1] {
                band(&current, &here(margin), true);
            }
            before = Some(current);
        }
    }
    for turn in &piece.turns {
        let steps = turn.steps();
        let [before, after] = turn.along;
        let along = |step: usize| match step {
            // The first and the last row are those of the runs.
            0 => before,
            _ if step == steps => after,
            _ => {
                let (sine, cosine) = (turn.angle * step as f32 / steps as f32).sin_cos();
                [
                    before[0] * cosine - before[1] * sine,
                    before[0] * sine + before[1] * cosine,
                ]
            }
        };
        for &x in &turn.columns {
            let mut last = row(turn.at, along(0), x, turn.width);
            for step in 1..=steps {
                let next = row(turn.at, along(step), x, turn.width);
                band(&last, &next, false);
                last = next;
            }
        }
    }
}
