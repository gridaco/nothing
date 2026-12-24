//! A flat color stays exactly what it is, whatever the picture goes through.
use super::*;
use nothing_picture::{Behind, Lens, Plane, Pose, Space};

/// All colors that a byte can hold, one in each cell of a board.
fn board(items: &mut Items, cell: u32) {
    let part = |number: u32| (number % 256) as f32 / 255.;
    for number in 0..256 {
        let [x, y] = [number % 16, number / 16].map(|at| (at * cell) as f32);
        let paint = color(part(number), part(255 - number), part(number * 7), 1.);
        let outline = rect([x, y], [x + cell as f32, y + cell as f32]);
        items.push(Place::HERE, drawing(outline, plain(paint)));
    }
}

/// Compare the middle of each cell.
fn check(name: &str, cell: u32, quality: Quality, content: Content) {
    let size = [16 * cell; 2];
    let mut picture = Picture::of(size, Items::default());
    picture.scene.content = content;
    let pixels = paint(&mut painter(), &picture, quality);
    let wrong: Vec<_> = (0..256_u32)
        .filter_map(|number| {
            let [x, y] = [number % 16, number / 16].map(|at| at * cell + cell / 2);
            let shown = pixels[(y * size[0] + x) as usize];
            let [red, green, blue] = [number, 255 - number, number * 7 % 256];
            let right = [red as u8, green as u8, blue as u8, 255];
            (shown != right).then(|| format!("{right:?} is {shown:?}"))
        })
        .collect();
    assert!(
        wrong.is_empty(),
        "{name}: {} {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(9)]
    );
}

fn flat(items: Items) -> Content {
    Content::Flat {
        view: Place::HERE,
        items,
    }
}

#[test]
fn flat_colors_stay_in_pictures_of_every_size() {
    for (cell, quality) in [
        (4, Quality::Draft),
        (60, Quality::Finished),
        (110, Quality::Finished),
        (180, Quality::Draft),
        (180, Quality::Finished),
    ] {
        let mut items = Items::default();
        board(&mut items, cell);
        check(&format!("{cell}"), cell, quality, flat(items));
    }
}

#[test]
fn flat_colors_stay_behind_glass_and_in_a_blur() {
    for (cell, sigma) in [(40, 2.), (120, 9.), (180, 17.)] {
        let mut items = Items::default();
        board(&mut items, cell);
        let open = items.open();
        let behind = Behind {
            sigma,
            within: None,
        };
        let about = Group {
            behind: Some(behind),
            ..Group::default()
        };
        items.close(open, Place::HERE, about);
        let name = format!("behind glass of {sigma}");
        check(&name, cell, Quality::Finished, flat(items));

        let mut items = Items::default();
        let open = items.open();
        board(&mut items, cell);
        items.close(open, Place::HERE, effects(vec![Effect::Blur { sigma }]));
        let name = format!("in a blur of {sigma}");
        check(&name, cell, Quality::Finished, flat(items));
    }
}

#[test]
fn flat_colors_stay_on_planes() {
    let cell = 40;
    let middle = f64::from(8 * cell);
    for (radius, ahead) in [(0., 200.), (0., 170.), (4., 200.), (4., 170.)] {
        // The plane fills the picture, and is in focus at 200.
        let scale = ahead / 200.;
        let corner = middle - middle * scale;
        let plane = Plane {
            pose: Pose::at([corner, corner, 200. - ahead]),
            items: {
                let mut scaled = Items::default();
                let group = scaled.open();
                board(&mut scaled, cell);
                let place = Place {
                    across: [scale as f32, 0., 0.],
                    down: [0., scale as f32, 0.],
                };
                scaled.close(group, place, Group::default());
                scaled
            },
        };
        let lens = Lens {
            pose: Pose::at([middle, middle, 200.]),
            projection: 200.,
            radius,
            focus: 200.,
            near: 1.,
            far: 10_000.,
        };
        let space = Space {
            lens,
            planes: vec![plane],
        };
        let name = format!("through a lens of {radius} from {ahead}");
        check(&name, cell, Quality::Finished, Content::Space(space));
    }
}

/// A group that shows only in part starts with what is below it. Where nothing
/// of it stands, that has to stay as it is, whatever it is mixed with.
#[test]
fn a_faded_group_changes_nothing_beside_itself() {
    let size = [64_u32; 2];
    let cells = |see_through: bool, group: Option<(f32, Option<f32>)>| {
        let mut items = Items::default();
        for number in 0..256_u32 {
            let [x, y] = [number % 16, number / 16].map(|at| (at * 4) as f32);
            let part = number as f32 / 255.;
            let paint = if see_through {
                color(0.7, 0.2, 1., part)
            } else {
                color(part, 1. - part, part * 7. % 1., 1.)
            };
            items.push(
                Place::HERE,
                drawing(rect([x, y], [x + 4., y + 4.]), plain(paint)),
            );
        }
        if let Some((opacity, masked)) = group {
            let open = items.open();
            for corner in [[0.; 2], [0.; 2], [63.; 2]] {
                let mut inks = plain(color(0.4, 0.5, 0.6, 0.8));
                inks[0].blend = Blend::Screen;
                let shape = rect(corner, corner.map(|at| at + 1.));
                items.push(Place::HERE, drawing(shape, inks));
            }
            let about = Group {
                opacity,
                ..Group::default()
            };
            if let Some(alpha) = masked {
                let mut mask = Items::default();
                let everywhere = rect([0.; 2], [64.; 2]);
                let paint = plain(color(1., 1., 1., alpha));
                mask.push(Place::HERE, drawing(everywhere, paint));
                items.close_masked(open, Place::HERE, about, mask, Reading::Alpha);
            } else {
                items.close(open, Place::HERE, about);
            }
        }
        paint(&mut painter(), &Picture::of(size, items), Quality::Finished)
    };
    let off = |before: &[u8; 4], after: &[u8; 4]| {
        let off = (0..4).map(|part| before[part].abs_diff(after[part]));
        f64::from(off.max().unwrap_or_default())
    };
    for see_through in [false, true] {
        let before = cells(see_through, None);
        for opacity in [0.5, 0.25, 0.75, 0.1] {
            for masked in [None, Some(1.), Some(0.5), Some(0.3)] {
                let after = cells(see_through, Some((opacity, masked)));
                let changed = (before.iter().zip(&after).enumerate()).filter(|(at, pixels)| {
                    !matches!(at, 0 | 4095) && off(pixels.0, pixels.1) > coarse()
                });
                let changed: Vec<_> = changed.collect();
                assert!(
                    changed.is_empty(),
                    "{see_through} {opacity} {masked:?}: {} like {:?}",
                    changed.len(),
                    changed[0]
                );
            }
        }
    }
}
