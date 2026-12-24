//! Images that a mesh bends.
use super::*;

type Pair = [f64; 2];

/// Red, half-transparent blue and nothing, side by side.
fn image() -> Pixels {
    let bytes = vec![255, 0, 0, 255, 0, 0, 128, 128, 0, 0, 0, 0];
    Pixels::new([3, 1], Format::Color(Alpha::Premultiplied), Arc::new(bytes)).unwrap()
}

fn bent(points: &[Pair], rest: &[Pair], triangles: &[[usize; 3]]) -> Bent {
    let grid = Grid::new(rest.to_vec(), triangles.to_vec()).unwrap();
    Bent {
        image: image(),
        mesh: Mesh::new(Shared::new(grid), points.to_vec()).unwrap(),
    }
}

fn shown(size: [u32; 2], items: Items) -> Vec<[u8; 4]> {
    let picture = Picture::of(size, items);
    paint(&mut painter(), &picture, Quality::Finished)
}

#[test]
fn an_image_is_read_between_its_pixels_where_the_mesh_takes_it() {
    let mut items = Items::default();
    let place = Place {
        across: [2., 0., 1.],
        down: [0., 2., 0.],
    };
    let square = bent(
        &[[0., 0.], [2., 0.], [2., 2.], [0., 2.]],
        &[[-0.5, 0.], [3.5, 0.], [3.5, 4.], [-0.5, 4.]],
        &[[0, 1, 2], [0, 3, 2]],
    );
    items.push(place, Kind::Bent(square));
    let expected = [
        [0; 4],
        [255, 0, 0, 255],
        [128, 0, 64, 192],
        [0, 0, 64, 64],
        [0; 4],
        [0; 4],
    ];
    for row in shown([6, 4], items).as_chunks::<6>().0 {
        let near = |(a, b): (&u8, &u8)| a.abs_diff(*b) <= 1;
        let mut parts = row.as_flattened().iter().zip(expected.as_flattened());
        assert!(parts.all(near), "{row:?}");
    }
}

/// Red, blue on it, and a corner that is painted with nothing.
fn fold() -> Bent {
    let large = [[0., 0.], [7., 0.], [0., 8.]];
    let points = [large, large, [[0., 0.], [2., 0.], [0., 2.]]];
    let rest = [0.5, 1.5, 2.5].map(|across| [[across, 0.5]; 3]);
    let triangles = [[0, 1, 2], [5, 4, 3], [6, 7, 8]];
    bent(points.as_flattened(), rest.as_flattened(), &triangles)
}

#[test]
fn the_last_triangle_wins_even_where_it_is_see_through() {
    let mut items = Items::default();
    let green = plain(color(0., 1., 0., 1.));
    items.push(Place::HERE, drawing(rect([0.; 2], [16., 8.]), green));
    items.push(Place::HERE, Kind::Bent(fold()));
    let row = shown([16, 8], items);
    assert_eq!(row[0], [0, 255, 0, 255]);
    assert_eq!(row[3], [0, 127, 128, 255]);
    assert_eq!(row[15], [0, 255, 0, 255]);
}

#[test]
fn the_silhouette_of_a_bent_image_counts_what_is_see_through() {
    let mut items = Items::default();
    let group = items.open();
    let white = plain(color(1., 1., 1., 1.));
    items.push(Place::HERE, drawing(rect([0.; 2], [16., 8.]), white));
    let about = Group {
        mask: Some(Mask::Silhouette(fold().mesh)),
        ..Group::default()
    };
    items.close(group, Place::HERE, about);
    let row = shown([16, 8], items);
    assert_eq!([row[0], row[3]], [[255; 4]; 2]);
    assert_eq!(row[15], [0; 4]);
}

#[test]
fn edges_that_triangles_share_leave_no_seam() {
    let mut rest = [[1.5, 0.5]; 6];
    rest[5] = [0.5, 0.5];
    let square = [[0., 0.], [16., 0.], [16., 16.], [0., 16.]];
    let points = [&square[..], &[[5.2, 8.6], [8., 8.]]].concat();
    // The last triangle is a line, which covers nothing.
    let triangles = [[0, 1, 4], [1, 4, 2], [2, 3, 4], [3, 0, 4], [0, 2, 5]];
    let mut items = Items::default();
    items.push(Place::HERE, Kind::Bent(bent(&points, &rest, &triangles)));
    for pixel in shown([16, 16], items) {
        assert_eq!(pixel, [0, 0, 128, 128]);
    }
}

#[test]
fn a_mesh_can_have_more_points_than_sixteen_bits_can_count() {
    let mut points = vec![[0.; 2]; 70_000];
    let mut rest = vec![[0.5, 0.5]; points.len()];
    let mut triangles = vec![[0; 3]; 30_000];
    for across in [0.5, 1.5] {
        let first = points.len();
        points.extend([[0., 0.], [4., 0.], [0., 4.]]);
        rest.extend([[across, 0.5]; 3]);
        triangles.push([first, first + 1, first + 2]);
    }
    let mut items = Items::default();
    items.push(Place::HERE, Kind::Bent(bent(&points, &rest, &triangles)));
    assert_eq!(shown([1, 1], items), [[0, 0, 128, 128]]);
}

/// The device rounds corners, so bits of a line could still show.
#[test]
fn nothing_shows_of_what_is_squeezed_to_a_line() {
    let ends = (0..24).map(|at| (f64::from(at) * 15.).to_radians().sin_cos());
    let points: Vec<_> = ends.map(|(y, x)| [x * 20., y * 20.]).collect();
    let fan: Vec<_> = (1..23).map(|at| [0, at, at + 1]).collect();
    let mesh = bent(&points, &vec![[0.5; 2]; 24], &fan);
    let round = || {
        Shared::new(Outline::Ellipse(Bounds {
            min: [-20.; 2],
            max: [20.; 2],
        }))
    };
    let paint = plain(color(1., 1., 1., 1.));
    for step in 0..60 {
        let (sin, cos) = (f64::from(step) * 6.5).to_radians().sin_cos();
        for squeezed in [0., 1e-7] {
            let place = Place {
                across: [cos, -sin * squeezed, 23.4].map(|part| part as f32),
                down: [sin, cos * squeezed, 17.7].map(|part| part as f32),
            };
            let mut items = Items::default();
            items.push(place, drawing(round(), paint.clone()));
            items.push(place, Kind::Bent(mesh.clone()));
            for mask in [
                Mask::Outline {
                    place,
                    outline: round(),
                },
                Mask::Silhouette(mesh.mesh.clone()),
            ] {
                let (inside, at) = match mask {
                    Mask::Outline { .. } => (Place::HERE, Place::HERE),
                    _ => (place, place),
                };
                let open = items.open();
                items.push(inside, drawing(rect([-90.; 2], [90.; 2]), paint.clone()));
                let about = Group {
                    mask: Some(mask),
                    ..Group::default()
                };
                items.close(open, at, about);
            }
            let shown = shown([48, 36], items);
            assert!(shown.iter().all(|shown| *shown == [0; 4]), "{step}");
        }
    }
}
