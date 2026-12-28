//! A different set of neighbors must not change any texel.
use super::*;
use crate::testing::cost;
use nothing_picture::{Edge, ImagePaint, ImageSource, Sampling, Spread};

fn grid(n: u32, blend: Blend) -> Picture {
    let [w, h] = [15 + n % 5, 17 + n % 7];
    let mut items = Items::default();
    let whole = rect([0; 2], [w, h]);
    let red = (n % 11) as f32 / 11.;
    items.push(
        Place::HERE,
        drawing(rect([0, 1], [w, h - 1]), plain(color(red, 0.1, 0.7, 0.5))),
    );
    let mut ramp = Gradient::new(
        Ramp::Linear {
            from: [0.2, 0.4],
            to: [6.25, 3.75],
        },
        vec![
            Stop {
                at: 0.,
                color: color(0.8, red, 0.5, 0.6),
            },
            Stop {
                at: 1.,
                color: color(0.6, 0.7, 0.2, 1.),
            },
        ],
    )
    .unwrap();
    ramp.spread = Spread::Repeat;
    let group = items.open();
    items.push(
        Place::HERE,
        drawing(
            whole,
            vec![Ink {
                fill: Fill::Gradient(ramp),
                blend: Blend::Normal,
            }],
        ),
    );
    let bounds = Bounds::of([w, h].map(f64::from));
    let mask = Mask::Outline {
        place: Place::HERE.moved([-1.25 + f64::from(n % 4), 0.25]),
        outline: Outline::Ellipse(bounds).into(),
    };
    items.close(
        group,
        Place::HERE,
        Group {
            merged: Some(Merged::new(blend)),
            mask: Some(mask),
            ..Group::default()
        },
    );
    Picture::of([w, h], items)
}

fn show(sources: &[ImageSource], mask: bool) -> Picture {
    let mut items = Items::default();
    for (i, source) in sources.iter().enumerate() {
        let at = Place::HERE.moved([(i * 24) as f64, 0.]);
        let tile = ImagePaint {
            source: source.clone(),
            place: Place::turned(8.).moved([2.5, 1.]),
            edge: [Edge::Repeat, Edge::Transparent, Edge::Clamp][i % 3],
            sampling: [Sampling::Nearest, Sampling::Bilinear, Sampling::Bicubic][(i / 3) % 3],
            opacity: 0.875,
        };
        let layer = artwork::coat(tile, [24, 24]);
        if mask {
            let open = items.open();
            items.push(
                Place::HERE,
                drawing(rect([0; 2], [24; 2]), plain(color(1., 1., 1., 1.))),
            );
            let mut cover = Items::default();
            cover.push(Place::HERE, layer);
            items.close_masked(open, at, Group::default(), cover, Reading::Alpha);
        } else {
            items.push(at, layer);
        }
    }
    Picture::of([24 * sources.len() as u32, 24], items)
}

fn measure(p: &mut Painter, picture: &Picture, quality: Quality) -> (Vec<[u8; 4]>, cost::Frame) {
    cost::begin(&p.device, p.textures.bytes(), p.pool.bytes());
    let rgba = paint(p, picture, quality);
    (rgba, cost::end())
}

#[test]
fn isolated_rows_keep_their_colors_edges_and_masks() {
    let mut one = painter();
    let mut many = painter();
    for blend in [Blend::Normal, Blend::Overlay] {
        let grids: Vec<_> = (0..9).map(|i| grid(i, blend)).collect();
        let sources: Vec<_> = grids.iter().cloned().map(ImageSource::from).collect();
        for quality in [Quality::Draft, Quality::Finished] {
            // Make the reference one grid at a time, including the transparent edges.
            let separate: Vec<_> = grids
                .iter()
                .map(|picture| {
                    let rgba = paint(&mut one, picture, quality);
                    let pixels = Pixels::new(
                        picture.size,
                        Format::Color(Alpha::Premultiplied),
                        rgba.into_flattened().into(),
                    )
                    .unwrap();
                    ImageSource::Pixels(pixels)
                })
                .collect();
            for mask in [false, true] {
                let independent = show(&separate, mask);
                let reference = paint(&mut one, &independent, quality);
                let picture = show(&sources, mask);
                many.clear();
                let (actual, counts) = measure(&mut many, &picture, quality);
                assert_eq!(counts.misses, grids.len());
                assert!(
                    counts.submits <= grids.len() as u32,
                    "rows painted separately"
                );
                assert!(
                    actual == reference,
                    "{quality:?} {blend:?} mask {mask} {:?}",
                    apart(&actual, &reference)
                );
                let (again, warm) = measure(&mut many, &picture, quality);
                assert!(again == reference);
                assert_eq!(warm.misses, 0);
                // Split only the parent, after its sources have become ready.
                // Compare the exact bytes at the same window boundaries. Moving a
                // boundary can change how the device rounds a transformed sample.
                let expected = bytes(&squeezed(&mut one, &independent, quality, 1024).unwrap());
                cost::begin(&many.device, many.textures.bytes(), many.pool.bytes());
                let split = bytes(&squeezed(&mut many, &picture, quality, 1024).unwrap());
                let counts = cost::end();
                assert!(counts.submits > 1);
                assert_eq!(counts.misses, 0);
                assert!(
                    split == expected,
                    "{quality:?} {blend:?} mask {mask} split {:?}",
                    apart(&split, &expected)
                );
                assert_eq!(
                    apart(&split, &reference),
                    (0, 0),
                    "{quality:?} {blend:?} mask {mask} across window sizes"
                );
            }
        }
    }
}

#[test]
fn one_edit_keeps_the_other_rows_and_clear_releases_every_grid() {
    let mut p = painter();
    let q = Quality::Finished;
    let mut inputs: Vec<_> = (0..9)
        .map(|i| ImageSource::from(grid(i, Blend::Normal)))
        .collect();
    let original = show(&inputs, false);
    let (before, cold) = measure(&mut p, &original, q);
    assert_eq!(cold.submits, 2);
    let old = p.textures.pixels(0).clone();
    inputs[4] = grid(39, Blend::Normal).into();
    let edited = show(&inputs, false);
    let (after, counts) = measure(&mut p, &edited, q);
    assert_eq!((counts.distinct(), counts.misses), (9, 1));
    assert_eq!(p.textures.pixels(0), &old);
    assert!(after != before);
    assert!(after == paint(&mut painter(), &edited, q));
    let (undo, counts) = measure(&mut p, &original, q);
    assert_eq!(counts.misses, 0);
    assert!(undo == before);
    p.clear();
    let mut too_small = Room::of(ROOM);
    too_small.bytes = 128;
    assert!(within(&mut p, &edited, q, too_small).is_err());
    assert_eq!(p.textures.bytes(), 0);
    assert!(paint(&mut p, &edited, q) == after);
    drop((inputs, original, edited));
    p.textures.sweep();
    assert_eq!(p.textures.bytes(), 0);
}

#[test]
fn a_filter_can_fail_after_a_strip_and_retry_with_its_inputs_still_ready() {
    use nothing_picture::{
        Artwork,
        filter::{Graph, Operation, Region},
    };

    let size = [16, 18];
    let source = || grid(1, Blend::Normal);
    let mut images: Vec<_> = (0..4).map(|_| ImageSource::from(source())).collect();
    for i in 0..2 {
        let ImageSource::Artwork(child) = &images[i] else {
            unreachable!()
        };
        let mut filters = Graph::default();
        let large = Region::grid([4096, 2048]);
        let small = Region::grid(size);
        let input = filters
            .push(small, Operation::Image(child.clone()))
            .unwrap();
        if i == 0 {
            filters
                .push(large, Operation::Offset(input, [0; 2]))
                .unwrap();
        }
        filters
            .push(small, Operation::Offset(filters.output(), [1, 2]))
            .unwrap();
        images.push(ImageSource::Artwork(
            Artwork {
                picture: source(),
                filters,
            }
            .into(),
        ));
    }

    let picture = show(&images, false);
    let mut p = painter();
    let q = Quality::Finished;
    let bytes_each = u64::from(size[0] * size[1] * 4);
    let mut room = Room::of(ROOM);
    // One byte short of six grids, the unfiltered source, a rounded
    // copy of the child and the large intermediate.
    room.bytes = 7 * bytes_each + 32 * 32 * 4 + (32 << 20) - 1;
    cost::begin(&p.device, 0, 0);
    let err = within(&mut p, &picture, q, room).unwrap_err();
    let failed = cost::end();
    assert!(err.to_string().contains("filter intermediates"), "{err}");
    assert!(failed.submits >= 2);
    assert_eq!(failed.misses, 6);
    let retained = p.textures.bytes();
    assert!((4 * bytes_each..6 * bytes_each).contains(&retained));

    room.bytes += 1;
    cost::begin(&p.device, retained, p.pool.bytes());
    let result = within(&mut p, &picture, q, room).unwrap();
    let retry = cost::end();
    assert_eq!(retry.misses as u64, 6 - retained / bytes_each);
    assert!(bytes(&result) == paint(&mut painter(), &picture, q));
    assert_eq!(p.textures.bytes(), 6 * bytes_each);
}

#[test]
fn a_single_turn_agrees_with_settling_a_partial_window() {
    let mut p = painter();
    let picture = grid(7, Blend::Overlay);
    let [w, h] = picture.size;
    let corner = [w - 2, h - 3];
    for q in [Quality::Draft, Quality::Finished] {
        let (mut whole, _) = measure(&mut p, &picture, q);
        for (n, pixel) in whole.iter_mut().enumerate() {
            let n = n as u32;
            if n % w >= corner[0] || n / w >= corner[1] {
                *pixel = [0; 4];
            }
        }
        let partial = bytes(&p.paint_corner(&picture, corner, q, "partial").unwrap());
        assert!(partial == whole, "{q:?} {:?}", apart(&partial, &whole));
    }
}

#[test]
fn an_aligned_placement_needs_only_the_source_under_pressure() {
    let mut p = painter();
    let source = grid(5, Blend::Normal);
    let [w, h] = source.size;
    let image = ImagePaint::new(ImageSource::from(source), Place::HERE);
    let mut items = Items::default();
    items.push(Place::HERE, artwork::coat(image, [w as i32, h as i32]));
    let picture = Picture::of([w + 5, h + 3], items);
    for quality in [Quality::Draft, Quality::Finished] {
        p.clear();
        let original = paint(&mut p, &picture, quality);
        assert!(p.pool.bytes() > 0);
        let mut room = Room::of(ROOM);
        room.bytes = u64::from(w * h * 4);
        cost::begin(&p.device, p.textures.bytes(), p.pool.bytes());
        let output = within(&mut p, &picture, quality, room).unwrap();
        let counts = cost::end();
        assert_eq!((counts.passes, counts.misses, counts.pooled), (1, 0, 0));
        assert_eq!(p.pool.bytes() + p.textures.bytes(), room.bytes);
        assert!(bytes(&output) == original);
        let regular = bytes(
            &p.paint_corner(&picture, [w, h], quality, "partial")
                .unwrap(),
        );
        assert!(
            regular == original,
            "{quality:?} {:?}",
            apart(&original, &regular)
        );
        room.bytes -= 1;
        assert!(within(&mut p, &picture, quality, room).is_err());
    }
}
