//! Frames of a video. One that grows is read evenly between its pixels, like
//! any image. Where one shrinks, each pixel shows the average of all that fall
//! together on it, so nothing flickers when it moves.
use crate::{
    pixels::{Block, ToPixels},
    works::{About, From, Tool, Work, Works},
};
use nothing_picture::Pixels;

/// How many pixels of a frame fall together on one of the picture, across and
/// down the frame. Turned pixels count as if they stood upright on it.
fn together(back: &ToPixels) -> [f64; 2] {
    [back.across, back.down].map(|[x, y, _]| x.hypot(y).max(1.))
}

/// Whether several pixels of a frame fall together on one of the picture.
pub(crate) fn shrinks(place: &ToPixels) -> bool {
    (place.back()).is_some_and(|back| together(&back) != [1.; 2])
}

/// Average a frame, whose pixels were uploaded as `from`.
pub(crate) fn shrink(
    works: &mut Works,
    from: usize,
    pixels: &Pixels,
    place: &ToPixels,
    shown: Block,
) -> From {
    let place = place.moved(shown.min.map(|min| -f64::from(min)));
    let mut about = About::default();
    if let Some(back) = place.back() {
        let numbers = [back.columns().as_flattened(), &together(&back)].concat();
        for (about, number) in about.iter_mut().zip(numbers) {
            *about = (number as f32).to_bits();
        }
        about[8..10].copy_from_slice(&pixels.size());
    }
    works.add(Work {
        tool: Tool::Shrink,
        size: shown.size,
        from: From::Pixels(from),
        other: None,
        about,
    })
}
