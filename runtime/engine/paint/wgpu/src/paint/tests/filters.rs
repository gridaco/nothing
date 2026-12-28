//! Exercise the graph independently of any document compiler.
use super::*;
use nothing_picture::{Artwork, ColorSpace, ImagePaint, ImageSource, filter::*};

const SIZE: [u32; 2] = [8, 6];

fn picture(graph: Graph) -> Picture {
    let mut items = Items::default();
    items.push(
        Place::HERE,
        drawing(rect([0, 1], [4, 5]), plain(color(1., 0., 0., 1.))),
    );
    items.push(
        Place::HERE,
        drawing(rect([3, 2], [6, 6]), plain(color(0., 0.6, 1., 0.6))),
    );
    let source = ImageSource::Artwork(
        Artwork {
            picture: Picture::of(SIZE, items),
            filters: graph,
        }
        .into(),
    );
    let mut view = Items::default();
    let ink = Ink {
        fill: Fill::Image(ImagePaint::new(source, Place::HERE)),
        blend: Blend::Normal,
    };
    view.push(Place::HERE, drawing(rect([0, 0], SIZE), vec![ink]));
    Picture::of(SIZE, view)
}

fn check(painter: &mut Painter, graph: Graph) -> Vec<[u8; 4]> {
    let art = picture(graph);
    let image = paint(painter, &art, Quality::Finished);
    for (n, pixel) in image.iter().enumerate() {
        let p = [(n % 8) as f64 + 0.5, (n / 8) as f64 + 0.5];
        let expected = art.at(p).map(|v| (v * 255.).round() as u8);
        assert!(
            pixel.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 2),
            "{p:?} got {pixel:?}, query {expected:?}"
        );
    }
    image
}

#[test]
fn a_filter_can_reclaim_room_from_an_unrelated_live_picture() {
    let first = picture(Graph::default());
    let mut graph = Graph::default();
    let large = Region::grid([512; 2]);
    let fill = graph
        .push(large, Operation::Flood([1., 0., 0., 1.]))
        .unwrap();
    graph
        .push(Region::grid(SIZE), Operation::Offset(fill, [0; 2]))
        .unwrap();
    let next = picture(graph);
    let quality = Quality::Finished;
    let mut room = Room::of(4096);
    // Exactly enough for the source, the final grid and the flood.
    let grid = u64::from(SIZE[0] * SIZE[1] * 4);
    room.bytes = 2 * grid + 512 * 512 * 4;
    let expected = bytes(&within(&mut painter(), &next, quality, room).unwrap());
    let mut warm = painter();
    let other = paint(&mut warm, &first, quality);
    assert_eq!(warm.textures.bytes(), grid);
    assert_eq!(
        bytes(&within(&mut warm, &next, quality, room).unwrap()),
        expected
    );
    assert_eq!(warm.textures.bytes(), grid);
    assert_eq!(paint(&mut warm, &first, quality), other);
    // Removing a byte from the fresh budget must still reject the graph.
    room.bytes -= 1;
    assert!(within(&mut painter(), &next, quality, room).is_err());
}

#[test]
fn two_inputs_can_share_an_earlier_result_and_the_unfiltered_grid() {
    let mut painter = painter();
    let mut graph = Graph::default();
    let full = Region::grid(SIZE);
    let alpha = graph.push(full, Operation::Alpha(Input::SOURCE)).unwrap();
    let shifted = graph.push(full, Operation::Offset(alpha, [2, 0])).unwrap();
    let blue = graph
        .push(
            Region {
                min: [3, 1],
                max: [7, 5],
            },
            Operation::Flood([0., 0., 1., 1.]),
        )
        .unwrap();
    let clipped = graph
        .push(
            full,
            Operation::Composite {
                source: blue,
                backdrop: shifted,
                operator: Composite::In,
            },
        )
        .unwrap();
    graph
        .push(
            full,
            Operation::Composite {
                source: clipped,
                backdrop: Input::SOURCE,
                operator: Composite::Over,
            },
        )
        .unwrap();
    let art = picture(graph.clone());
    let image = check(&mut painter, graph);
    assert_eq!(image[9], [255, 0, 0, 255]);
    assert_eq!(image[11], [0, 0, 255, 255]);
    assert_eq!(image[14], [0; 4]);
    painter.clear();
    let small = bytes(&squeezed(&mut painter, &art, Quality::Finished, 64).unwrap());
    assert_eq!(small, image);
}

#[test]
fn signed_displacement_rounds_a_half_pixel_away_from_zero() {
    let mut painter = painter();
    for sign in [1., -1.] {
        let mut graph = Graph::default();
        let full = Region::grid(SIZE);
        let map = graph
            .push(full, Operation::Flood([0.5, 0., 0., 0.5]))
            .unwrap();
        graph
            .push(
                full,
                Operation::Displace {
                    source: Input::SOURCE,
                    map,
                    scale: [sign, 0.],
                    channels: [0, 3],
                },
            )
            .unwrap();
        let pixels = check(&mut painter, graph);
        let red = [255, 0, 0, 255];
        let clear = [0; 4];
        assert_eq!(pixels[8], if sign > 0. { red } else { clear });
        assert_eq!(pixels[11], if sign > 0. { clear } else { red });
    }
}

#[test]
fn neighborhoods_respect_half_open_cells_including_transparent_margins() {
    let mut painter = painter();
    let full = Region::grid(SIZE);
    let cell = Region {
        min: [-1, 0],
        max: [2, 3],
    };
    let mut graph = Graph::default();
    let crop = graph
        .push(
            Region {
                min: [1, 1],
                max: [2, 3],
            },
            Operation::Offset(Input::SOURCE, [0; 2]),
        )
        .unwrap();
    graph.push(full, Operation::Tile(crop, cell)).unwrap();
    let pixels = check(&mut painter, graph.clone());
    for (i, pixel) in pixels.iter().enumerate() {
        let visible = (i % 8) % 3 == 1 && (i / 8) % 3 != 0;
        assert_eq!(pixel[3], if visible { 255 } else { 0 });
    }
    for edge in [
        Boundary::Clamp,
        Boundary::Repeat,
        Boundary::Mirror,
        Boundary::Transparent,
    ] {
        let mut one = Graph::default();
        one.push(
            Region {
                min: [1, 1],
                max: [6, 5],
            },
            Operation::Convolve(
                Input::SOURCE,
                Kernel {
                    size: [3, 1],
                    target: [1, 0],
                    weights: vec![0.75, 0., 0.25],
                    bias: 0.,
                    edge,
                    preserve_alpha: false,
                },
            ),
        )
        .unwrap();
        let result = check(&mut painter, one);
        assert_eq!(result[8], [0; 4]);
        let first = match edge {
            Boundary::Clamp | Boundary::Mirror => 255,
            Boundary::Repeat | Boundary::Transparent => 64,
        };
        assert_eq!(result[9][0], first);
    }
    for maximum in [true, false] {
        let mut one = graph.clone();
        one.push(
            full,
            Operation::Extrema {
                source: one.output(),
                axis: 0,
                distance: 1,
                maximum,
            },
        )
        .unwrap();
        let result = check(&mut painter, one);
        assert_eq!(result[10][3], if maximum { 255 } else { 0 });
    }
}

#[test]
fn generators_and_non_linear_steps_agree_with_independent_point_queries() {
    let mut painter = painter();
    let full = Region::grid(SIZE);
    for fractal in [false, true] {
        let noise = Noise::new(-42, [0.3, 0.7], [1.25, -6.5], 4, fractal, Some(full));
        let mut graph = Graph::default();
        graph.push(full, Operation::Noise(noise)).unwrap();
        let output = check(&mut painter, graph);
        assert_ne!(output[0], output[9]);
    }
    let sun = Light::Distant {
        direction: [0., 0., 1.],
    };
    let bulb = Light::Point {
        position: [4., 3., 3.],
    };
    let spot = Light::Spot {
        position: [4., 3., 3.],
        direction: [0., 0., -1.],
        exponent: 2.,
        cone_cosine: Some(0.7),
    };
    for light in [sun, bulb, spot] {
        let reflections = [
            Reflection::Diffuse { constant: 0.5 },
            Reflection::Specular {
                constant: 0.75,
                exponent: 2.,
            },
            Reflection::Specular {
                constant: 0.75,
                exponent: 0.,
            },
        ];
        for reflection in reflections {
            let mut graph = Graph::default();
            graph
                .push(
                    full,
                    Operation::Lighting(
                        Input::SOURCE,
                        Lighting {
                            light,
                            reflection,
                            color: [0.2, 1., 0.8],
                            height: 2.,
                            scale: [1., 2.],
                            origin: [-1., 0.],
                        },
                    ),
                )
                .unwrap();
            let image = check(&mut painter, graph);
            if light == sun && reflection == reflections[2] {
                assert_eq!(image[0][3], 191);
            }
        }
    }
    let mut graph = Graph::default();
    let channels = [
        vec![[1., 0.]],
        vec![[0.1, 0.1], [0.9, 0.9]],
        vec![[0., 1.]],
        vec![[0., 1.]],
    ];
    let linear = graph
        .push(full, Operation::Convert(Input::SOURCE, ColorSpace::Linear))
        .unwrap();
    let colors = graph
        .push(full, Operation::Transfer(linear, channels.into()))
        .unwrap();
    graph
        .push(full, Operation::Convert(colors, ColorSpace::Srgb))
        .unwrap();
    let image = check(&mut painter, graph);
    assert_eq!(image[8][0], 0);
    assert_eq!(image[8][3], 255);
}

#[test]
fn a_displacement_can_reach_a_distant_one_pixel_input() {
    let mut painter = painter();
    for x in [40000, -40000, 8_388_609] {
        let mut graph = Graph::default();
        let color = Operation::Flood([1., 0., 0., 1.]);
        let source = graph
            .push(
                Region {
                    min: [x, 0],
                    max: [x + 1, 1],
                },
                color.clone(),
            )
            .unwrap();
        let full = Region::grid(SIZE);
        let map = graph.push(full, color).unwrap();
        graph
            .push(
                full,
                Operation::Displace {
                    source,
                    map,
                    scale: [2. * x as f32, 0.],
                    channels: [0, 3],
                },
            )
            .unwrap();
        let image = check(&mut painter, graph);
        assert_eq!(image[0], [255, 0, 0, 255]);
        assert!(image[1..].iter().all(|p| *p == [0; 4]));
    }
}

#[test]
fn straight_channels_are_bounded_after_bicubic_overshoot() {
    let mut row = Items::default();
    for (x, c) in [(0, color(0., 0., 1., 1.)), (1, color(1., 0., 0., 1.))] {
        row.push(Place::HERE, drawing(rect([x, 0], [x + 1, 1]), plain(c)));
    }
    let mut sample = ImagePaint::new(
        Picture::of([4, 1], row),
        Place::scaled([2., 1.]).moved([-3.5, 0.]),
    );
    sample.sampling = nothing_picture::Sampling::Bicubic;
    let mut one = Items::default();
    one.push(Place::HERE, super::artwork::coat(sample, [1; 2]));
    let input = Picture::of([1; 2], one);
    let [red, _, _, alpha] = input.at([0.5; 2]);
    assert!(red > alpha);
    let mut m = [0.; 20];
    m[0] = 1.;
    m[15] = 20.;
    m[19] = -20.;
    let mut filters = Graph::default();
    filters
        .push(Region::grid([1; 2]), Operation::Matrix(Input::SOURCE, m))
        .unwrap();
    let image = ImageSource::Artwork(
        Artwork {
            picture: input,
            filters,
        }
        .into(),
    );
    let mut items = Items::default();
    items.push(
        Place::HERE,
        super::artwork::coat(ImagePaint::new(image, Place::HERE), [1; 2]),
    );
    let art = Picture::of([1; 2], items);
    assert_eq!(art.at([0.5; 2]), [0.; 4]);
    assert_eq!(paint(&mut painter(), &art, Quality::Finished), [[0; 4]]);
}
