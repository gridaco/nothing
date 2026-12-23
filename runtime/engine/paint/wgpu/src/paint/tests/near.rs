//! Planes that would take huge images: right in front of an open lens, and on
//! other planes.
use super::{
    space::{View, crossing, dark, lens, open, view},
    *,
};
use nothing_picture::{Lens, Pose};

/// So far ahead of [`lens`].
fn ahead(distance: f64) -> Pose {
    Pose::at([48., 32., 200. - distance])
}

fn off(one: &[[u8; 4]], other: &[[u8; 4]]) -> u8 {
    let parts = one.iter().flatten().zip(other.iter().flatten());
    parts.map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

/// It is far out of focus then, and one can still see on which side something
/// stands.
#[test]
fn a_plane_can_pass_right_by_an_open_lens() {
    let mut items = Items::default();
    let left = rect([-1e5; 2], [3., 1e5]);
    items.push(Place::HERE, drawing(left, plain(color(1., 1., 1., 1.))));
    let mut painter = painter();
    for distance in [60., 20., 5., 1.5] {
        let lens = open(40.);
        let view = View {
            background: None,
            ..view(lens, vec![(ahead(distance), items.clone())])
        };
        let painted = paint(&mut painter, &view.picture(), Quality::Finished);
        for (at, pixel) in painted.iter().enumerate() {
            // How much of the opening lies to the left of the edge, as this
            // pixel sees it.
            let aside = ((at % 96) as f64 + 0.5 - 48.) / lens.projection;
            let edge = (3. - distance * aside) / (1. - distance / lens.focus);
            let edge = (edge / lens.radius).clamp(-1., 1.);
            let part = edge * (1. - edge * edge).sqrt() + edge.asin();
            let covered = 0.5 + part / std::f64::consts::PI;
            let off = f64::from(pixel[3]) / 255. - covered;
            assert!(off.abs() < 0.03, "{distance}: {off} at {at}");
        }
    }
}

/// With little room it is painted smaller, and nobody can tell.
#[test]
fn a_blurred_plane_can_be_painted_smaller() {
    for distance in [30., 12.] {
        let pose = ahead(distance);
        let position = [
            pose.position[0] - 30.,
            pose.position[1] - 20.,
            pose.position[2],
        ];
        let picture = view(open(40.), vec![(Pose::at(position), dark())]).picture();
        let [whole, smaller] = [8_650_000, 60_000].map(|room| {
            let painted = painter().paint_within(&picture, Quality::Finished, room);
            bytes(&painted.unwrap())
        });
        let off = off(&whole, &smaller);
        assert!(off <= 4, "{distance}: {off}");
    }
}

/// A scene with planes stands on a plane of its own.
#[test]
fn a_plane_can_show_other_planes() {
    let mut painter = painter();
    for inner in [
        lens(),
        open(8.),
        Lens {
            focus: 60.,
            ..open(20.)
        },
    ] {
        let inner = view(inner, crossing()).picture();
        let mut items = Items::default();
        items.push(Place::HERE, Kind::Scene(Shared::new(inner.scene.clone())));
        let outer = view(lens(), vec![(Pose::at([0.; 3]), items)]).picture();
        let [one, other] = [&inner, &outer].map(|it| paint(&mut painter, it, Quality::Finished));
        let off = off(&one, &other);
        assert!(off <= 30, "{off}");
    }
}
