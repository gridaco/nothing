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
