//! Cuts the strips of a mark into triangles.
use super::{Corner, Laid, On, quad};
use nothing_picture::{Bounds, Piece, Place, Ribbon};
use std::{mem, ops::Range};

/// How many pixels the triangles reach past the artwork, so that their own
/// edge never shows.
const MARGIN: f64 = 1.5;

type Point = [f32; 2];

/// Corners across the stroke. The triangles before them and after them share
/// them.
struct Row {
    corners: Vec<Corner>,
    /// The box around their points of the shelf.
    around: Bounds,
    /// The number of the first one, once a triangle needs them.
    first: Option<u32>,
}

impl Row {
    const NEW: Self = Self {
        corners: Vec::new(),
        around: Bounds::NOTHING,
        first: None,
    };

    /// The same row without a corner.
    fn again(&mut self) -> &mut Self {
        self.corners.clear();
        (self.around, self.first) = (Bounds::NOTHING, None);
        self
    }

    /// The number of the first corner in the list that all of them are in then.
    fn number(&mut self, all: &mut Vec<Corner>) -> u32 {
        *self.first.get_or_insert_with(|| {
            let first = all.len() as u32;
            all.extend_from_slice(&self.corners);
            first
        })
    }
}

/// Add the triangles of a ribbon, and those beyond it, where the outermost
/// tone goes on.
pub(super) fn cut(ribbon: &Ribbon, on: &On, laid: &mut Laid) {
    let scale = ribbon.strips.scale;
    let height = ribbon.artwork.size()[1] as f32;
    let margin = margin(&on.place, scale);
    for piece in &ribbon.strips.pieces {
        cut_piece(piece, (on, scale, height), &margin, laid);
    }
}

/// How far something has to go on straight ahead, in the units of the strips,
/// to end so many pixels past an edge that runs in a direction. A mark can be
/// squeezed, so that is another length for each.
fn margin(place: &Place, scale: f32) -> impl Fn(Point) -> f32 {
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
    (on, scale, height): (&On, f32, f32),
    margin: &impl Fn(Point) -> f32,
    laid: &mut Laid,
) {
    let rows = piece.rows;
    let fill = |row: &mut Row, at: Point, along: Point, x: f32, width: f32| {
        let mut add = |by: f32, y: f32| {
            let at = [at[0] - along[1] * by, at[1] + along[0] * by];
            let at = on.place.at(at.map(|at| f64::from(at) * f64::from(scale)));
            row.around.meet(at);
            row.corners.push(on.corner(at, [x, y].map(f64::from)));
        };
        let half = width / 2.;
        let margin = margin(along);
        add(-half - margin, 0.);
        for row in 0..=rows {
            let y = height * row as f32 / rows as f32;
            add((y - height / 2.) * width / height, y);
        }
        add(half + margin, height);
    };
    let mut band = |near: &mut Row, far: &mut Row, past: bool| {
        let [a, b] = [near.around, far.around];
        if !on.sees([a.min, a.max, b.min, b.max]) {
            return;
        }
        let near = near.number(&mut laid.corners);
        let far = far.number(&mut laid.corners);
        let quads = |these: Range<u32>| {
            these.flat_map(move |at| quad([near + at, near + at + 1, far + at, far + at + 1]))
        };
        let last = rows as u32 + 1;
        if past {
            laid.beyond.extend(quads(0..last + 1));
        } else {
            laid.triangles.extend(quads(1..last));
            laid.beyond.extend(quads(0..1).chain(quads(last..last + 1)));
        }
    };

    let [mut last, mut next, mut end] = [Row::NEW; 3];
    for run in &piece.runs {
        let (columns, ends) = (run.columns(), run.ends());
        for (number, column) in columns.iter().enumerate() {
            let [x, y] = column.along;
            let here = |row: &mut Row, by: f32| {
                let at = [column.at[0] + x * by, column.at[1] + y * by];
                fill(row, at, column.along, column.x, column.width);
            };
            here(next.again(), 0.);
            if number == 0 && ends[0] {
                here(end.again(), -margin([-y, x]));
                band(&mut end, &mut next, true);
            }
            if number > 0 {
                band(&mut last, &mut next, false);
            }
            if number + 1 == columns.len() && ends[1] {
                here(end.again(), margin([-y, x]));
                band(&mut next, &mut end, true);
            }
            mem::swap(&mut last, &mut next);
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
            fill(last.again(), turn.at, along(0), x, turn.width);
            for step in 1..=steps {
                fill(next.again(), turn.at, along(step), x, turn.width);
                band(&mut last, &mut next, false);
                mem::swap(&mut last, &mut next);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Column, Format, Pixels, Run, Strips};
    use std::sync::Arc;

    /// A straight mark of 30 by 6 pixels on a shelf of 40 by 20, of which so
    /// much is seen. Four columns of the artwork are laid there in three rows.
    fn laid(seen: Bounds) -> Laid {
        let artwork = Pixels::new([30, 3], Format::Coverage, Arc::new(vec![255; 90]));
        let columns = [0., 10., 20., 30.].map(|x| Column {
            at: [5. + x, 10.],
            along: [1., 0.],
            x,
            width: 6.,
        });
        let piece = Piece {
            rows: 3,
            runs: vec![Run::new(columns.into(), [true; 2]).unwrap()],
            turns: Vec::new(),
        };
        let ribbon = Ribbon {
            artwork: artwork.unwrap(),
            strips: Strips {
                scale: 1.,
                pieces: vec![piece],
            }
            .into(),
        };
        let on = On {
            place: Place::scaled([1.; 2]),
            area: seen,
            size: [40., 20.],
        };
        let mut laid = Laid::default();
        cut(&ribbon, &on, &mut laid);
        laid
    }

    fn all() -> Bounds {
        Bounds {
            min: [0.; 2],
            max: [40., 20.],
        }
    }

    /// How many pixels some triangles take. All of them turn the same way.
    fn pixels(triangles: &[[u32; 3]], corners: &[Corner]) -> f32 {
        let areas = triangles.iter().map(|corner| {
            let [a, b, c] = corner.map(|corner| corners[corner as usize].at);
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            assert!(area > 0., "{area}");
            // The shelf goes from -1 to 1.
            area / 2. * 20. * 10.
        });
        areas.sum()
    }

    #[test]
    fn triangles_share_their_corners_and_never_overlap() {
        let laid = laid(all());
        // A row across the mark for each column and past both ends. Each has the
        // lines between the rows of the artwork, and one past it on both sides.
        assert_eq!(laid.corners.len(), (4 + 2) * (4 + 2));
        assert_eq!(laid.triangles.len(), 3 * 3 * 2);
        assert_eq!(laid.beyond.len(), (3 * 2 + 2 * 5) * 2);
        let inside = pixels(&laid.triangles, &laid.corners);
        assert!((inside - 30. * 6.).abs() < 0.01, "{inside}");
        let around = pixels(&laid.beyond, &laid.corners);
        assert!((around - (33. * 9. - 30. * 6.)).abs() < 0.01, "{around}");
    }

    #[test]
    fn what_nobody_sees_takes_no_corners() {
        let mut half = all();
        half.max[0] = 17.;
        // Two of the three parts between the columns, and the end before them.
        assert_eq!(laid(half).corners.len(), 4 * 6);
        half.min[1] = 15.;
        assert!(laid(half).corners.is_empty());
    }
}
