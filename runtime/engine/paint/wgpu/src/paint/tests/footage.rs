//! Frames of a video, which can shrink to a small part of a pixel.
use super::*;
use nothing_picture::{Alpha, Format, Pixels};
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
