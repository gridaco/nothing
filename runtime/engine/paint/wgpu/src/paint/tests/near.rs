//! Planes that would take huge images: right in front of an open lens, very far
//! away, and on other planes.
use super::{
    space::{SIZE, View, crossing, dark, lens, open, turned, view},
    *,
};
use nothing_picture::{Behind, Lens, Pose};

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
            let painted = squeezed(&mut painter(), &picture, Quality::Finished, room);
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

/// Each of them starts right in front of an open lens and ends at the horizon,
/// so its far end hardly takes any of the picture.
#[test]
fn many_planes_can_go_to_the_horizon() {
    let floor = Pose {
        position: [0., 80., 0.],
        axes: [[1., 0., 0.], [0., 0., -1.], [0., -1., 0.]],
    };
    let lane = |number: i32| {
        let left = (number * 12) as f32;
        let shape = rect([left, -190.], [left + 6., 1e6]);
        drawing(shape, plain(color(1., 1., 1., 1.)))
    };
    let lanes = -12..20;
    let mut together = Items::default();
    for number in lanes.clone() {
        together.push(Place::HERE, lane(number));
    }
    let alone = lanes.map(|number| {
        let mut items = Items::default();
        items.push(Place::HERE, lane(number));
        (floor, items)
    });
    let mut painter = painter();
    let [one, many] = [vec![(floor, together)], alone.collect()].map(|planes| {
        let lens = Lens {
            far: 1e6,
            ..open(20.)
        };
        let picture = view(lens, planes).picture();
        paint(&mut painter, &picture, Quality::Finished)
    });
    let off = off(&one, &many);
    assert!(off <= 8, "{off}");
}

/// Glass reads things that no ray meets, far beside what the picture shows.
#[test]
fn a_plane_can_hold_glass_that_reads_far() {
    let mut items = Items::default();
    for line in -40..40 {
        let at = (line * 40) as f32;
        let line = rect([at, -4000.], [at + 20., 4000.]);
        items.push(Place::HERE, drawing(line, plain(color(1., 1., 1., 1.))));
    }
    let glass = Group {
        behind: Some(Behind {
            sigma: 400.,
            within: None,
        }),
        ..Group::default()
    };
    let group = items.open();
    items.close(group, Place::HERE, glass);
    let floor = turned([48., 50., 150.], 0., 80.);
    let view = View {
        background: Some(color(0., 0., 0., 1.)),
        ..view(lens(), vec![(floor, items)])
    };
    let painted = paint(&mut painter(), &view.picture(), Quality::Finished);
    // Half of what is there is white, and all of it is equally far away.
    for row in painted.chunks(SIZE[0] as usize).skip(48) {
        let even = row.iter().all(|&[red, ..]| red.abs_diff(128) <= 2);
        assert!(even, "{row:?}");
    }
}
