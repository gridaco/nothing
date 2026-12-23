//! Brush marks, compared with their artwork read point by point.
use super::*;
use crate::pixels::ToPixels;
use nothing_picture::{Column, Mark, Overlap, Piece, Ribbon, Run, Strips, Tone, Turn};

/// Artwork without two equal neighbors.
fn artwork([width, height]: [u32; 2]) -> Pixels {
    let bytes = (0..width * height).map(|at| (at * 97 + at / width * 41 + 20) as u8);
    Pixels::new([width, height], Format::Coverage, Arc::new(bytes.collect())).unwrap()
}

/// Paint a black mark that nothing cuts, and return its alpha.
fn tone(size: [u32; 2], place: Place, tone: Tone) -> impl Fn([u32; 2]) -> f64 {
    let everywhere = rect([-1000.; 2], [1000.; 2]);
    let mark = Mark {
        footprint: everywhere,
        pixel: 1.,
        tone,
    };
    let mut items = Items::default();
    let ink = plain(color(0., 0., 0., 1.));
    items.push(
        place,
        Kind::Drawing(Drawing {
            shape: Shape::Mark(mark),
            inks: ink,
        }),
    );
    let painted = paint(&mut painter(), &Picture::of(size, items), Quality::Draft);
    move |[x, y]| f64::from(painted[(y * size[0] + x) as usize][3])
}

/// The average of the artwork under a box. Its outermost pixels go on.
fn under(artwork: &Pixels, at: [f64; 2], size: [f64; 2]) -> f64 {
    let [width, height] = artwork.size().map(|side| side as i32);
    let part = |axis: usize, pixel: i32| {
        let (low, high) = (at[axis] - size[axis] / 2., at[axis] + size[axis] / 2.);
        (high.min(f64::from(pixel) + 1.) - low.max(pixel.into())).max(0.) / size[axis]
    };
    let mut sum = 0.;
    for y in -40..height + 40 {
        for x in -40..width + 40 {
            let there = y.clamp(0, height - 1) * width + x.clamp(0, width - 1);
            sum += f64::from(artwork.bytes()[there as usize]) * part(0, x) * part(1, y);
        }
    }
    sum
}

/// A straight strip that shows the whole artwork from one point to another.
fn strip(artwork: &Pixels, [from, to]: [[f32; 2]; 2], width: f32, ends: [bool; 2]) -> Ribbon {
    let away = [to[0] - from[0], to[1] - from[1]];
    let long = away[0].hypot(away[1]);
    let along = away.map(|by| by / long);
    let columns = [0., 0.3, 1.].map(|part| Column {
        at: [0, 1].map(|axis| (from[axis] + away[axis] * part) / 2.),
        along,
        x: artwork.size()[0] as f32 * part,
        width: width / 2.,
    });
    Ribbon {
        artwork: artwork.clone(),
        strips: Shared::new(Strips {
            // Its lengths are half as long as those of the mark.
            scale: 2.,
            pieces: vec![Piece {
                rows: 2,
                runs: vec![Run::new(columns.to_vec(), ends).unwrap()],
                turns: Vec::new(),
            }],
        }),
    }
}

#[test]
fn a_strip_shows_its_artwork_and_goes_on_a_little() {
    // One is as large as its artwork, one larger, and one shrinks.
    for (size, [left, right], [top, bottom]) in [
        ([16, 8], [4., 20.], [5., 13.]),
        ([7, 3], [4., 25.], [4., 16.]),
        ([60, 31], [4.5, 24.], [6., 16.]),
    ] {
        let artwork = artwork(size);
        let middle = (top + bottom) / 2.;
        let ends = [[left, middle], [right, middle]];
        let ribbon = strip(&artwork, ends, bottom - top, [true; 2]);
        let painted = tone([30, 20], Place::HERE, Tone::Bent(vec![ribbon]));
        let [left, right, top, bottom] = [left, right, top, bottom].map(f64::from);
        let [across, down] = size.map(f64::from);
        let step = [across / (right - left), down / (bottom - top)];
        for y in 0..20 {
            for x in 0..30 {
                let [cx, cy] = [x, y].map(|at| f64::from(at) + 0.5);
                let beyond = |by: f64| {
                    cx >= left - by && cx < right + by && cy >= top - by && cy < bottom + by
                };
                let expected = if beyond(1.5) {
                    let at = [
                        ((cx - left) * step[0]).clamp(0., across),
                        ((cy - top) * step[1]).clamp(0., down),
                    ];
                    let size = step.map(|step| step.max(1.));
                    // Past the end its last column goes on, as wide as before.
                    let wide = if cx < left || cx > right { 1. } else { size[0] };
                    let high = if cy < top || cy > bottom { 1. } else { size[1] };
                    under(&artwork, at, [wide, high])
                } else {
                    0.
                };
                let painted = painted([x, y]);
                assert!(
                    (painted - expected).abs() < 1.6,
                    "{size:?} [{x}, {y}]: {painted}, {expected}"
                );
            }
        }
    }
}

#[test]
fn the_strongest_tone_stays_where_a_mark_crosses_itself() {
    let gray = |byte| Pixels::new([1, 1], Format::Coverage, Arc::new(vec![byte])).unwrap();
    let (faint, strong) = (gray(60), gray(200));
    let level = strip(&strong, [[2., 10.], [28., 10.]], 6., [true; 2]);
    let upright = strip(&faint, [[15., 2.], [15., 18.]], 6., [true; 2]);
    for order in [
        vec![level.clone(), upright.clone()],
        vec![upright.clone(), level.clone()],
    ] {
        let painted = tone([30, 20], Place::HERE, Tone::Bent(order));
        assert_eq!(painted([15, 10]), 200.);
        assert_eq!(painted([5, 10]), 200.);
        assert_eq!(painted([15, 3]), 60.);
        // Just past the strong one, and still on the faint one.
        assert_eq!(painted([15, 6]), 60.);
        // Past it, and nothing else is there.
        assert_eq!(painted([5, 6]), 200.);
        assert_eq!(painted([5, 4]), 0.);
    }
}

#[test]
fn artwork_sweeps_around_a_corner_of_the_stroke() {
    let art = Pixels::new([1, 2], Format::Coverage, Arc::new(vec![80, 220])).unwrap();
    let turn = Turn {
        at: [15., 10.],
        along: [[1., 0.], [0., 1.]],
        angle: std::f32::consts::FRAC_PI_2,
        width: 14.,
        columns: vec![0.],
    };
    let ribbon = Ribbon {
        artwork: art,
        strips: Shared::new(Strips {
            scale: 1.,
            pieces: vec![Piece {
                rows: 1,
                runs: Vec::new(),
                turns: vec![turn],
            }],
        }),
    };
    let painted = tone([30, 20], Place::HERE, Tone::Bent(vec![ribbon]));
    // The top of the artwork sweeps through the quarter above on the right,
    // the bottom through the one below on the left.
    assert_eq!(painted([18, 6]), 80.);
    assert_eq!(painted([11, 13]), 220.);
    assert_eq!([painted([11, 6]), painted([19, 14])], [0.; 2]);
    // It goes on for a pixel and a half past a reach of seven.
    assert_eq!([painted([15, 2]), painted([15, 0])], [80., 0.]);
}

#[test]
fn copies_are_combined_at_four_points_of_a_pixel() {
    let artwork = artwork([5, 4]);
    let turned = Place {
        across: [2.1, -0.9, 9.3],
        down: [1.1, 1.8, 2.2],
    };
    let mut copies = vec![turned];
    // Two share an edge, which must not leave too much along it.
    for x in [3., 13.] {
        copies.push(Place {
            across: [2., 0., x],
            down: [0., 2., 9.4],
        });
    }
    let flat = Place {
        across: [1., 1., 3.],
        down: [1., 1., 3.],
    };
    copies.push(flat);
    let place = Place {
        across: [1.15, 0.2, -1.],
        down: [-0.1, 0.95, 1.5],
    };
    for overlap in [Overlap::Accumulate, Overlap::Strongest] {
        let scattered = Tone::Scattered {
            artwork: artwork.clone(),
            copies: Shared::new(copies.clone()),
            overlap,
        };
        let painted = tone([30, 22], place, scattered);
        let mut close = 0;
        for y in 0..22 {
            for x in 0..30 {
                let points = [[0.25, 0.25], [0.75, 0.25], [0.25, 0.75], [0.75, 0.75]];
                let tones = points.map(|[across, down]| {
                    let at = [f64::from(x) + across, f64::from(y) + down];
                    copies.iter().fold(0., |tone, copy| {
                        let back = ToPixels::scaled([1.; 2]).stand(&place).stand(copy).back();
                        let there = back.map_or(0., |back| artwork.coverage(back.at(at)));
                        overlap.combine(tone, there)
                    })
                });
                let expected = f64::from(tones.iter().sum::<f32>()) / 4. * 255.;
                let off = (painted([x, y]) - expected).abs();
                // The device rounds corners, so it can see a point beside an
                // edge on the other side of it.
                assert!(
                    off < 1.1 || off < 64.,
                    "{overlap:?} [{x}, {y}]: off by {off}"
                );
                close += u32::from(off < 1.1);
            }
        }
        assert!(close > 30 * 22 - 3, "{overlap:?}: {close}");
    }
}
