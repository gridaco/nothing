//! A flat color stays exactly what it is, whatever the picture goes through.
use super::*;
use nothing_picture::{Behind, Lens, Plane, Pose, Sheet, Space};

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
            sheet: Sheet {
                origin: [0.; 2],
                pixels_per_unit: 1.,
                size: [1; 2],
            },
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
