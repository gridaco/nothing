//! Frames of a video, which can shrink to a small part of a pixel.
use super::*;
use nothing_picture::{Alpha, Format, Pixels, video_color};
use std::sync::Arc;

#[test]
fn a_video_can_shrink_to_nearly_nothing() {
    let [width, height] = [200, 120];
    let bytes = (0..width * height).flat_map(|at| {
        let [x, y] = [at % width, at / width];
        [x + 50, y * 2, (x / 9 + y / 7) % 2 * 200, 255].map(|part| part as u8)
    });
    let format = Format::Color(Alpha::Opaque);
    let frame = Pixels::new([width, height], format, Arc::new(bytes.collect())).unwrap();
    let mut painter = painter();
    // At the end of a plane that is seen from the side, millions of its pixels
    // lie on one of the picture. A device gives up if it has to read them all.
    for scale in [0.6, 0.21, 0.03, 3e-3, 2e-4, 1e-6] {
        let mut items = Items::default();
        let place = Place {
            across: [scale, 0., 2.3],
            down: [0., scale * 0.8, 1.7],
        };
        items.push(place, Kind::Footage(frame.clone()));
        let picture = Picture::of([12, 8], items);
        let differs = differs(&mut painter, &picture, Quality::Finished, 0.01, 1.5);
        assert_eq!(differs, None, "{scale}");
    }
}

/// A movie stores a color for pixels that nobody can see, too.
#[test]
fn a_color_that_nobody_sees_tints_nothing() {
    let format = Format::Color(Alpha::Straight);
    let red_beside_green = [255, 0, 0, 255, 0, 255, 0, 0];
    let frame = Pixels::new([2, 1], format, Arc::new(red_beside_green.into())).unwrap();
    let place = Place {
        across: [8., 0., 4.],
        down: [0., 8., 4.],
    };
    let mut painter = painter();
    for about in [Group::default(), effects(vec![Effect::Blur { sigma: 2. }])] {
        let mut items = Items::default();
        let open = items.open();
        items.push(place, Kind::Footage(frame.clone()));
        items.close(open, Place::HERE, about);
        let picture = Picture::of([24, 16], items);
        let painted = paint(&mut painter, &picture, Quality::Finished);
        assert!(painted.iter().any(|pixel| (1..255).contains(&pixel[3])));
        for [red, green, blue, alpha] in painted {
            assert_eq!([red, green, blue], [alpha, 0, 0]);
        }
    }
}

/// All of them fit on one frame. Every four pixels of it share how blue and how
/// red they are.
#[test]
fn a_video_has_the_same_colors_with_and_without_a_device() {
    const SIDE: usize = 4096;
    let all = SIDE * SIDE;
    let mut bytes = vec![0; all / 2 * 3];
    for number in 0..all / 4 {
        let [column, row] = [number % (SIDE / 2) * 2, number / (SIDE / 2) * 2];
        for part in 0..4 {
            let bright = number % 64 * 4 + part;
            bytes[(row + part / 2) * SIDE + column + part % 2] = bright as u8;
        }
        bytes[all + number] = (number >> 6) as u8;
        bytes[all / 4 * 5 + number] = (number >> 14) as u8;
    }
    let color = |at: usize| {
        let four = at / SIDE / 2 * (SIDE / 2) + at % SIDE / 2;
        let [r, g, b] = video_color([at, all + four, all / 4 * 5 + four].map(|at| bytes[at]));
        [r, g, b, 255]
    };
    let frame = Pixels::new([SIDE as u32; 2], Format::Video, Arc::new(bytes.clone())).unwrap();
    let shown = super::bytes(&painter().develop(&frame));
    let wrong = (0..all).find(|&at| shown[at] != color(at));
    assert_eq!(wrong.map(|at| (at, shown[at], color(at))), None);
}

/// The rules know a video by its pixels, too.
#[test]
fn a_video_shows_like_an_image_with_its_colors() {
    let size = [6; 2];
    let bytes: Vec<u8> = (0..54).map(|at| (at * 89 + 40) as u8).collect();
    let frame = Pixels::new(size, Format::Video, Arc::new(bytes)).unwrap();
    let place = Place {
        across: [2.3, 0.4, 1.7],
        down: [-0.3, 1.9, 2.2],
    };
    let mut items = Items::default();
    items.push(place, Kind::Footage(frame));
    let picture = Picture::of([18, 14], items);
    let differs = differs(&mut painter(), &picture, Quality::Finished, 0.01, 1.5);
    assert_eq!(differs, None);
}
