use super::*;
use nothing_picture::{Edge, ImagePaint, ImageSource, Sampling};

#[test]
fn picking_reads_the_same_coverage_points_as_a_finished_texture() {
    let mut points = Vec::new();
    for shift in shifts(Quality::Finished.passes()) {
        for sample in SAMPLES {
            points.push([0, 1].map(|i| (sample[i] - f64::from(shift[i])).rem_euclid(1.)));
        }
    }
    points.sort_by(|a, b| a[0].total_cmp(&b[0]));
    assert!(Sample::finished([0; 2]).map(|s| s.edges).eq(points));
}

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

pub(super) fn coat(paint: ImagePaint, size: [i32; 2]) -> Kind {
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
fn a_sampled_outline_mask_uses_the_same_chord_as_a_drawing() {
    let mut pen = nothing_picture::Pen::default();
    pen.start([0., 0.]);
    pen.quad([0.5, 0.02], [1., 0.]);
    pen.line([1., 0.015]);
    pen.line([0., 0.015]);
    pen.close();
    let curve = Shared::new(Outline::Trace(pen.finish(Rule::NonZero)));
    let mut painter = painter();
    for masked in [false, true] {
        let mut items = Items::default();
        let open = items.open();
        let outline = if masked {
            rect([0; 2], [1; 2])
        } else {
            curve.clone()
        };
        items.push(Place::HERE, drawing(outline, plain(color(1., 1., 1., 1.))));
        let mask = masked.then(|| Mask::Outline {
            place: Place::HERE,
            outline: curve.clone(),
        });
        items.close(
            open,
            Place::HERE,
            Group {
                mask,
                ..Group::default()
            },
        );
        let picture = Picture::of([1; 2], items);
        // This point is outside the actual curve but inside its chord.
        assert_eq!(picture.at([38.5 / 64., 0.5 / 64.])[3], 0.);
        let mut sampled = Items::default();
        sampled.push(
            Place::HERE,
            coat(ImagePaint::new(picture, Place::HERE), [1; 2]),
        );
        let art = Picture::of([1; 2], sampled);
        let pixel = paint(&mut painter, &art, Quality::Finished)[0];
        assert_eq!(pixel, [4; 4], "masked = {masked}");
        assert_eq!(art.at([0.5; 2]), [4. / 255.; 4], "masked = {masked}");
    }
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

#[test]
fn a_crisp_line_ending_on_a_row_of_centers_keeps_the_whole_row() {
    let mut items = Items::default();
    let mut pen = nothing_picture::Pen::default();
    pen.polygon([[0.5, 0.5], [8.5, 0.5], [8.5, 1.5], [0.5, 1.5]]);
    let shape = Shape::Crisp(Outline::Trace(pen.finish(Rule::NonZero)).into());
    items.push(
        Place::HERE,
        Kind::Drawing(Drawing {
            shape,
            inks: plain(color(1., 0., 0., 1.)),
        }),
    );
    let picture = Picture::of([10, 3], items);
    for (n, pixel) in paint(&mut painter(), &picture, Quality::Finished)
        .iter()
        .enumerate()
    {
        let (x, y) = (n % 10, n / 10);
        let on = y == 1 && (1..=8).contains(&x);
        assert_eq!(pixel[3], if on { 255 } else { 0 }, "{x},{y}");
        assert_eq!(
            picture.at(nothing_picture::Sample {
                edges: [x as f64 + 0.5, y as f64 + 0.5],
                colors: [x as f64 + 0.5, y as f64 + 0.5],
                pixel: [[1., 0.], [0., 1.]]
            })[3],
            if on { 1. } else { 0. }
        );
    }
}

#[test]
fn blends_read_only_the_covered_backdrop_sample() {
    let modes = [
        Blend::Normal,
        Blend::Multiply,
        Blend::Screen,
        Blend::Overlay,
        Blend::Darken,
        Blend::Lighten,
        Blend::ColorDodge,
        Blend::ColorBurn,
        Blend::HardLight,
        Blend::SoftLight,
        Blend::Difference,
        Blend::Exclusion,
        Blend::Hue,
        Blend::Saturation,
        Blend::Color,
        Blend::Luminosity,
        Blend::PlusLighter,
    ];
    let mut items = Items::default();
    for (y, mode) in modes.into_iter().enumerate() {
        let place = Place::HERE.moved([0., y as f64 * 4.]);
        let base = color(0.2, 0.6, 0.4, 0.8);
        items.push(place, drawing(rect([0., 0.], [8., 4.]), plain(base)));
        let group = items.open();
        items.push(
            Place::HERE,
            drawing(rect([3., 0.], [11., 4.]), plain(color(0.8, 0.4, 0.2, 0.6))),
        );
        items.push(
            Place::HERE,
            drawing(rect([5., 1.], [7., 3.]), plain(color(0.6, 0.3, 0.7, 1.))),
        );
        items.close(
            group,
            place,
            Group {
                merged: Some(Merged::new(mode)),
                opacity: 0.8,
                ..Default::default()
            },
        );
        let ink = Ink {
            fill: Fill::Color(color(0.1, 0.8, 0.2, 0.6)),
            blend: mode,
        };
        items.push(place, drawing(rect([1.25, 2.], [4.25, 4.]), vec![ink]));
    }
    let mut painter = painter();
    let picture = Picture::of([12, 68], items);
    let output = paint(&mut painter, &picture, Quality::Finished);
    let small = bytes(&squeezed(&mut painter, &picture, Quality::Finished, 768).unwrap());
    assert_eq!(apart(&output, &small), (0, 0));
    for (n, pixel) in output.iter().enumerate() {
        let [x, y] = [n % 12, n / 12];
        let [expected, _] = expected(&picture, Quality::Finished, [x as u32, y as u32], 0.);
        let want = expected.map(|c| (c * 255.).round() as u8);
        assert!(
            pixel
                .iter()
                .zip(want)
                .all(|(got, expected)| got.abs_diff(expected) <= 4),
            "{:?} at ({x},{y}) {pixel:?} expected {want:?}",
            modes[y / 4]
        );
    }
}

#[test]
fn a_cold_window_reserves_the_whole_chain_before_it_fits_its_textures() {
    let layer = |source: ImageSource| {
        let mut content = Items::default();
        content.push(
            Place::HERE,
            coat(ImagePaint::new(source, Place::HERE), [8; 2]),
        );
        Picture::of([8; 2], content)
    };
    let mut picture = layer(layer(stripes()).into());
    // A fractional edge makes this window need working textures even when
    // its sources are ready. A one-to-one copy can now skip them.
    if let Content::Flat { view, .. } = &mut picture.scene.content {
        *view = Place::HERE.moved([0.25, 0.]);
    }
    let quality = Quality::Finished;
    let prepare = |painter: &mut Painter, room| {
        painter.textures.passes = quality.passes();
        let subject = Subject::Picture(&picture);
        let all = subject.block();
        let job = Job::new(subject, all, room);
        painter.prepare(&job, &Window::first(all), (quality, 0))
    };
    let mut cold = painter();
    let mut room = Room::of(4096);
    let prepared = prepare(&mut cold, room).ok().unwrap();
    let grids = (8 * 8 + 2 * 2) * 4;
    assert_eq!(cold.textures.reserved_grids(), grids);
    assert!(prepared.memory.bytes > 0);
    room.bytes = grids + prepared.memory.bytes - 1;
    // Reserving only the direct child would let this through.
    assert!(matches!(
        prepare(&mut painter(), room),
        Err(Unpainted::Full(_))
    ));
    room.bytes += 1;
    assert!(prepare(&mut cold, room).is_ok());
    assert_eq!(cold.textures.grids.len(), 2);

    // A ready 8x8 already contains its tile. The tile can go if that
    // makes room, but the 8x8 itself is still needed.
    let mut warm = painter();
    paint(&mut warm, &picture, quality);
    assert_eq!(warm.textures.bytes(), grids);
    room.bytes -= 2 * 2 * 4;
    assert!(prepare(&mut warm, room).is_ok());
    assert_eq!(warm.textures.bytes(), 8 * 8 * 4);
    room.bytes -= 1;
    assert!(matches!(prepare(&mut warm, room), Err(Unpainted::Full(_))));
    room.bytes = 8 * 8 * 4 - 1;
    let err = within(&mut warm, &picture, quality, room).unwrap_err();
    assert!(err.to_string().contains("sampled pictures"));
}

#[test]
fn two_circle_ramps_keep_tangency_small_differences_and_a_zero_end_radius() {
    use nothing_picture::Spread;
    let mut painter = painter();
    for (start_radius, radius, center, spread, pixel, expected) in [
        (
            2.,
            0.,
            [0.5, 0.5],
            Spread::Pad,
            [1, 0],
            [128, 128, 128, 255],
        ),
        // Exactly tangent. Rounding 2/3 and 1 - 1/3 independently
        // would add a second, much larger root and pick the last stop.
        (1., 3., [2.5, 0.5], Spread::Pad, [2, 0], [64, 64, 64, 255]),
        (1., 1., [0.5 + 1. / 8192., 0.5], Spread::Pad, [0, 2], [0; 4]),
        (
            4095.,
            4096.,
            [0.5, 0.5],
            Spread::Repeat,
            [0, 0],
            [0, 0, 0, 255],
        ),
    ] {
        let ramp = Ramp::TwoCircle {
            focus: [0.5; 2],
            center,
            start_radius,
            radius,
        };
        let stops = [0., 1.].map(|at| Stop {
            at,
            color: color(at, at, at, 1.),
        });
        let mut gradient = Gradient::new(ramp, stops.to_vec()).unwrap();
        gradient.spread = spread;
        let mut items = Items::default();
        items.push(
            Place::HERE,
            drawing(
                rect([0; 2], [3; 2]),
                vec![Ink {
                    fill: Fill::Gradient(gradient),
                    blend: Blend::Normal,
                }],
            ),
        );
        let art = Picture::of([3; 2], items);
        let query = art
            .at(pixel.map(|v| v as f64 + 0.5))
            .map(|v| (v * 255.).round() as u8);
        assert_eq!(query, expected, "{ramp:?}");
        let output = paint(&mut painter, &art, Quality::Finished);
        let got = output[3 * pixel[1] + pixel[0]];
        assert!(
            got.iter().zip(expected).all(|(&a, b)| a.abs_diff(b) <= 1),
            "{ramp:?} {got:?}"
        );
    }
}

#[test]
fn diagonal_centers_belong_to_the_span_ending_there() {
    let mut pen = nothing_picture::Pen::default();
    pen.polygon([[1., 1.], [5., 5.], [1., 5.]]);
    let shape = Shape::Crisp(Outline::Trace(pen.finish(Rule::NonZero)).into());
    let mut items = Items::default();
    items.push(
        Place::HERE,
        Kind::Drawing(Drawing {
            shape,
            inks: plain(color(1., 0., 0., 1.)),
        }),
    );
    let picture = Picture::of([6; 2], items);
    assert_eq!(picture.at([2.5; 2])[3], 1.);
    let mut layer = Items::default();
    layer.push(
        Place::HERE,
        coat(ImagePaint::new(picture.clone(), Place::HERE), [6; 2]),
    );
    let sampled = Picture::of([6; 2], layer);
    let mut painter = painter();
    for art in [&picture, &sampled] {
        let output = paint(&mut painter, art, Quality::Finished);
        for (i, pixel) in output.iter().enumerate() {
            let (x, y) = (i % 6, i / 6);
            let covered = (1..5).contains(&y) && (1..=y).contains(&x);
            assert_eq!(pixel[3], if covered { 255 } else { 0 }, "{x} {y}");
            assert_eq!(
                art.at([x as f64 + 0.5, y as f64 + 0.5])[3],
                f64::from(pixel[3]) / 255.
            );
        }
    }
}
