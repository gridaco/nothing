//! Numbers that no film needs: blurs that are far wider than a picture, and
//! things that are far larger. Each of them is painted, and takes no more room
//! than others.
use super::{
    soft::{below, grouped},
    *,
};
use crate::{cut::Cuts, pixels::Block, plan::nodes::Nodes};
use nothing_picture::{Behind, BoxShadow};

const SIZE: [u32; 2] = [96, 64];

/// Pixels, however far.
const WIDTHS: [f32; 14] = [
    1., 5., 30., 200., 900., 2100., 5000., 4e4, 1e6, 2e7, 3.5e10, 1e19, 1e30, 3.4e38,
];

fn behind(sigma: f32) -> Group {
    let within = None;
    Group {
        behind: Some(Behind { sigma, within }),
        ..Group::default()
    }
}

/// Upright stripes that end at these, and how light each of them is.
struct Stripes {
    ends: [f32; 5],
    colors: [[f32; 3]; 4],
}

impl Stripes {
    /// The outer ones are so wide.
    fn new(wide: f32) -> Self {
        let width = SIZE[0] as f32;
        Self {
            ends: [0., wide, 41., width - wide, width],
            colors: [[1., 0., 0.], [0.1, 0.9, 0.2], [0.8, 0.8, 1.], [0., 0.1, 1.]],
        }
    }

    /// All of them behind glass.
    fn items(&self, sigma: f32) -> Items {
        let mut items = Items::default();
        for ([red, green, blue], ends) in self.colors.into_iter().zip(self.ends.windows(2)) {
            let stripe = rect([ends[0], 0.], [ends[1], 1e4]);
            let color = color(red, green, blue, 1.);
            items.push(Place::HERE, drawing(stripe, plain(color)));
        }
        let open = items.open();
        items.close(open, Place::HERE, behind(sigma));
        items
    }

    /// What a point so far to the right should show. The outermost stripes go
    /// on.
    fn softened(&self, x: f64, sigma: f32) -> [f64; 3] {
        let left_of = |end: usize| match end {
            0 => 0.,
            4 => 1.,
            end => below((f64::from(self.ends[end]) - x) / f64::from(sigma)),
        };
        [0, 1, 2].map(|part| {
            let shares = (0..4).map(|at| left_of(at + 1) - left_of(at));
            let colors = shares.zip(self.colors);
            let sum: f64 = colors
                .map(|(share, color)| share * light(color[part].into()))
                .sum();
            stored(sum) * 255.
        })
    }
}

fn off(pixel: &[u8; 4], expected: [f64; 3]) -> f64 {
    let off = [0, 1, 2].map(|part| (f64::from(pixel[part]) - expected[part]).abs());
    off.into_iter().fold(0., f64::max)
}

/// Even if it is a million times wider than the picture, the outermost columns
/// count as what they are.
#[test]
fn glass_can_be_as_wide_as_a_number() {
    let stripes = Stripes::new(1.);
    for sigma in WIDTHS {
        let picture = Picture::of(SIZE, stripes.items(sigma));
        let painted = paint(&mut painter(), &picture, Quality::Finished);
        // A stripe of one pixel can't be softened evenly by one pixel.
        let most = 1.5 + 3. / f64::from(sigma);
        for (at, pixel) in painted.iter().enumerate() {
            let x = at % SIZE[0] as usize;
            let expected = stripes.softened(x as f64 + 0.5, sigma);
            let off = off(pixel, expected);
            assert!(off < most, "{sigma} at {x}: {pixel:?} {expected:.1?}");
        }
    }
}

/// The same for scenes that are turned in the picture. One is a thin strip.
#[test]
fn glass_in_a_turned_scene_can_be_as_wide_as_a_number() {
    let stripes = Stripes::new(12.);
    let (sin, cos) = 0.4_f64.sin_cos();
    let place = Place {
        across: [cos, -sin, 14.],
        down: [sin, cos, -12.],
    };
    let worst = |height: u32, sigma: f32| {
        let mut items = Items::default();
        let scene = Picture::of([SIZE[0], height], stripes.items(sigma)).scene;
        items.push(place, Kind::Scene(Shared::new(scene)));
        let painted = paint(&mut painter(), &Picture::of(SIZE, items), Quality::Finished);
        let mut worst = 0_f64;
        for (at, pixel) in painted.iter().enumerate() {
            let width = SIZE[0] as usize;
            let [x, y] = [at % width, at / width].map(|at| at as f64 + 0.5);
            let [x, y] = [x - place.across[2], y - place.down[2]];
            let [x, y] = [x * cos + y * sin, y * cos - x * sin];
            // Pixels at its edges show less of it.
            if (1.0..95.).contains(&x) && (1.0..f64::from(height) - 1.).contains(&y) {
                worst = worst.max(off(pixel, stripes.softened(x, sigma)));
            }
        }
        worst
    };
    // From some width on nothing gets softer, see `End::widest`. So a bit of the
    // light doesn't come from the edges then.
    for (height, widest, last) in [(64, 48. * 64., 13.), (5, 48. * 20., 30.)] {
        for sigma in WIDTHS {
            let most = match sigma {
                // Its sharp edges aren't painted at the centers of pixels.
                ..5. => 25.,
                ..30. => 5.,
                _ if sigma < widest => 2.,
                _ => last,
            };
            let worst = worst(height, sigma);
            assert!(worst < most, "{height} {sigma}: {worst:.1}");
        }
    }
}

/// How many pixels all textures have together that a picture takes.
pub(super) fn room(painter: &mut Painter, picture: &Picture) -> u64 {
    let window = Block {
        min: [0; 2],
        size: picture.size,
    };
    let nodes = Nodes::new(Subject::Picture(picture), window, &mut Cuts::default());
    let room = Room::of(ROOM);
    let plan = Plan::new(&nodes, window, (Quality::Finished, room), &[]).unwrap();
    let layout = laid_out(painter, &plan, room);
    let sizes = layout.stages.iter().map(|stage| stage.texture().1);
    sizes
        .map(|size| size.map(u64::from).iter().product::<u64>())
        .sum()
}

#[test]
fn a_wider_blur_takes_no_more_room() {
    let upright = Place {
        across: [1., 0., 100.],
        down: [0., 1., 60.],
    };
    let turned = Place {
        across: [0.8, -0.6, 200.],
        down: [0.6, 0.8, -90.],
    };
    let mut painter = painter();
    for (name, place) in [("upright", upright), ("turned", turned)] {
        let mut takes = |sigma: f32| {
            let mut inside = Stripes::new(9.).items(sigma);
            let open = inside.open();
            let everywhere = rect([-1e6; 2], [1e6; 2]);
            inside.push(
                Place::HERE,
                drawing(everywhere, plain(color(1., 0., 0., 1.))),
            );
            inside.close(open, Place::HERE, effects(vec![Effect::Blur { sigma }]));
            let scene = Picture::of([800, 500], inside).scene;
            let mut items = Items::default();
            items.push(place, Kind::Scene(Shared::new(scene)));
            room(&mut painter, &Picture::of([1000, 700], items))
        };
        let first = takes(2000.);
        for sigma in &WIDTHS[5..] {
            let now = takes(*sigma);
            assert!(now * 5 < first * 6, "{name} {sigma}: {now} after {first}");
        }
    }
}

/// What is beside an effect never depends on how wide that is.
#[test]
fn a_thing_stays_with_its_endless_shadow() {
    let outline = Outline::Box {
        bounds: Bounds {
            min: [30., 20.],
            max: [66., 44.],
        },
        radii: [[0.; 2]; 4],
    };
    let shape = Shared::new(outline.clone());
    let red = || drawing(shape.clone(), plain(color(1., 0.2, 0., 1.)));
    // Of the shape and of what is beside it.
    let shown = |items| {
        let picture = Picture::of(SIZE, items);
        let painted = paint(&mut painter(), &picture, Quality::Draft);
        [painted[32 * 96 + 48], painted[10 * 96 + 20]]
    };
    let near = |[shown, expected]: [f64; 2]| (shown - expected).abs() < 2.5;
    for sigma in WIDTHS {
        for by in [[0.; 2], [3., -5.], [1e9, 0.], [-3.4e38, 3.4e38]] {
            // How much of the shape comes to a point.
            let share = |at: [f64; 2]| {
                let sides = [0, 1].map(|axis| {
                    let [start, end] = [[30., 66.], [20., 44.]][axis];
                    let from =
                        |edge: f64| (edge + f64::from(by[axis]) - at[axis]) / f64::from(sigma);
                    below(from(end)) - below(from(start))
                });
                sides[0] * sides[1] * 255.
            };
            let [on, beside] = [share([48.5, 32.5]), share([20.5, 10.5])];
            let shadow = Shadow {
                sigma,
                offset: by,
                color: color(0., 0., 0., 1.),
            };
            let alike = Effect::DropShadow(shadow);
            let list = effects(vec![alike]);
            let [shape_shown, around] =
                shown(grouped(Place::HERE, list, vec![(Place::HERE, red())]));
            assert_eq!(shape_shown, [255, 51, 0, 255], "{sigma} {by:?}");
            assert!(
                near([around[3].into(), beside]),
                "{sigma} {by:?}: {around:?} {beside}"
            );

            // Inside of a shape everything around it casts the shadow.
            let inner = effects(vec![Effect::InnerShadow(shadow)]);
            let [inner, _] = shown(grouped(Place::HERE, inner, vec![(Place::HERE, red())]));
            let left = stored(light(1.) * on / 255.) * 255.;
            assert!(
                near([inner[0].into(), left]),
                "{sigma} {by:?}: {inner:?} {left}"
            );
            for inset in [false, true] {
                let mut items = Items::default();
                items.push(Place::HERE, red());
                let shadow = BoxShadow {
                    shadow,
                    caster: Some(outline.clone()),
                    edge: shape.clone(),
                    inset,
                };
                items.push(Place::HERE, Kind::BoxShadow(shadow));
                let [inside, around] = shown(items);
                let expected = if inset { [on, 0.] } else { [255., beside] };
                let shown = [inside[0], around[3]].map(f64::from);
                let is_right = (0..2).all(|at| near([shown[at], expected[at]]));
                assert!(is_right, "{inset} {sigma} {by:?}: {shown:?} {expected:?}");
            }
        }
    }
}

/// However short a ramp is, it shows its last color after its end.
#[test]
fn a_ramp_can_be_as_short_as_a_number() {
    let stops = [(0., [1., 0., 0.]), (0.5, [0., 1., 0.]), (1., [0., 0.4, 1.])];
    let stops = stops.map(|(at, [red, green, blue])| Stop {
        at,
        color: color(red, green, blue, 1.),
    });
    let mut painter = painter();
    for short in [1e-45, 1e-38, 1e-37, 1e-30, 1e-19, 1e-9, 0.1, 9.] {
        let center = [0.; 2];
        let ramps = [
            Ramp::Linear {
                from: center,
                to: [short, short / 3.],
            },
            Ramp::Radial {
                center,
                radius: short,
            },
            Ramp::Diamond {
                center,
                radii: [short; 2],
            },
            Ramp::Diamond {
                center,
                radii: [7., short],
            },
        ];
        for ramp in ramps {
            for scale in [0.01, 1., 300.] {
                let place = Place {
                    across: [0.8 * scale, -0.6 * scale, 10.2],
                    down: [0.6 * scale, 0.8 * scale, 7.7],
                };
                let fill = Fill::Gradient(Gradient {
                    ramp,
                    stops: stops.to_vec(),
                });
                let blend = Blend::Normal;
                let far = 40. / scale;
                let shape = rect([-far; 2], [far; 2]);
                let mut items = Items::default();
                items.push(place, drawing(shape, vec![Ink { fill, blend }]));
                let picture = Picture::of([24, 16], items);
                let differs = differs(&mut painter, &picture, Quality::Draft, 0., 1.5 + coarse());
                assert_eq!(differs, None, "{ramp:?} {scale}");
            }
        }
    }
}

/// Nothing that the format accepts fails, or is too much for the device.
#[test]
fn no_number_is_too_much() {
    let numbers = [0., 1e-38, 0.3, 40., 3e3, 1e7, 1e20, 3.4e38];
    let shadow = |sigma: f32, by: f64| Shadow {
        sigma,
        offset: [by, -by].map(|by| by as f32),
        color: color(0.1, 0.2, 0.3, 1.),
    };
    let square = Bounds {
        min: [-20.; 2],
        max: [30.; 2],
    };
    let shape = || rect(square.min, square.max);
    let red = || drawing(shape(), plain(color(1., 0.2, 0., 1.)));
    let mut painter = painter();
    let mut places = 0;
    for scale in numbers.into_iter().chain([-1., 1e-3, 1e5]) {
        for [sin, cos] in [[0., 1.], [0.6, 0.8]] {
            for squeezed in [1., 0., 1e-20] {
                places += 1;
                let place = Place {
                    across: [cos * scale, -sin * scale * squeezed, 45.],
                    down: [sin * scale, cos * scale * squeezed, 30.],
                };
                // One picture with all of them would take many times the memory.
                for (number, sigma) in numbers.into_iter().enumerate() {
                    // Past some width all blurs are the same, so the first of
                    // those is enough, and the widest.
                    let is_endless = |sigma: f64| scale.abs() * sigma > 1e7;
                    if (1..7).contains(&number) && is_endless(numbers[number - 1]) {
                        continue;
                    }
                    let turn = places + number;
                    let by = scale.min(1e9) * sigma;
                    let sigma = sigma as f32;
                    let list = [
                        Effect::Blur { sigma },
                        Effect::DropShadow(shadow(sigma, by)),
                        Effect::InnerShadow(shadow(sigma, by)),
                    ];
                    let [one, blur] = [turn % 3, 0].map(|at| list[at].clone());
                    let mut inside = Items::default();
                    // Each alone, and one of them around another.
                    let alone = list.map(|effect| vec![effect]);
                    for list in alone.into_iter().chain([vec![one.clone(), blur, one]]) {
                        let open = inside.open();
                        inside.push(Place::HERE, red());
                        inside.close(open, place, effects(list));
                    }
                    for within in [None, Some(shape())] {
                        let open = inside.open();
                        let about = Group {
                            behind: Some(Behind { sigma, within }),
                            ..Group::default()
                        };
                        inside.close(open, place, about);
                    }
                    let shadow = BoxShadow {
                        shadow: shadow(sigma, by),
                        caster: Some(Outline::Box {
                            bounds: square,
                            radii: [[3.; 2]; 4],
                        }),
                        edge: shape(),
                        inset: false,
                    };
                    inside.push(place, Kind::BoxShadow(shadow));
                    // Every other scene stands at the same place once more.
                    let (size, at) = if turn % 2 == 0 {
                        ([60, 40], place)
                    } else {
                        ([40, 30], Place::HERE)
                    };
                    let mut items = Items::default();
                    let scene = Picture::of(size, inside).scene;
                    items.push(at, Kind::Scene(Shared::new(scene)));
                    let picture = Picture::of([40, 30], items);
                    let painted = painted(&mut painter, &picture, Quality::Draft);
                    assert!(painted.is_ok(), "{place:?}, {sigma}: {painted:?}");
                    // Whoever paints another picture has seen the last one. If
                    // nobody waited, the device would need room for all of them.
                    bytes(&painted.unwrap());
                }
            }
        }
    }
}
