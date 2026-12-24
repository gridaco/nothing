//! What stays on the device while a picture is painted, and between pictures.
use super::*;
use crate::{
    pool::{Kind as Texture, Pool, STILL},
    textures::Textures,
};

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
    let blurred = |count| {
        let mut items = Items::default();
        let open: Vec<_> = (0..count).map(|_| items.open()).collect();
        pane(&mut items, 0);
        for open in open.into_iter().rev() {
            let blur = effects(vec![Effect::Blur { sigma: 0.1 }]);
            items.close(open, Place::HERE, blur);
        }
        takes(items)
    };
    assert!(blurred(16) <= blurred(4) * 2);
}

/// A picture that is a little larger leaves textures that would nearly fit.
#[test]
fn a_picture_does_not_show_what_was_painted_before_it() {
    let picture = |size| {
        let mut items = Items::default();
        let open = items.open();
        for number in 0..300 {
            let (sine, cosine) = (number as f32 * 2.4).sin_cos();
            let place = Place {
                across: [cosine, -sine, 20. + (number * 7 % 260) as f32],
                down: [sine, cosine, 15. + (number * 11 % 170) as f32],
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

fn still(painter: &Painter, pool: &mut Pool, size: [u32; 2]) -> Arc<crate::pool::Finished> {
    let layouts = &painter.tools.brushes.layouts;
    pool.still(layouts, &painter.textures, Texture::plain(STILL), size)
}

#[test]
fn a_texture_waits_a_while_for_its_next_use() {
    let painter = painter();
    let mut pool = Pool::new(&painter.device);
    let first = still(&painter, &mut pool, [70, 50]);
    // Somebody holds it, so the next one is another.
    let second = still(&painter, &mut pool, [70, 50]);
    assert!(!Arc::ptr_eq(&first, &second));
    let kept = Arc::downgrade(&first);
    drop((first, second));
    for _ in 0..40 {
        // Almost as large is the same size.
        let again = still(&painter, &mut pool, [66, 60]);
        assert!(Arc::ptr_eq(&again, &kept.upgrade().unwrap()));
        drop(again);
        pool.rest();
    }
    // The other one was never needed again.
    assert_eq!(pool.bytes(), 96 * 64 * 8);
    for _ in 0..40 {
        pool.rest();
    }
    assert_eq!(pool.bytes(), 0);
}

#[test]
fn what_waits_the_longest_goes_when_there_is_no_room() {
    let painter = painter();
    let mut pool = Pool::with_room(&painter.device, 10 * 64 * 64 * 8);
    let size = |number: u32| [64, 64 * (number % 5 + 1)];
    for number in 0..5 {
        still(&painter, &mut pool, size(number));
        pool.rest();
        assert!(pool.bytes() <= 10 * 64 * 64 * 8);
    }
    // The first ones went when the last one needed their room.
    let bytes = |numbers: &[u64]| numbers.iter().sum::<u64>() * 64 * 64 * 8;
    assert_eq!(pool.bytes(), bytes(&[4, 5]));
    // What one window needs is there for the next one, however much it is.
    let window =
        |pool: &mut Pool| [0, 1, 2, 3, 4].map(|number| still(&painter, pool, size(number)));
    let held = window(&mut pool);
    let kept = held.each_ref().map(Arc::downgrade);
    drop(held);
    pool.rest();
    assert_eq!(pool.bytes(), bytes(&[1, 2, 3, 4, 5]));
    let again = window(&mut pool);
    for (kept, again) in kept.iter().zip(&again) {
        assert!(Arc::ptr_eq(&kept.upgrade().unwrap(), again));
    }
}

/// A film with many large images could take more memory than there is.
#[test]
fn uploads_that_wait_the_longest_go_when_there_is_no_room() {
    let painter = painter();
    let layouts = &painter.tools.brushes.layouts;
    let mut textures = Textures::with_room(&painter.device, &painter.queue, 3 * 16);
    let image = |color| {
        let bytes = Arc::new(vec![color; 16]);
        Pixels::new([2; 2], Format::Color(Alpha::Opaque), bytes).unwrap()
    };
    let images: Vec<_> = (0..4).map(image).collect();
    // The uploads of a picture that shows some of the images.
    let mut show = |some: &[usize]| {
        let some: Vec<_> = (some.iter().map(|&number| textures.want(&images[number]))).collect();
        textures.finish(layouts);
        let uploads = some.iter().map(|&number| textures.pixels(number).clone());
        let uploads: Vec<_> = uploads.collect();
        textures.sweep();
        uploads
    };
    let [first, second, third] = [0, 1, 2].map(|number| show(&[number]));
    assert_eq!(show(&[0]), first);
    // Now the second one waits the longest, and there is no room for a fourth.
    show(&[3]);
    assert_eq!([show(&[2]), show(&[0])], [third, first]);
    assert_ne!(show(&[1]), second);
    // A picture gets all that it shows, and the next one finds it there.
    let all = show(&[0, 1, 2, 3]);
    assert_eq!(show(&[0, 1, 2, 3]), all);
    assert_eq!(textures.bytes(), 4 * 16);
}
