//! Brush marks, compared with their artwork read point by point.
use super::*;
use nothing_picture::{Column, Mark, Overlap, Piece, Place, Ribbon, Run, Strips, Tone, Turn};

/// Artwork without two equal neighbors.
pub(super) fn artwork([width, height]: [u32; 2]) -> Pixels {
    let bytes = (0..width * height).map(|at| (at * 97 + at / width * 41 + 20) as u8);
    Pixels::new([width, height], Format::Coverage, Arc::new(bytes.collect())).unwrap()
}

/// Paint a black mark that nothing cuts, and return its alpha.
fn tone(size: [u32; 2], place: Place, tone: Tone) -> impl Fn([u32; 2]) -> f64 {
    cut_tone(size, place, rect([-1000.; 2], [1000.; 2]), tone)
}

fn cut_tone(
    size: [u32; 2],
    place: Place,
    footprint: Shared<Outline>,
    tone: Tone,
) -> impl Fn([u32; 2]) -> f64 {
    let mark = Mark { footprint, tone };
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

/// A straight strip that shows the whole artwork from one point to another.
pub(super) fn strip(
    artwork: &Pixels,
    [from, to]: [[f32; 2]; 2],
    width: f32,
    ends: [bool; 2],
) -> Ribbon {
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
    // One is as large as its artwork, one larger, and one shrinks. Even there a
    // pixel shows one point of it.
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
                        ((cx - left) * step[0]).clamp(0.001, across - 0.001),
                        ((cy - top) * step[1]).clamp(0.001, down - 0.001),
                    ];
                    f64::from(artwork.coverage(at)) * 255.
                } else {
                    0.
                };
                let painted = painted([x, y]);
                assert!(
                    (painted - expected).abs() < 1.6 + coarse(),
                    "{size:?} [{x}, {y}]: {painted}, {expected}"
                );
            }
        }
    }
}

/// Solid artwork leaves nothing but the shape that cuts it, also where a mark
/// is much shorter one way than the other, as on a plane that is seen from
/// the side.
#[test]
fn only_the_footprint_cuts_a_mark_that_is_squeezed() {
    let size = [48, 40];
    let solid = Pixels::new([1, 1], Format::Coverage, Arc::new(vec![255])).unwrap();
    let squeezed = [
        // Across the strip, along it, and aslant.
        ([1., 0., 0.], [0., 0.12, 14.98]),
        ([0.12, 0., 20.98], [0., 1., 0.]),
        ([0.6, 0.55, -4.], [0.5, 0.6, -2.2]),
    ];
    for (across, down) in squeezed {
        let place = Place { across, down };
        let ends = [[6., 20.], [42., 20.]];
        let ribbon = strip(&solid, ends, 28., [true; 2]);
        let outline = rect([6., 6.], [42., 34.]);
        let mark = cut_tone(size, place, outline.clone(), Tone::Bent(vec![ribbon]));
        let mut items = Items::default();
        items.push(place, drawing(outline, plain(color(0., 0., 0., 1.))));
        let whole = paint(&mut painter(), &Picture::of(size, items), Quality::Draft);
        for y in 0..size[1] {
            for x in 0..size[0] {
                let expected = f64::from(whole[(y * size[0] + x) as usize][3]);
                assert_eq!(mark([x, y]), expected, "{place:?} [{x}, {y}]");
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

/// The footprint lies right around the copies. Cut by both, their edges would
/// be too faint.
#[test]
fn a_copy_is_cut_once() {
    let artwork = Pixels::new([1, 1], Format::Coverage, Arc::new(vec![200])).unwrap();
    let copy = Place {
        across: [12.2, 0., 4.4],
        down: [0., 9.8, 5.6],
    };
    let tone = Tone::Scattered {
        artwork,
        copies: Shared::new(vec![copy]),
        overlap: Overlap::Accumulate,
    };
    let painted = cut_tone([30, 20], Place::HERE, rect([4.4, 5.6], [16.6, 15.4]), tone);
    let row = [3, 4, 5, 15, 16, 17].map(|x| painted([x, 10]));
    assert_eq!(row, [0., 100., 200., 200., 100., 0.]);
    let column = [4, 5, 6, 14, 15, 16].map(|y| painted([10, y]));
    assert_eq!(column, [0., 100., 200., 200., 100., 0.]);
    assert_eq!(painted([4, 5]), 50.);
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
                        let back = place.after(copy).back();
                        let there = back.map_or(0., |back| artwork.coverage(back.at(at)));
                        overlap.combine(tone, there)
                    })
                });
                let expected = f64::from(tones.iter().sum::<f32>()) / 4. * 255.;
                let off = (painted([x, y]) - expected).abs();
                // The device rounds corners, so it can see a point beside an
                // edge on the other side of it.
                assert!(off < 64., "{overlap:?} [{x}, {y}]: off by {off}");
                close += u32::from(off < 1.1 + coarse());
            }
        }
        assert!(close > 30 * 22 - 3, "{overlap:?}: {close}");
    }
}

/// Each copy adds a two-hundredth of what is still bare. Rounding after each of
/// them would stall partway through.
#[test]
fn many_faint_copies_add_up() {
    let copies = |strength: u8, count: usize| {
        let artwork = Pixels::new([1, 1], Format::Coverage, Arc::new(vec![strength])).unwrap();
        let copy = Place {
            across: [8., 0., 1.],
            down: [0., 6., 1.],
        };
        let scattered = Tone::Scattered {
            artwork,
            copies: Shared::new(vec![copy; count]),
            overlap: Overlap::Accumulate,
        };
        tone([10, 8], Place::HERE, scattered)([5, 4])
    };
    let cases = [
        (1, 321),
        (1, 900),
        (2, 60),
        (5, 100),
        (20, 40),
        (128, 4),
        (255, 1),
    ];
    for (strength, count) in cases {
        let bare = 1. - f64::from(strength) / 255.;
        let expected = (1. - bare.powi(count as i32)) * 255.;
        let painted = copies(strength, count);
        let off = (painted - expected).abs();
        assert!(
            off < 0.8,
            "{count} times {strength}: {painted}, not {expected}"
        );
    }
}

/// What one copy loses by rounding, others gain. So the shader has to know
/// which one it lays, whatever strips it has laid before.
#[test]
fn each_copy_is_rounded_by_its_own_number() {
    // Each is 20.48 steps dense. See `density` in `mark.wgsl`.
    let faint = Pixels::new([1, 1], Format::Coverage, Arc::new(vec![10])).unwrap();
    let mut copies = Vec::new();
    let mut steps = [0.; 2];
    for number in 0..64 {
        // Those that lose lie on the left, the others on the right.
        let gains = number * 40503 % 65536 > 65536 * 52 / 100;
        copies.push(Place {
            across: [8., 0., if gains { 11. } else { 1. }],
            down: [0., 6., 1.],
        });
        steps[usize::from(gains)] += if gains { 21. } else { 20. };
    }
    let copies = Mark {
        footprint: rect([0.; 2], [20., 8.]),
        tone: Tone::Scattered {
            artwork: faint,
            copies: Shared::new(copies),
            overlap: Overlap::Accumulate,
        },
    };
    // The tallest mark is laid first.
    let ribbon = strip(&artwork([16, 8]), [[0., 28.], [20., 28.]], 40., [true; 2]);
    let tall = Mark {
        footprint: rect([0., 8.], [20., 48.]),
        tone: Tone::Bent(vec![ribbon]),
    };
    let mut items = Items::default();
    for mark in [tall, copies] {
        let shape = Shape::Mark(mark);
        let inks = plain(color(0., 0., 0., 1.));
        items.push(Place::HERE, Kind::Drawing(Drawing { shape, inks }));
    }
    let painted = paint(
        &mut painter(),
        &Picture::of([20, 48], items),
        Quality::Draft,
    );
    for (x, steps) in [5, 15].into_iter().zip(steps) {
        let expected = (1. - f64::exp(-steps / 512.)) * 255.;
        let painted = f64::from(painted[4 * 20 + x][3]);
        assert!(
            (painted - expected).abs() < 0.8,
            "at {x}: {painted}, not {expected}"
        );
    }
}

/// Some have several inks, which are piled first. Each has to find its own
/// tone after that.
#[test]
fn every_mark_keeps_its_own_tone() {
    let tones = [60, 200, 120, 90, 250, 30];
    let mut items = Items::default();
    for (row, tone) in (0..).zip(tones) {
        let artwork = Pixels::new([1, 1], Format::Coverage, Arc::new(vec![tone])).unwrap();
        let [top, middle] = [row * 4, row * 4 + 2].map(|at| at as f32);
        let ribbon = strip(&artwork, [[2., middle], [28., middle]], 4., [true; 2]);
        let mark = Mark {
            footprint: rect([4., top], [26., top + 4.]),
            tone: Tone::Bent(vec![ribbon]),
        };
        let inks = [plain(color(1., 1., 1., 1.)), plain(color(0., 0., 0., 1.))];
        let inks = if row % 2 == 0 {
            inks.concat()
        } else {
            inks[1].clone()
        };
        let shape = Shape::Mark(mark);
        items.push(Place::HERE, Kind::Drawing(Drawing { shape, inks }));
    }
    let painted = paint(
        &mut painter(),
        &Picture::of([30, 24], items),
        Quality::Draft,
    );
    let shown = (0..6).map(|row| painted[(row * 4 + 2) * 30 + 15][3]);
    assert!(shown.eq(tones));
}
