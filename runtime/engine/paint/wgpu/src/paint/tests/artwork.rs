use super::*;
use nothing_picture::{Edge, ImagePaint, ImageSource, Sampling};

fn stripes() -> ImageSource {
    let mut items = Items::default();
    items.push(
        Place::HERE,
        drawing(rect([0, 0], [1, 2]), plain(color(1., 0., 0., 1.))),
    );
    items.push(
        Place::HERE,
        drawing(rect([1, 0], [2, 2]), plain(color(0., 0., 1., 1.))),
    );
    Picture::of([2, 2], items).into()
}

fn coat(paint: ImagePaint, size: [i32; 2]) -> Kind {
    drawing(
        rect([0, 0], size),
        vec![Ink {
            fill: Fill::Image(paint),
            blend: Blend::Normal,
        }],
    )
}

#[test]
fn a_nested_grid_is_shared_by_ink_and_a_mesh_and_lives_only_while_referenced() {
    let mut painter = painter();
    let mut items = Items::default();
    let paint_tile = |source| ImagePaint {
        edge: Edge::Repeat,
        ..ImagePaint::new(source, Place::HERE)
    };
    let tile = stripes();
    items.push(Place::HERE, coat(paint_tile(tile.clone()), [4, 2]));
    let pair = ImageSource::from(Picture::of([4, 2], items));
    let mut items = Items::default();
    items.push(Place::HERE, coat(paint_tile(pair), [8, 2]));
    let corners = vec![[0., 0.], [2., 0.], [2., 2.], [0., 2.]];
    let grid = Grid::new(corners.clone(), vec![[0, 1, 2], [0, 2, 3]]).unwrap();
    let mesh = Mesh::new(grid.into(), corners).unwrap();
    items.push(
        Place::HERE.moved([0., 2.]),
        Kind::Bent(Bent { image: tile, mesh }),
    );
    let picture = Picture::of([8, 4], items);
    for quality in [Quality::Finished, Quality::Draft] {
        let image = paint(&mut painter, &picture, quality);
        assert_eq!(&image[..16], [[255, 0, 0, 255], [0, 0, 255, 255]].repeat(8));
        assert_eq!(&image[16..19], [[255, 0, 0, 255], [0, 0, 255, 255], [0; 4]]);
        let first = painter.textures.pixels(0).clone();
        assert_eq!(
            bytes(&squeezed(&mut painter, &picture, quality, 128).unwrap()),
            image
        );
        assert_eq!(&first, painter.textures.pixels(0));
    }
    // Two resolutions of coverage for each of the two grids.
    assert_eq!(painter.textures.bytes(), 2 * (2 * 2 + 4 * 2) * 4);
    drop(picture);
    painter.textures.sweep();
    assert_eq!(painter.textures.bytes(), 0);
}

#[test]
fn every_tap_obeys_the_edge_and_opacity_is_applied_once() {
    let mut painter = painter();
    let source = stripes();
    let mut items = Items::default();
    let mut y = 0;
    for edge in [Edge::Repeat, Edge::Clamp, Edge::Transparent] {
        for sampling in [Sampling::Nearest, Sampling::Bilinear, Sampling::Bicubic] {
            let ink = ImagePaint {
                source: source.clone(),
                place: Place::HERE.moved([2.5, 0.]),
                edge,
                sampling,
                opacity: 0.5,
            };
            items.push(Place::HERE.moved([0., y as f64]), coat(ink, [7, 1]));
            y += 1;
        }
    }
    let picture = Picture::of([7, 9], items);
    let rendered = paint(&mut painter, &picture, Quality::Finished);
    for (i, pixel) in rendered.iter().enumerate() {
        let at = [(i % 7) as f64 + 0.5, (i / 7) as f64 + 0.5];
        let expected = picture.at(at).map(|part| (part * 255.).round() as u8);
        assert!(
            pixel.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 1),
            "{i}: {pixel:?} vs {expected:?}"
        );
    }
    assert_eq!(rendered[9][0], 64);
    assert_eq!(rendered[9][2], 64);
    assert_eq!(rendered[9][3], 128);
    assert_eq!(rendered[49], [0, 0, 0, 0]);
}
#[test]
fn moving_circles_spread_and_linear_light_are_independent() {
    use nothing_picture::{ColorSpace, Spread};
    let mut painter = painter();
    let stops = [0., 1.].map(|at| Stop {
        at,
        color: color(at, at, at, 1.),
    });
    let mut items = Items::default();
    for (i, spread) in [Spread::Pad, Spread::Repeat, Spread::Reflect]
        .into_iter()
        .enumerate()
    {
        for (j, space) in [ColorSpace::Srgb, ColorSpace::Linear]
            .into_iter()
            .enumerate()
        {
            let ramp = Ramp::TwoCircle {
                focus: [0.; 2],
                start_radius: 1.,
                center: [2., 0.],
                radius: 5.,
            };
            let mut gradient = Gradient::new(ramp, stops.to_vec()).unwrap();
            gradient.place = Place::scaled([2., 1.]).moved([4.5, 0.5]);
            gradient.spread = spread;
            gradient.space = space;
            let inks = vec![Ink {
                fill: Fill::Gradient(gradient),
                blend: Blend::Normal,
            }];
            items.push(
                Place::HERE.moved([0., (i * 2 + j) as f64]),
                drawing(rect([0, 0], [32, 1]), inks),
            );
        }
    }
    let picture = Picture::of([32, 6], items);
    let output = paint(&mut painter, &picture, Quality::Finished);
    // At x=12.5 the middle circle is centered at 1 and has radius 3.
    for (index, value) in [
        (12, 128u8),
        (44, 188),
        (18, 255),
        (24, 255),
        (88, 128),
        (152, 128),
    ] {
        assert!(
            output[index][0].abs_diff(value) <= 1,
            "{index}: {:?}",
            output[index]
        );
    }
    assert_eq!(
        differs(
            &mut painter,
            &picture,
            Quality::Finished,
            0.,
            1.5 + coarse()
        ),
        None
    );
    assert_eq!(
        bytes(&squeezed(&mut painter, &picture, Quality::Finished, 48).unwrap()),
        output
    );
}

#[test]
fn a_gray_mask_can_be_read_in_stored_colors_or_light() {
    let mut items = Items::default();
    for (x, reading) in [Reading::Alpha, Reading::Brightness, Reading::Luminance]
        .into_iter()
        .enumerate()
    {
        let mut mask = Items::default();
        let unit = || rect([0; 2], [1; 2]);
        mask.push(
            Place::HERE,
            drawing(unit(), plain(color(0.5, 0.5, 0.5, 1.))),
        );
        let group = items.open();
        items.push(Place::HERE, drawing(unit(), plain(color(1., 1., 1., 1.))));
        items.close_masked(
            group,
            Place::HERE.moved([x as f64, 0.]),
            Group::default(),
            mask,
            reading,
        );
    }
    let picture = Picture::of([3, 1], items);
    let image = paint(&mut painter(), &picture, Quality::Finished);
    for (i, expected) in [255u8, 128, 55].into_iter().enumerate() {
        assert!(image[i][3].abs_diff(expected) <= 1, "{image:?}");
        assert!((picture.at([i as f64 + 0.5, 0.5])[3] * 255. - expected as f64).abs() <= 0.51);
    }
}
#[test]
fn crisp_coverage_looks_at_centers_even_when_the_paint_is_smooth() {
    let mut items = Items::default();
    let mut pen = nothing_picture::Pen::default();
    pen.polygon([[0.2, 0.1], [4.2, 0.1], [0.2, 4.1]]);
    let shape = Shape::Crisp(Outline::Trace(pen.finish(Rule::NonZero)).into());
    items.push(
        Place::HERE,
        Kind::Drawing(Drawing {
            shape,
            inks: plain(color(1., 0., 0., 1.)),
        }),
    );
    let picture = Picture::of([5, 5], items);
    for quality in [Quality::Finished, Quality::Draft] {
        let bytes = paint(&mut painter(), &picture, quality);
        for (n, pixel) in bytes.iter().enumerate() {
            let (x, y) = (n % 5, n / 5);
            assert_eq!(pixel[3], if x + y < 4 { 255 } else { 0 }, "{x},{y}");
            assert_eq!(
                picture.at([x as f64 + 0.5, y as f64 + 0.5])[3],
                f64::from(pixel[3]) / 255.
            );
        }
    }
}
