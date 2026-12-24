//! Things in each other, far more often than anybody draws them.
use super::*;
use nothing_picture::{Behind, BoxShadow};

const SIZE: [u32; 2] = [22, 14];

/// Masks are counted in a few bits, so an image has to begin somewhere. A box
/// shadow takes one more, to stay out of its box.
#[test]
fn hundreds_of_masks_can_cut_each_other() {
    let mut items = Items::default();
    let count = 300;
    let mut open = Vec::new();
    for number in 0..count {
        open.push(items.open());
        let [x, y] = [number % 11, number % 7].map(|at| at as f32 * 1.7);
        let box_shadow = Kind::BoxShadow(BoxShadow {
            edge: rect([x, y], [x + 3.3, y + 2.6]),
            caster: None,
            shadow: Shadow {
                sigma: 0.,
                offset: [1.2, 0.9],
                color: color(0.2, 0.9, number as f32 / 300., 0.7),
            },
            inset: number % 2 == 0,
        });
        items.push(Place::HERE, box_shadow);
    }
    let red = plain(color(0.9, 0.2, 0.1, 0.5));
    items.push(Place::HERE, drawing(rect([-9.; 2], [50.; 2]), red));
    for (number, open) in open.into_iter().enumerate().rev() {
        // All around the middle, so each of them cuts something.
        let (sine, cosine) = (number as f32 * 2.4).sin_cos();
        let place = Place {
            across: [cosine, -sine, 11.],
            down: [sine, cosine, 7.],
        };
        let away = 5. + (number % 7) as f32 * 0.37;
        let mask = Mask::Outline {
            place,
            outline: rect([-40., -40.], [away, 40.]),
        };
        let about = Group {
            mask: Some(mask),
            ..Group::default()
        };
        items.close(open, Place::HERE, about);
    }
    let picture = Picture::of(SIZE, items);
    let differs = differs(&mut painter(), &picture, Quality::Draft, STRAIGHT, 4.);
    assert_eq!(differs, None);
}

/// Each group moves what stands in it a little.
fn moved(count: usize, about: impl Fn(usize) -> Group) -> Vec<[u8; 4]> {
    let mut items = Items::default();
    let open: Vec<_> = (0..count).map(|_| items.open()).collect();
    let blue = plain(color(0.1, 0.3, 0.9, 1.));
    items.push(Place::HERE, drawing(rect([2., 3.], [9., 12.]), blue));
    let by = 1. / 1024.;
    let place = Place {
        across: [1., 0., by],
        down: [0., 1., by / 2.],
    };
    for (number, open) in open.into_iter().enumerate().rev() {
        items.close(open, place, about(number));
    }
    paint(&mut painter(), &Picture::of(SIZE, items), Quality::Draft)
}

/// The box has moved so far, and only a part of it is left.
fn check(painted: &[[u8; 4]], by: f64, left: f64, allowed: f64) {
    for (at, painted) in (0..).zip(painted) {
        let pixel = [at % SIZE[0], at / SIZE[0]].map(f64::from);
        let line = |[from, to]: [f64; 2], at: f64| (to.min(at + 1.) - from.max(at)).clamp(0., 1.);
        let across = line([2. + by, 9. + by], pixel[0]);
        let down = line([3. + by / 2., 12. + by / 2.], pixel[1]);
        let expected = [0.1, 0.3, 0.9, 1.].map(|part| part * across * down * left * 255.);
        let off = (0..4).map(|part| (f64::from(painted[part]) - expected[part]).abs());
        let off = off.fold(0., f64::max);
        assert!(off <= allowed, "{pixel:?}: {painted:?}, not {expected:.1?}");
    }
}

#[test]
fn thousands_of_groups_can_stand_in_each_other() {
    check(&moved(8192, |_| Group::default()), 8., 1., 0.6);
}

/// A group that holds nothing but another one needs no image of its own.
#[test]
fn hundreds_of_groups_can_fade_each_other() {
    let faded = |_| Group {
        merged: Some(Merged::new(Blend::Normal)),
        opacity: 0.997,
        ..Group::default()
    };
    let left = 0.997_f64.powi(512);
    check(&moved(512, faded), 0.5, left, 1.5);
    // Glass over nothing changes nothing, but it has to look.
    let glass = |_| Group {
        behind: Some(Behind {
            sigma: 1.,
            within: None,
        }),
        ..effects(vec![Effect::Blur { sigma: 0. }])
    };
    check(&moved(128, glass), 0.125, 1., 8.);
}

/// Every group needs an image here, and each one waits for the one inside.
#[test]
fn hundreds_of_images_can_stand_in_each_other() {
    let mut items = Items::default();
    let mut open = Vec::new();
    for number in 0..300 {
        open.push(items.open());
        let part = number as f32 / 300.;
        let ink = plain(color(part, 1. - part, 0.5, 0.2));
        let edge = rect([1.3 + part, 2.6 - part], [17.4, 11.2]);
        items.push(Place::HERE, drawing(edge, ink));
    }
    for open in open.into_iter().rev() {
        let about = Group {
            merged: Some(Merged::new(Blend::Normal)),
            opacity: 0.9,
            ..Group::default()
        };
        items.close(open, Place::HERE, about);
    }
    let picture = Picture::of(SIZE, items);
    // Each image is rounded, and the next one shows a tenth less of that.
    let differs = differs(&mut painter(), &picture, Quality::Draft, STRAIGHT, 5.);
    assert_eq!(differs, None);
}

/// Only the part of such a line that can be seen is cut. It has to look like
/// its dots one by one.
#[test]
fn a_long_dotted_line_can_leave_the_picture() {
    let dot = |number: usize| {
        let [x, y] = [
            number as f32 * 2.9 - 1000.,
            7. + (number as f32 * 0.4).sin() * 5.,
        ];
        let mut points = vec![[x + 1., y]];
        for [across, down] in [[1., 1.], [-1., 1.], [-1., -1.], [1., -1.]] {
            points.push([x + across, y + down]);
            // The next one lies a quarter of the way around.
            let [across, down] = [(across - down) / 2., (across + down) / 2.];
            points.push([x + across, y + down]);
        }
        points
    };
    let shown = |parts: Vec<Vec<[f32; 2]>>| {
        let mut items = Items::default();
        for part in parts {
            let dots = part.len() / 9;
            let verbs = [&[Verb::Move][..], &[Verb::Conic; 4], &[Verb::Close]].concat();
            let weights = vec![0.5_f32.sqrt(); dots * 4];
            let trace = Trace::new(verbs.repeat(dots), part, weights, Rule::NonZero).unwrap();
            let red = plain(color(0.9, 0.2, 0.1, 1.));
            items.push(
                Place::HERE,
                drawing(Shared::new(Outline::Trace(trace)), red),
            );
        }
        paint(&mut painter(), &Picture::of(SIZE, items), Quality::Finished)
    };
    let dots: Vec<_> = (0..700).map(dot).collect();
    let line = dots.concat();
    assert!(line.len() > 4096);
    let (line, dots) = (shown(vec![line]), shown(dots));
    assert!(line.iter().filter(|pixel| pixel[3] > 0).count() > 30);
    for (at, (line, dots)) in line.iter().zip(&dots).enumerate() {
        let off = (0..4).map(|part| line[part].abs_diff(dots[part]));
        assert!(off.max() <= Some(5), "{at}: {line:?}, {dots:?}");
    }
}
