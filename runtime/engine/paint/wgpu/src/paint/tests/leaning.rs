//! Blurs, shadows and glass that were squeezed before they were turned, down to
//! nothing. They go along a line that leans, and are compared with plain sums
//! along it.
use super::{
    soft::{Light, grouped},
    *,
};
use nothing_picture::Behind;

const SIZE: [u32; 2] = [48, 36];

const SQUEEZES: [f64; 4] = [0., 1e-7, 1e-3, 0.02];
const TURNS: [f64; 9] = [0., 2., 31., 45., 76., 90., 133., 180., 270.];

/// Squeezed across the line that it goes along, and then turned around the
/// middle of the picture.
fn turned(degrees: f64, squeezed: f64) -> Place {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Place {
        across: [cos, -sin * squeezed, 23.4].map(|part| part as f32),
        down: [sin, cos * squeezed, 17.7].map(|part| part as f32),
    }
}

/// Two boxes and a disc around the middle.
fn shapes() -> [Kind; 3] {
    let disc = Shared::new(Outline::Ellipse(Bounds {
        min: [4.2, -4.6],
        max: [16.7, 7.9],
    }));
    [
        (rect([-14., -12.], [-8., 12.]), [0.9, 0.3, 0.1, 1.]),
        (rect([-19., 1.5], [8., 6.5]), [0.1, 0.8, 0.3, 1.]),
        (disc, [0.2, 0.3, 1., 0.7]),
    ]
    .map(|(outline, [red, green, blue, alpha])| {
        drawing(outline, plain(color(red, green, blue, alpha)))
    })
}

fn painted(items: Items) -> Vec<[u8; 4]> {
    let picture = Picture::of(SIZE, items);
    paint(&mut painter(), &picture, Quality::Finished)
}

/// Which pixel this is, in rows from the top.
fn pixel(at: usize) -> [i32; 2] {
    let [width, _] = SIZE;
    let at = at as i32;
    [at % width as i32, at / width as i32]
}

/// Add up what lies on a line through a point, by a Gaussian. `way` is as long
/// as its deviation.
fn along(source: impl Fn([i32; 2]) -> Shade, point: [f64; 2], way: [f64; 2]) -> Shade {
    // Look four times in each pixel.
    let count = (way[0].hypot(way[1]) * 4.).ceil();
    let last = 4 * count as i32;
    let (mut sum, mut all) = ([0.; 4], 0.);
    for step in -last..=last {
        let far = f64::from(step) / count;
        let share = (-far * far / 2.).exp();
        all += share;
        let there = [0, 1].map(|axis| point[axis] + way[axis] * far);
        let [x, y] = there.map(f64::floor);
        let [right, low] = [there[0] - x, there[1] - y];
        for (corner, much) in [
            ([0, 0], (1. - right) * (1. - low)),
            ([1, 0], right * (1. - low)),
            ([0, 1], (1. - right) * low),
            ([1, 1], right * low),
        ] {
            let shade = source([x as i32 + corner[0], y as i32 + corner[1]]);
            for (sum, shade) in sum.iter_mut().zip(shade) {
                *sum += shade * much * share;
            }
        }
    }
    sum.map(|sum| sum / all)
}

/// Some pixels, and the least and the most that each of them should show.
type Expected = Vec<(usize, [Shade; 2])>;

/// What pixels show that are softened along a line. The device looks at whole
/// rows or columns, so what it finds can lie a bit beside the line.
fn softened(source: impl Fn([i32; 2]) -> Shade, degrees: f64, sigma: f64) -> Expected {
    let (sin, cos) = degrees.to_radians().sin_cos();
    // They lie on every row and on every column.
    let pixels = (0..(SIZE[0] * SIZE[1]) as usize).step_by(7);
    let pixels = pixels.map(|at| {
        let [x, y] = pixel(at).map(f64::from);
        let mut ends = [[1.; 4], [0.; 4]];
        for beside in [-0.35, 0., 0.35] {
            let point = [x - sin * beside, y + cos * beside];
            let shade = along(&source, point, [cos * sigma, sin * sigma]);
            for (part, shown) in change(shade, stored).into_iter().enumerate() {
                ends[0][part] = shown.min(ends[0][part]);
                ends[1][part] = shown.max(ends[1][part]);
            }
        }
        (at, ends)
    });
    pixels.collect()
}

/// Look for the pixel that is farthest from what it should show, in 255ths.
fn worst(items: Items, expected: &Expected) -> (f64, String) {
    let painted = painted(items);
    let mut worst = (0., String::new());
    for &(at, ends) in expected {
        let bytes = painted[at];
        let [least, most] = ends.map(|shade| shade.map(|part| part * 255.));
        let off = (0..4).map(|part| {
            let shown = f64::from(bytes[part]);
            (least[part] - shown).max(shown - most[part])
        });
        let off = off.fold(0., f64::max);
        if off > worst.0 {
            let pixel = pixel(at);
            let text = format!("{pixel:?} is {bytes:?} instead of {least:.1?} to {most:.1?}");
            worst = (off, text);
        }
    }
    worst
}

/// The shapes on a paper.
fn paper() -> Items {
    let mut items = Items::default();
    let paper = plain(color(0.95, 0.9, 0.8, 1.));
    items.push(Place::HERE, drawing(rect([-5.; 2], [60.; 2]), paper));
    for shape in shapes() {
        items.push(turned(0., 1.), shape);
    }
    items
}

fn behind(sigma: f64, within: Option<Shared<Outline>>) -> Group {
    let sigma = sigma as f32;
    Group {
        behind: Some(Behind { sigma, within }),
        ..Group::default()
    }
}

#[test]
fn glass_softens_along_a_line() {
    let below = Light::of(paper(), SIZE, 0);
    let last = SIZE.map(|side| side as i32 - 1);
    // Past the edges of the picture the outermost colors go on.
    let below = |[x, y]: [i32; 2]| below.at([x.clamp(0, last[0]), y.clamp(0, last[1])]);
    for degrees in TURNS {
        for sigma in [2.5, 6., 21., 160.] {
            let expected = softened(below, degrees, sigma);
            for squeezed in SQUEEZES {
                let mut items = paper();
                let open = items.open();
                items.close(open, turned(degrees, squeezed), behind(sigma, None));
                let (off, text) = worst(items, &expected);
                assert!(off < 4.5, "{degrees} {sigma} {squeezed}: {text}");
            }
        }
    }
}

/// A group that is squeezed, with things in it that are as much too large.
fn group(degrees: f64, squeezed: f64, list: Vec<Effect>) -> Items {
    let large = Place {
        across: [1., 0., 0.],
        down: [0., (1. / squeezed) as f32, 0.],
    };
    let inside = shapes().map(|kind| (large, kind));
    grouped(turned(degrees, squeezed), effects(list), inside.to_vec())
}

/// One after the other they soften as much as one whose square is the sum of
/// theirs.
#[test]
fn blurs_soften_along_a_line() {
    for degrees in [2., 45., 76., 133., 180.] {
        let sharp = Light::of(group(degrees, 1e-3, Vec::new()), SIZE, 46);
        for sigmas in [&[4_f64][..], &[11.], &[3., 4.], &[9., 5.]] {
            let sigma = sigmas.iter().map(|sigma| sigma * sigma).sum::<f64>().sqrt();
            let expected = softened(|at| sharp.at(at), degrees, sigma);
            for squeezed in &SQUEEZES[1..] {
                let blurs = sigmas.iter().map(|&sigma| Effect::Blur {
                    sigma: sigma as f32,
                });
                let items = group(degrees, *squeezed, blurs.collect());
                let (off, text) = worst(items, &expected);
                assert!(off < 4.5, "{degrees} {sigmas:?} {squeezed}: {text}");
            }
        }
    }
}

/// How far two paintings are apart where that is most.
fn apart(one: &[[u8; 4]], other: &[[u8; 4]]) -> u8 {
    let parts = one.as_flattened().iter().zip(other.as_flattened());
    parts.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

/// A thing that is seen from its edge doesn't show, and neither does what it
/// casts. All else stays as it is.
#[test]
fn what_is_squeezed_to_nothing_changes_nothing() {
    let shadow = |sigma: f32| Shadow {
        sigma,
        offset: [3.5, -2.25],
        color: color(0.1, 0.1, 0.7, 1.),
    };
    let blur = || Effect::Blur { sigma: 6. };
    let drop = || Effect::DropShadow(shadow(9.));
    let lists = [
        vec![blur()],
        vec![drop(), drop()],
        vec![blur(), drop()],
        vec![drop(), blur()],
        vec![Effect::InnerShadow(shadow(2.)), blur()],
    ];
    let alone = painted(paper());
    for degrees in TURNS {
        for squeezed in [0., 1e-7] {
            let place = turned(degrees, squeezed);
            for list in &lists {
                let mut items = paper();
                let open = items.open();
                for shape in shapes() {
                    items.push(Place::HERE, shape);
                }
                items.close(open, place, effects(list.clone()));
                assert!(painted(items) == alone, "{degrees} {squeezed} {list:?}");
            }
            let round = Shared::new(Outline::Ellipse(Bounds {
                min: [-20.; 2],
                max: [20.; 2],
            }));
            for within in [round, rect([-9.; 2], [12.; 2])] {
                let mut items = paper();
                let open = items.open();
                items.close(open, place, behind(5., Some(within)));
                let off = apart(&painted(items), &alone);
                // An image of what is below rounds once more.
                assert!(off <= 1, "{degrees} {squeezed}: {off}");
            }
        }
    }
}

/// Past 45 degrees it goes down first and then across, or the other way round.
#[test]
fn nothing_jumps_while_glass_turns() {
    for (sigma, squeezed) in [(4., 0.02), (4., 0.3), (20., 0.02), (20., 0.3), (90., 0.)] {
        for around in [0., 45., 90., 135., 180.] {
            let turns = (-4..=4).map(|step| {
                let mut items = paper();
                let open = items.open();
                let place = turned(around + f64::from(step) * 0.02, squeezed);
                items.close(open, place, behind(sigma, None));
                painted(items)
            });
            let turns: Vec<_> = turns.collect();
            for (step, pair) in turns.windows(2).enumerate() {
                let off = apart(&pair[0], &pair[1]);
                assert!(off <= 3, "{sigma} {squeezed} {around} {step}: {off}");
            }
        }
    }
}
