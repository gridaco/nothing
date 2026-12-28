//! What only a wide blur reads is painted in fewer passes. Nothing of that may
//! show.
use super::{marks, random::Random, space, *};
use nothing_picture::{Behind, Mark, Overlap, Tone};

const SIZE: [u32; 2] = [52, 40];

/// A picture and what lies around it, as light.
struct Sharp {
    around: i32,
    size: [i32; 2],
    pixels: Vec<Shade>,
}

impl Sharp {
    fn new(items: &Items, around: u32) -> Self {
        let size = SIZE.map(|side| side + 2 * around);
        let mut scene = Picture::of(size, Items::default()).scene;
        let view = Place {
            across: [1., 0., around.into()],
            down: [0., 1., around.into()],
        };
        let items = items.clone();
        scene.content = Content::Flat { view, items };
        let picture = Picture {
            size,
            scale: [1.; 2],
            scene,
        };
        let painted = paint(&mut painter(), &picture, Quality::Exact);
        let painted = painted.into_iter();
        let pixels = painted.map(|bytes| change(bytes.map(|part| f64::from(part) / 255.), light));
        Self {
            around: around as i32,
            size: size.map(|side| side as i32),
            pixels: pixels.collect(),
        }
    }

    /// Add up a Gaussian around each pixel of the picture. The outermost colors
    /// go on.
    fn softened(&self, sigma: f64) -> Vec<Shade> {
        let reach = (4. * sigma).ceil() as i32;
        let shares: Vec<_> = (-reach..=reach)
            .map(|at| (-f64::from(at * at) / (2. * sigma * sigma)).exp())
            .collect();
        let all: f64 = shares.iter().sum();
        let [width, height] = self.size;
        let line = |pixel: &dyn Fn(i32) -> Shade, middle: i32| {
            let mut sum = [0.; 4];
            for (at, share) in (middle - reach..).zip(&shares) {
                for (sum, part) in sum.iter_mut().zip(pixel(at)) {
                    *sum += part * share / all;
                }
            }
            sum
        };
        let across: Vec<_> = (0..width * height)
            .map(|at| {
                let row = &self.pixels[(at / width * width) as usize..][..width as usize];
                line(&|x| row[x.clamp(0, width - 1) as usize], at % width)
            })
            .collect();
        let [wide, high] = SIZE.map(|side| side as i32);
        let pixels = (0..wide * high).map(|at| {
            let (x, y) = (at % wide + self.around, at / wide + self.around);
            let column = |y: i32| across[(y.clamp(0, height - 1) * width + x) as usize];
            change(line(&column, y), stored)
        });
        pixels.collect()
    }
}

/// Look for the pixel that is farthest off, in 255ths.
fn off(items: Items, expected: &[Shade], quality: Quality) -> f64 {
    let painted = paint(&mut painter(), &Picture::of(SIZE, items), quality);
    let off = painted.iter().zip(expected).map(|(bytes, shade)| {
        let off = (0..4).map(|part| (f64::from(bytes[part]) - shade[part] * 255.).abs());
        off.fold(0., f64::max)
    });
    off.fold(0., f64::max)
}

/// Things that are softened as a group, which goes on around the picture.
fn blurred(items: &Items, sigma: f32) -> Items {
    let mut all = Items::default();
    let open = all.open();
    add(&mut all, items);
    all.close(open, Place::HERE, effects(vec![Effect::Blur { sigma }]));
    all
}

/// Things that are softened by glass over the whole picture.
fn behind_glass(items: &Items, sigma: f32) -> Items {
    let mut all = Items::default();
    add(&mut all, items);
    let open = all.open();
    let within = None;
    let about = Group {
        behind: Some(Behind { sigma, within }),
        ..Group::default()
    };
    all.close(open, Place::HERE, about);
    all
}

/// Add things as one that also show around the picture.
fn add(all: &mut Items, items: &Items) {
    let by = |far| Place {
        across: [1., 0., far],
        down: [0., 1., far],
    };
    let mut scene = Picture::of([1000; 2], Items::default()).scene;
    let items = items.clone();
    let view = by(400.);
    scene.content = Content::Flat { view, items };
    all.push(by(-400.), Kind::Scene(Shared::new(scene)));
}

#[test]
fn a_wide_blur_shows_all_that_it_softens() {
    for (name, items) in contents() {
        for sigma in [9., 21.] {
            let blur = Sharp::new(&items, (3. * sigma + 2.) as u32).softened(sigma.into());
            let glass = Sharp::new(&items, 0).softened(sigma.into());
            for (quality, most) in [(Quality::Draft, 3.5), (Quality::Finished, 2.)] {
                for (painted, expected) in [
                    (blurred(&items, sigma), &blur),
                    (behind_glass(&items, sigma), &glass),
                ] {
                    let off = off(painted, expected, quality);
                    assert!(off < most, "{name} by {sigma} in {quality:?}: {off}");
                }
            }
        }
    }
}

/// Within a pixel stored colors mix, and only then light is softened. Thin lines
/// would shine more otherwise.
#[test]
fn lines_shine_as_much_however_wide_a_blur_is() {
    for [ground, ink] in [[0., 1.], [1., 0.], [0.15, 0.95]] {
        for [width, step] in [[0.35, 7.3], [1.3, 5.1], [1., 4.]] {
            let gray = |bright| plain(color(bright, bright, bright, 1.));
            let mut items = Items::default();
            let all = rect([-200.; 2], [300.; 2]);
            items.push(Place::HERE, drawing(all, gray(ground)));
            for at in -40..60 {
                let left = at as f32 * step;
                let line = rect([left, -200.], [left + width, 300.]);
                items.push(Place::HERE, drawing(line, gray(ink)));
            }
            for sigma in [5., 9., 21.] {
                let sharp = Sharp::new(&items, (3. * sigma + 2.) as u32);
                let expected = sharp.softened(f64::from(sigma));
                let off = off(blurred(&items, sigma), &expected, Quality::Finished);
                assert!(off < 2.5, "{ink} on {ground}, {width} wide: {off}");
            }
        }
    }
}

/// Something that would take too much room is painted on an image with fewer
/// pixels, and looks the same.
#[test]
fn a_smaller_image_shows_the_same() {
    let close = Place {
        across: [12., 0., -280.],
        down: [0., 12., -220.],
    };
    for (name, items) in contents() {
        let mut large = Items::default();
        let open = large.open();
        add(&mut large, &items);
        large.close(open, close, Group::default());
        let picture = Picture::of(SIZE, blurred(&large, 300.));
        // A blur by so much reads almost four million pixels.
        let [whole, smaller] = [ROOM, 2_000_000].map(|room| {
            let painted = squeezed(&mut painter(), &picture, Quality::Finished, room);
            bytes(&painted.unwrap())
        });
        let off = whole.iter().zip(&smaller).map(|(a, b)| {
            let off = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
            off.max().unwrap_or(0)
        });
        let off = off.max();
        assert!(off <= Some(1), "{name}: {off:?}");
    }
}

/// What to soften, each with a name.
fn contents() -> Vec<(String, Items)> {
    let one = |place: Place, kind: Kind| {
        let mut items = Items::default();
        items.push(place, kind);
        items
    };
    let grain = |size: [u32; 2]| {
        let bytes = (0..size[0] * size[1] * 4).map(|at| (at * 97 + at / 11 * 41 + 20) as u8);
        let format = Format::Color(Alpha::Straight);
        Pixels::new(size, format, Arc::new(bytes.collect())).unwrap()
    };
    let turned = Place {
        across: [0.93, -0.31, 4.3],
        down: [0.31, 0.93, -7.7],
    };
    let ink = |fill| {
        let blend = Blend::Normal;
        vec![Ink { fill, blend }]
    };
    let mut all: Vec<(String, Items)> = Vec::new();

    let mut lines = Items::default();
    for at in 0..7 {
        let left = at as f32 * 7.3;
        let line = rect([left, -20.], [left + 0.35, 60.]);
        lines.push(turned, drawing(line, plain(color(0.9, 0.3, 0.1, 1.))));
    }
    all.push(("thin lines".into(), lines));

    let pixels = grain([61, 47]);
    let place = Place {
        across: [0.8, 0., 1.3],
        down: [0., 0.9, 2.1],
    };
    let image = ink(Fill::Image(nothing_picture::ImagePaint::new(pixels, place)));
    let shape = || rect([-8., 3.], [44., 36.]);
    all.push(("image".into(), one(turned, drawing(shape(), image))));

    let stops = [0., 0.05, 0.1, 0.15, 0.9, 1.].iter().enumerate();
    let stops = stops.map(|(at, &place)| Stop {
        at: place,
        color: color((at % 2) as f32, 0.4, 1. - at as f32 / 5., 1.),
    });
    let gradient = ink(Fill::Gradient(
        Gradient::new(
            Ramp::Linear {
                from: [0., 0.],
                to: [40., 9.],
            },
            stops.collect(),
        )
        .unwrap(),
    ));
    all.push(("gradient".into(), one(turned, drawing(shape(), gradient))));

    let bytes = (0..90 * 70 * 4).map(|at| (at * 29 + at / 360 * 5) as u8);
    let format = Format::Color(Alpha::Opaque);
    let frame = Pixels::new([90, 70], format, Arc::new(bytes.collect())).unwrap();
    let small = Place {
        across: [0.41, 0., 3.2],
        down: [0., 0.37, 3.7],
    };
    all.push(("footage".into(), one(small, Kind::Footage(frame))));

    let artwork = marks::artwork([60, 31]);
    let ends = [[-3., 20.], [47., 27.]];
    let ribbon = marks::strip(&artwork, ends, 19., [true; 2]);
    let copies = (0..9).map(|at| Place {
        across: [0.5, 0.2, f64::from(at) * 6. - 9.],
        down: [-0.2, 0.4, f64::from(at) * 2.7 + 2.],
    });
    let scattered = Tone::Scattered {
        artwork: marks::artwork([30, 24]),
        copies: Shared::new(copies.collect()),
        overlap: Overlap::Accumulate,
    };
    for (name, tone) in [("strip", Tone::Bent(vec![ribbon])), ("copies", scattered)] {
        let mark = Mark {
            footprint: rect([-30.; 2], [90.; 2]),
            tone,
        };
        let shape = Shape::Mark(mark);
        let inks = plain(color(0.1, 0.2, 0.5, 1.));
        let mark = Kind::Drawing(Drawing { shape, inks });
        all.push((name.into(), one(Place::HERE, mark)));
    }

    let mut glass = one(
        Place::HERE,
        drawing(shape(), plain(color(0.9, 0.8, 0.2, 1.))),
    );
    glass.push(turned, drawing(shape(), plain(color(0.1, 0.2, 0.6, 0.8))));
    let open = glass.open();
    let about = Group {
        behind: Some(Behind {
            sigma: 5.,
            within: Some(rect([10., 8.], [33., 30.5])),
        }),
        ..Group::default()
    };
    glass.close(open, Place::HERE, about);
    all.push(("glass".into(), glass));

    let floor = vec![(space::turned([4., 26., 0.], 10., 65.), space::dark())];
    let space = space::view(space::lens(), floor).picture().scene;
    all.push((
        "floor".into(),
        one(Place::HERE, Kind::Scene(Shared::new(space))),
    ));

    for seed in [42, 44, 45, 46] {
        let tree = Random(seed).picture(true).scene();
        let large = Place {
            across: [1.7, 0.2, 3.],
            down: [-0.1, 1.6, 5.],
        };
        let tree = one(large, Kind::Scene(Shared::new(tree)));
        all.push((format!("random {seed}"), tree));
    }
    all
}
