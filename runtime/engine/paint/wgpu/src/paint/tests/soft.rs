//! Blurs, shadows and glass, compared with integrals and with plain sums over
//! every pixel.
use super::*;
use crate::pixels::ToPixels;
use nothing_picture::{Behind, BoxShadow};

/// The part of a Gaussian that lies below a point.
pub(super) fn below(at: f64) -> f64 {
    // Abramowitz and Stegun, 7.1.26.
    let x = at.abs() / 2_f64.sqrt();
    let t = 1. / (1. + 0.327_591_1 * x);
    let parts = [
        0.254_829_592,
        -0.284_496_736,
        1.421_413_741,
        -1.453_152_027,
        1.061_405_429,
    ];
    let sum = parts.iter().rev().fold(0., |sum, part| (sum + part) * t);
    let above = sum * (-x * x).exp() / 2.;
    if at > 0. { 1. - above } else { above }
}

/// How much a pixel shows of a line that goes from one point to another and
/// was softened.
fn soft_line([from, to]: [f64; 2], sigma: f64, pixel: f64) -> f64 {
    // What lies left of a point, summed up to there.
    let sum = |at: f64| {
        if sigma == 0. {
            return at.max(0.);
        }
        let density = (-at * at / (2. * sigma * sigma)).exp() / std::f64::consts::TAU.sqrt();
        at * below(at / sigma) + sigma * density
    };
    let past = |edge: f64| sum(pixel + 1. - edge) - sum(pixel - edge);
    past(from) - past(to)
}

/// Look for the pixel that is farthest from what it should show, in 255ths.
fn worst(picture: &Picture, expected: impl Fn([f64; 2]) -> Shade) -> (f64, String) {
    let [width, _] = picture.size;
    let mut worst = (0., String::new());
    for (at, bytes) in (0..).zip(paint(&mut painter(), picture, Quality::Finished)) {
        let pixel = [at % width, at / width];
        let shade = expected(pixel.map(f64::from)).map(|part| part * 255.);
        let off = (0..4).map(|part| (f64::from(bytes[part]) - shade[part]).abs());
        let off = off.fold(0., f64::max);
        if off > worst.0 {
            worst = (
                off,
                format!("{pixel:?} is {bytes:?} instead of {shade:.1?}"),
            );
        }
    }
    worst
}

pub(super) fn grouped(place: Place, about: Group, inside: Vec<(Place, Kind)>) -> Items {
    let mut items = Items::default();
    let open = items.open();
    for (place, kind) in inside {
        items.push(place, kind);
    }
    items.close(open, place, about);
    items
}

const RED: [f32; 4] = [0.8, 0.2, 0.4, 1.];

fn red_box(min: [f32; 2], max: [f32; 2]) -> Kind {
    let [red, green, blue, alpha] = RED;
    drawing(rect(min, max), plain(color(red, green, blue, alpha)))
}

fn red(alpha: f64) -> Shade {
    RED.map(|part| f64::from(part) * alpha)
}

#[test]
fn a_blur_is_as_wide_as_it_says() {
    let ([left, top], [right, bottom]) = ([13.25, 9.5], [31.5, 20.75]);
    for (sigma, allowed) in [
        // An edge within a pixel can't be told from a softer one, so narrow
        // blurs are only about right.
        (0.15, 6.),
        (0.3, 9.),
        (0.5, 11.),
        (0.8, 8.),
        (1.3, 6.),
        (2.5, 2.),
        (7.9, 1.),
        (8.1, 1.),
        (13., 0.8),
        (16.1, 0.8),
        (40., 0.8),
    ] {
        for [wide, high] in [[1., 1.], [2., 0.5]] {
            let place = Place {
                across: [wide, 0., 0.],
                down: [0., high, 0.],
            };
            let shape = red_box([left / wide, top / high], [right / wide, bottom / high]);
            let blur = effects(vec![Effect::Blur { sigma }]);
            let items = grouped(place, blur, vec![(Place::HERE, shape)]);
            let picture = Picture::of([44, 30], items);
            let (off, text) = worst(&picture, |[x, y]| {
                let [sigma_x, sigma_y] = [wide, high].map(|scale| f64::from(sigma * scale));
                let across = soft_line([left.into(), right.into()], sigma_x, x);
                let down = soft_line([top.into(), bottom.into()], sigma_y, y);
                red(across * down)
            });
            assert!(off < allowed, "{sigma} {wide} {high}: {text}");
        }
    }
}

/// What a picture shows and what lies around it, as light.
#[derive(Clone)]
pub(super) struct Light {
    /// How many pixels there are around the picture.
    around: i32,
    size: [i32; 2],
    pixels: Vec<Shade>,
}

impl Light {
    pub(super) fn of(items: Items, size: [u32; 2], around: u32) -> Self {
        let size = size.map(|side| side + 2 * around);
        let picture = Picture {
            size,
            scale: [1.; 2],
            scene: Scene {
                extent: size.map(f64::from),
                background: None,
                effects: Vec::new(),
                content: Content::Flat {
                    view: Place {
                        across: [1., 0., around as f32],
                        down: [0., 1., around as f32],
                    },
                    items,
                },
            },
        };
        let pixels = (0..size[0] * size[1]).map(|at| {
            let [shade, _] = expected(
                &picture,
                Quality::Finished,
                [at % size[0], at / size[0]],
                0.,
            );
            change(shade, light)
        });
        Self {
            around: around as i32,
            size: size.map(|side| side as i32),
            pixels: pixels.collect(),
        }
    }

    pub(super) fn at(&self, [x, y]: [i32; 2]) -> Shade {
        let [x, y] = [x + self.around, y + self.around];
        let [width, height] = self.size;
        if (0..width).contains(&x) && (0..height).contains(&y) {
            self.pixels[(y * width + x) as usize]
        } else {
            [0.; 4]
        }
    }
}

/// Add up everything around a pixel, by a Gaussian that can be turned and that
/// is moved.
fn softened(
    source: impl Fn([i32; 2]) -> Shade,
    pixel: [f64; 2],
    sigma: f64,
    place: Place,
    by: [f64; 2],
) -> Shade {
    let ([a, b, _], [d, e, _]) = (place.across, place.down);
    let [a, b, d, e] = [a, b, d, e].map(f64::from);
    let area = a * e - b * d;
    let by = [a * by[0] + b * by[1], d * by[0] + e * by[1]];
    let reach = (4. * sigma * a.hypot(b).max(d.hypot(e))).ceil() as i32;
    let middle = [0, 1].map(|axis| (pixel[axis] - by[axis]).round());
    let (mut sum, mut all) = ([0.; 4], 0.);
    for y in -reach..=reach {
        for x in -reach..=reach {
            let there = [middle[0] + f64::from(x), middle[1] + f64::from(y)];
            let [x, y] = [0, 1].map(|axis| pixel[axis] - by[axis] - there[axis]);
            let away = [(e * x - b * y) / area, (a * y - d * x) / area];
            let away = (away[0].powi(2) + away[1].powi(2)) / (sigma * sigma);
            let share = (-away / 2.).exp();
            all += share;
            let shade = source(there.map(|at| at as i32));
            for (sum, part) in sum.iter_mut().zip(shade) {
                *sum += part * share;
            }
        }
    }
    sum.map(|part| part / all)
}

const TURNED: Place = Place {
    across: [1.173, -0.527, 9.1],
    down: [0.619, 0.931, -7.3],
};

fn shadow(sigma: f32, offset: [f32; 2]) -> Shadow {
    Shadow {
        sigma,
        offset,
        color: color(0.1, 0.35, 0.9, 0.7),
    }
}

fn mix(a: Shade, b: Shade, part: f64) -> Shade {
    [0, 1, 2, 3].map(|at| a[at] + (b[at] - a[at]) * part)
}

#[test]
fn glass_softens_what_is_below_and_no_more() {
    glass_softens(1.);
}

/// Nothing at all shows through between the stripes, or a little.
#[test]
fn glass_softens_what_is_see_through() {
    glass_softens(0.);
    glass_softens(0.35);
}

fn glass_softens(paper: f32) {
    // Stripes on a paper that goes to the edge.
    let paper = |items: &mut Items| {
        let paper = plain(color(0.95, 0.9, 0.8, paper));
        items.push(Place::HERE, drawing(rect([-5., -5.], [50., 50.]), paper));
        for at in [0., 9., 21.] {
            items.push(Place::HERE, red_box([at, 3.5], [at + 5., 25.]));
        }
    };
    let [width, height] = [36, 28];
    let mut below = Items::default();
    paper(&mut below);
    let light = Light::of(below, [width, height], 0);
    // Past the edges the outermost colors go on.
    let outermost =
        |[x, y]: [i32; 2]| light.at([x.clamp(0, width as i32 - 1), y.clamp(0, height as i32 - 1)]);
    let tint = [0., 0.4, 1., 1.];
    let within = rect([-4., 6.], [21.5, 40.]);
    for (sigma, place, within) in [
        (1.5, Place::HERE, None),
        (6., Place::HERE, None),
        (6., Place::HERE, Some(within)),
        (3., TURNED, None),
    ] {
        let mut items = Items::default();
        paper(&mut items);
        let open = items.open();
        let upright = place == Place::HERE;
        if upright {
            let tint = plain(color(tint[0], tint[1], tint[2], 0.3));
            items.push(Place::HERE, drawing(rect([12., 0.], [30., 24.]), tint));
        }
        let behind = Behind {
            sigma,
            within: within.clone(),
        };
        let about = Group {
            behind: Some(behind),
            opacity: 0.75,
            ..Group::default()
        };
        items.close(open, place, about);
        let picture = Picture::of([width, height], items);
        let (off, text) = worst(&picture, |[x, y]| {
            let below = light.at([x as i32, y as i32]);
            let soft = softened(outermost, [x, y], sigma.into(), place, [0.; 2]);
            let part = match within {
                Some(_) => soft_line([-4., 21.5], 0., x) * soft_line([6., 40.], 0., y),
                None => 1.,
            };
            let glass = change(mix(below, soft, part), stored);
            let sharp = change(below, stored);
            let tinted = upright && (12. ..30.).contains(&x) && y < 24.;
            [0, 1, 2, 3].map(|at| {
                let glass = glass[at];
                let much = if tinted { 0.3 } else { 0. };
                let glass = glass + (f64::from(tint[at]) - glass) * much;
                sharp[at] + (glass - sharp[at]) * 0.75
            })
        });
        assert!(off < 2.5, "{sigma} {place:?} {}: {text}", within.is_some());
    }
}

/// A scene that is placed between pixels must not jump when something in it
/// starts to soften what is below.
#[test]
fn glass_that_starts_moves_nothing_beside_it() {
    let size = [64, 48];
    let place = Place {
        across: [1.13, 0.04, 3.3],
        down: [-0.04, 1.13, 5.7],
    };
    let glass = Bounds {
        min: [30.4, 18.2],
        max: [41., 27.],
    };
    let shown = |glass: Option<Bounds>| {
        let mut items = Items::default();
        for at in [0., 9.3, 21.7, 33.] {
            items.push(Place::HERE, red_box([at, 3.5], [at + 5., 31.2]));
        }
        if let Some(glass) = glass {
            let open = items.open();
            let behind = Behind {
                sigma: 2.,
                within: Some(rect(glass.min, glass.max)),
            };
            let about = Group {
                behind: Some(behind),
                ..Group::default()
            };
            items.close(open, Place::HERE, about);
        }
        let scene = Scene {
            extent: [48.3, 32.6],
            background: Some(color(0.9, 0.95, 0.8, 1.)),
            effects: Vec::new(),
            content: Content::Flat {
                view: Place::HERE,
                items,
            },
        };
        let mut items = Items::default();
        items.push(place, Kind::Scene(Shared::new(scene)));
        paint(&mut painter(), &Picture::of(size, items), Quality::Finished)
    };
    let (without, with) = (shown(None), shown(Some(glass)));
    let there = ToPixels::scaled([1.; 2]).stand(&place).area(&glass);
    let mut softened = 0;
    for (at, (without, with)) in without.iter().zip(&with).enumerate() {
        let pixel = [at % size[0] as usize, at / size[0] as usize].map(|at| at as f64);
        let beside = (0..2)
            .any(|axis| pixel[axis] + 1. <= there.min[axis] || pixel[axis] >= there.max[axis]);
        if beside {
            assert_eq!(without, with, "{pixel:?}");
        } else {
            softened += usize::from(without != with);
        }
    }
    assert!(softened > 80, "{softened}");
}

#[test]
fn glass_that_softens_nothing_changes_nothing() {
    for within in [None, Some(rect([12.3, 8.6], [41.7, 30.2]))] {
        let shown = |behind: Option<f32>| {
            let mut items = Items::default();
            for at in [0., 9.3, 21.7, 33.] {
                items.push(Place::HERE, red_box([at, 3.5], [at + 5., 31.2]));
            }
            let open = items.open();
            items.push(Place::HERE, red_box([14.2, 11.], [30.9, 20.4]));
            let about = Group {
                behind: behind.map(|sigma| Behind {
                    sigma,
                    within: within.clone(),
                }),
                mask: Some(Mask::Outline {
                    place: Place::HERE,
                    outline: rect([10.4, 7.], [39.5, 33.3]),
                }),
                opacity: 0.7,
                ..Group::default()
            };
            items.close(open, Place::HERE, about);
            paint(
                &mut painter(),
                &Picture::of([48, 36], items),
                Quality::Finished,
            )
        };
        let without = shown(None);
        assert!(shown(Some(0.)) == without, "{within:?}");
        assert!(shown(Some(0.5)) != without, "{within:?}");
    }
}

/// The edges of glass can lie on whole pixels except for what numbers round.
#[test]
fn glass_takes_no_pixel_that_it_only_touches() {
    let shown = |place: Place, within: Shared<Outline>| {
        let mut items = Items::default();
        items.push(Place::HERE, red_box([0., 0.], [21., 13.]));
        let open = items.open();
        let behind = Behind {
            sigma: 2. / place.across[0],
            within: Some(within),
        };
        let about = Group {
            behind: Some(behind),
            ..Group::default()
        };
        items.close(open, place, about);
        paint(
            &mut painter(),
            &Picture::of([40, 26], items),
            Quality::Finished,
        )
    };
    let exact = shown(Place::HERE, rect([8., 4.], [32., 20.]));
    for off in [0., 1e-3, -1e-3] {
        let scaled = Place {
            across: [0.8, 0., off],
            down: [0., 0.8, off],
        };
        let near = shown(scaled, rect([10., 5.], [40., 25.]));
        for (at, (near, exact)) in near.iter().zip(&exact).enumerate() {
            let far = (0..4).map(|part| near[part].abs_diff(exact[part])).max();
            let pixel = [at % 40, at / 40];
            assert!(far <= Some(1), "{off} {pixel:?}: {near:?} {exact:?}");
        }
    }
}

/// Sharp and softened mix as light in the pixels that a shape cuts, as
/// `ncf/spec/filters.md` says. All other edges mix stored colors.
#[test]
fn the_edge_of_glass_mixes_as_light() {
    let size = [40, 26];
    let white = || plain(color(1., 1., 1., 1.));
    let round = Shared::new(Outline::Ellipse(Bounds {
        min: [9.2, 3.1],
        max: [31.7, 24.6],
    }));
    for within in [rect([10.3, 5.6], [29.7, 21.4]), round] {
        // A white line on black that ends in the glass.
        let mut items = Items::default();
        let black = plain(color(0., 0., 0., 1.));
        items.push(Place::HERE, drawing(rect([0., 0.], [40., 26.]), black));
        items.push(Place::HERE, drawing(rect([0., 11.], [22., 15.]), white()));
        let below = Light::of(items.clone(), size, 0);
        let open = items.open();
        let about = Group {
            behind: Some(Behind {
                sigma: 2.5,
                within: Some(within.clone()),
            }),
            ..Group::default()
        };
        items.close(open, Place::HERE, about);

        let mut shape = Items::default();
        shape.push(Place::HERE, drawing(within, white()));
        let shape = Picture::of(size, shape);
        let painted = paint(&mut painter(), &Picture::of(size, items), Quality::Finished);
        let outermost = |[x, y]: [i32; 2]| below.at([x.clamp(0, 39), y.clamp(0, 25)]);
        for (at, bytes) in (0..).zip(painted) {
            let pixel = [at % size[0], at / size[0]];
            let here = pixel.map(f64::from);
            let sharp = below.at(pixel.map(|at| at as i32));
            let soft = softened(outermost, here, 2.5, Place::HERE, [0.; 2]);
            let [least, most] = expected(&shape, Quality::Finished, pixel, ROUND)
                .map(|cover| change(mix(sharp, soft, cover[3]), stored)[0] * 255.);
            let shown = f64::from(bytes[0]);
            assert!(
                shown > least.min(most) - 2.5 && shown < least.max(most) + 2.5,
                "{pixel:?} is {shown} instead of {least:.1} to {most:.1}"
            );
        }
    }
}

/// What effects leave of light, pixel by pixel.
fn affected(before: &Light, effect: &Effect, place: Place, [x, y]: [i32; 2]) -> Shade {
    let pixel = [x, y].map(f64::from);
    let soft = |sigma: f32, by: [f32; 2]| {
        softened(
            |at| before.at(at),
            pixel,
            sigma.into(),
            place,
            by.map(f64::from),
        )
    };
    let image = before.at([x, y]);
    let shade = |shadow: &Shadow| {
        let Color {
            red,
            green,
            blue,
            alpha,
        } = shadow.color;
        let color = [red, green, blue].map(|part| light(part.into()));
        (color, f64::from(alpha))
    };
    match effect {
        Effect::Blur { sigma } => soft(*sigma, [0.; 2]),
        Effect::DropShadow(shadow) => {
            let ([red, green, blue], alpha) = shade(shadow);
            let alpha = alpha * soft(shadow.sigma, shadow.offset)[3];
            let below = [red * alpha, green * alpha, blue * alpha, alpha];
            [0, 1, 2, 3].map(|part| image[part] + below[part] * (1. - image[3]))
        }
        Effect::InnerShadow(shadow) => {
            let (color, alpha) = shade(shadow);
            let much = alpha * (1. - soft(shadow.sigma, shadow.offset)[3]);
            let inside =
                [0, 1, 2].map(|part| (1. - much) * image[part] + much * image[3] * color[part]);
            [inside[0], inside[1], inside[2], image[3]]
        }
        Effect::Look(_) => unreachable!("nobody asks here what a shader does"),
    }
}

#[test]
fn effects_follow_a_turned_group_and_each_other() {
    let size = [40, 32];
    let pale = plain(color(0.9, 0.7, 0.1, 0.5));
    let shapes = vec![
        // Something of it lies outside of the picture.
        (Place::HERE, red_box([-8., 8.], [14., 24.7])),
        (Place::HERE, drawing(rect([10., 20.], [27., 31.]), pale)),
    ];
    let blur = || Effect::Blur { sigma: 1.7 };
    let outer = || Effect::DropShadow(shadow(2., [3.5, -2.25]));
    let inner = || Effect::InnerShadow(shadow(1.4, [-1.25, 2.]));
    let cases = [
        vec![blur()],
        vec![outer()],
        vec![inner()],
        vec![Effect::DropShadow(shadow(0., [4., 0.]))],
        vec![outer(), inner()],
        vec![inner(), blur(), outer()],
    ];
    let contents = grouped(TURNED, Group::default(), shapes.clone());
    let sharp = Light::of(contents, size, 40);
    for list in cases {
        let mut light = sharp.clone();
        for effect in &list {
            let [width, height] = light.size;
            let pixels = (0..width * height).map(|at| {
                let pixel = [at % width, at / width].map(|at| at - light.around);
                affected(&light, effect, TURNED, pixel)
            });
            light.pixels = pixels.collect();
        }
        let items = grouped(TURNED, effects(list.clone()), shapes.clone());
        let picture = Picture::of(size, items);
        let (off, text) = worst(&picture, |pixel| {
            change(light.at(pixel.map(|at| at as i32)), stored)
        });
        // A corner beside a point can count or not.
        assert!(off < 5.5, "{list:?}: {text}");
    }
}

#[test]
fn a_box_shadow_stays_on_its_side_of_the_edge() {
    let ([left, top], [right, bottom]) = ([10.5, 9.25], [27., 22.75]);
    for (sigma, offset) in [(0., [3.25, 2.]), (1.5, [-2.5, 1.25]), (4., [0.; 2])] {
        for inset in [false, true] {
            let [x, y] = offset;
            let shadow = shadow(sigma, offset);
            let caster = rect([left - 1., top - 1.], [right + 1., bottom + 1.]);
            let mut items = Items::default();
            items.push(
                Place::HERE,
                Kind::BoxShadow(BoxShadow {
                    edge: rect([left, top], [right, bottom]),
                    caster: Some((*caster).clone()),
                    shadow,
                    inset,
                }),
            );
            let picture = Picture::of([38, 32], items);
            let (off, text) = worst(&picture, |[across, down]| {
                let line = |[from, to]: [f32; 2], sigma: f32, pixel: f64| {
                    soft_line([from.into(), to.into()], sigma.into(), pixel)
                };
                let inside = line([left, right], 0., across) * line([top, bottom], 0., down);
                let soft = line([left - 1. + x, right + 1. + x], sigma, across)
                    * line([top - 1. + y, bottom + 1. + y], sigma, down);
                let much = if inset {
                    inside * (1. - soft)
                } else {
                    (1. - inside) * soft
                };
                let Color {
                    red,
                    green,
                    blue,
                    alpha,
                } = shadow.color;
                [red, green, blue, 1.].map(|part| f64::from(part * alpha) * much)
            });
            assert!(off < 3.5, "{sigma} {offset:?} {inset}: {text}");
        }
    }
}
