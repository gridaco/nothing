//! What stays on the device while a picture is painted, and between pictures.
use super::*;

const SIZE: [u32; 2] = [300, 200];

/// How many bytes the textures take that a picture was painted with.
fn takes(items: Items) -> u64 {
    let mut painter = painter();
    paint(&mut painter, &Picture::of(SIZE, items), Quality::Finished);
    painter.pool.bytes()
}

/// A box that lets something through, a little beside the one before.
fn pane(items: &mut Items, number: usize) {
    let by = (number % 3) as f32 / 4.;
    let ink = plain(color(0.2, 0.6, 0.9, 0.3));
    let edge = rect([10. + by, 20.], [250. + by, 180.]);
    items.push(Place::HERE, drawing(edge, ink));
}

/// An image is read once. What it was painted on can hold the next one then.
#[test]
fn a_hundred_images_in_each_other_take_no_more_than_three() {
    let nested = |count| {
        let mut items = Items::default();
        let mut open = Vec::new();
        for number in 0..count {
            open.push(items.open());
            pane(&mut items, number);
        }
        for open in open.into_iter().rev() {
            let about = Group {
                merged: Some(Merged::new(Blend::Normal)),
                opacity: 0.9,
                ..Group::default()
            };
            items.close(open, Place::HERE, about);
        }
        takes(items)
    };
    assert_eq!(nested(100), nested(3));
}

/// The same with images that are finished before others soften them. Each is a
/// little larger than the one around it, so a few sizes come together.
#[test]
fn four_times_as_many_blurs_in_each_other_take_twice_as_much_at_most() {
    let blurred = |count, number| {
        let mut items = Items::default();
        let open: Vec<_> = (0..count).map(|_| items.open()).collect();
        pane(&mut items, number);
        for open in open.into_iter().rev() {
            let blur = effects(vec![Effect::Blur { sigma: 0.1 }]);
            items.close(open, Place::HERE, blur);
        }
        takes(items)
    };
    // The edges of this pane run through pixels, those of the other don't. Then
    // nothing has to be painted more than once, and that takes less.
    let (smooth, whole) = (1, 0);
    assert!(blurred(16, smooth) <= blurred(4, smooth) * 2);
    assert!(blurred(16, whole) < blurred(4, smooth));
}

/// A picture that is a little larger leaves textures that would nearly fit.
#[test]
fn a_picture_does_not_show_what_was_painted_before_it() {
    let picture = |size| {
        let mut items = Items::default();
        let open = items.open();
        for number in 0..300 {
            let (sine, cosine) = (f64::from(number) * 2.4).sin_cos();
            let place = Place {
                across: [cosine, -sine, 20. + f64::from(number * 7 % 260)],
                down: [sine, cosine, 15. + f64::from(number * 11 % 170)],
            };
            let ink = plain(color(0.9, (number % 10) as f32 / 10., 0.1, 0.8));
            items.push(place, drawing(rect([-40., 0.], [40., 1.7]), ink));
        }
        let blur = effects(vec![Effect::Blur { sigma: 2.3 }]);
        items.close(open, Place::HERE, blur);
        Picture::of(size, items)
    };
    let [small, large] = [[290, 190], [315, 205]].map(picture);
    let mut one = painter();
    paint(&mut one, &large, Quality::Draft);
    let after = paint(&mut one, &small, Quality::Draft);
    assert!(after == paint(&mut painter(), &small, Quality::Draft));
}
