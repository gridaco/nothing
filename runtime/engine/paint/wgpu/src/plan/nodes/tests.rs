use super::*;
use nothing_picture::{
    Behind, Color, Content, Drawing, Fill, Grid, Group, Items, Kind, Mask, Merged, Outline,
    Picture, Place, Rule, Shape, Shared, Trace, Verb,
};
use std::sync::Arc;

const WINDOW: Block = Block {
    min: [0; 2],
    size: [100; 2],
};

fn drawing(outline: Shared<Outline>, blend: Blend) -> Kind {
    let color = Color {
        red: 1.,
        green: 0.,
        blue: 0.,
        alpha: 1.,
    };
    Kind::Drawing(Drawing {
        shape: Shape::Outline(outline),
        inks: vec![Ink {
            fill: Fill::Color(color),
            blend,
        }],
    })
}

fn shape([x, y]: [f64; 2], blend: Blend) -> Kind {
    let square = Outline::Box {
        bounds: Bounds {
            min: [x, y],
            max: [x + 10., y + 10.],
        },
        radii: [[0.; 2]; 4],
    };
    drawing(Shared::new(square), blend)
}

/// A group with some shapes in it.
fn group(about: Group, inside: &[Kind]) -> Items {
    let mut items = Items::default();
    let open = items.open();
    for kind in inside {
        items.push(Place::HERE, kind.clone());
    }
    items.close(open, Place::HERE, about);
    items
}

fn listed<T>(items: Items, window: Block, look: impl FnOnce(&[Node<'_>]) -> T) -> T {
    let picture = Picture::of([100; 2], items);
    look(
        Nodes::new(Subject::Picture(&picture), window, &mut Cuts::default())
            .whole()
            .nodes,
    )
}

fn sheet() -> Mesh {
    let corners = vec![[0.; 2], [20., 0.], [0., 20.]];
    let grid = Grid::new(corners.clone(), vec![[0, 1, 2]]).unwrap();
    Mesh::new(Shared::new(grid), corners).unwrap()
}

#[test]
fn a_group_gets_an_image_only_when_it_needs_one() {
    let normal = |at| shape(at, Blend::Normal);
    let apart = [normal([0.; 2]), normal([30., 0.])];
    let twice = [normal([0.; 2]), normal([5.; 2])];
    let mixes = [normal([0.; 2]), shape([5.; 2], Blend::Screen)];
    let plain = Group::default;
    let part = || Group {
        opacity: 0.5,
        ..plain()
    };
    let merged = |blend, effects| Group {
        merged: Some(Merged { effects, blend }),
        ..plain()
    };
    let blur = vec![Effect::Blur { sigma: 2. }];
    let clipped = Group {
        clip: Some(Clip {
            by: vec![Bent {
                image: Pixels::new(
                    [1; 2],
                    nothing_picture::Format::Color(nothing_picture::Alpha::Opaque),
                    Arc::new(vec![255; 4]),
                )
                .unwrap()
                .into(),
                mesh: sheet(),
            }],
            inverted: false,
        }),
        ..plain()
    };
    let masked = Group {
        mask: Some(Mask::Silhouette(sheet())),
        ..plain()
    };
    for (number, (about, inside, own)) in [
        (plain(), &twice, false),
        (plain(), &mixes, false),
        (masked, &mixes, false),
        (part(), &apart, false),
        (part(), &twice, true),
        (merged(Blend::Normal, Vec::new()), &twice, false),
        (merged(Blend::Normal, Vec::new()), &mixes, true),
        (merged(Blend::Multiply, Vec::new()), &apart, false),
        (merged(Blend::Multiply, Vec::new()), &twice, true),
        // The image of its effects is all it needs.
        (merged(Blend::Multiply, blur), &mixes, false),
        (clipped, &apart, true),
    ]
    .into_iter()
    .enumerate()
    {
        let found = listed(group(about, inside), WINDOW, |nodes| nodes[1].own);
        assert_eq!(found, own, "case {number}");
    }
}

/// The triangles of all shapes that a window shows.
fn cut(picture: &Picture, window: Block, cuts: &mut Cuts) -> Vec<crate::cut::Shape> {
    let nodes = Nodes::new(Subject::Picture(picture), window, cuts);
    let shapes = nodes
        .whole()
        .nodes
        .iter()
        .filter_map(|node| match &node.what {
            What::Shape { shape, .. } => Some(shape.clone()),
            _ => None,
        });
    shapes.collect()
}

#[test]
fn only_the_picture_decides_how_an_outline_is_cut() {
    // Boxes in a row, each one unit wide and one unit from the next.
    let row = || {
        let corners = (0..2000).flat_map(|at| {
            let left = at as f32 * 2.;
            [[left, 0.], [left + 1., 0.], [left + 1., 1.], [left, 1.]]
        });
        let verbs = [Verb::Move, Verb::Line, Verb::Line, Verb::Line].repeat(2000);
        let trace = Trace::new(verbs, corners.collect(), Vec::new(), Rule::NonZero);
        Shared::new(Outline::Trace(trace.unwrap()))
    };
    // Two of them, and nearly the same part of both can be seen.
    let two = |rows: [Shared<Outline>; 2]| {
        let mut items = Items::default();
        for (row, left) in rows.into_iter().zip([5000., 5040.]) {
            let place = Place::scaled([10.; 2]).moved([-left, 0.]);
            items.push(place, drawing(row, Blend::Normal));
        }
        Picture::of([100; 2], items)
    };
    let one = row();
    let shared = two([one.clone(), one]);
    let mut cuts = Cuts::default();
    let whole = cut(&shared, WINDOW, &mut cuts);
    let apart = cut(&two([row(), row()]), WINDOW, &mut Cuts::default());
    assert_eq!((whole.len(), apart.len()), (2, 2));
    assert!((whole.iter().zip(&apart)).all(|(one, other)| one.get() == other.get()));
    // Each window of it takes the same triangles.
    let half = Block {
        min: [50, 0],
        size: [50, 100],
    };
    let half = cut(&shared, half, &mut cuts);
    assert_eq!(half.len(), 2);
    assert!((whole.iter().zip(&half)).all(|(one, other)| Arc::ptr_eq(one, other)));
}

#[test]
fn what_nobody_sees_is_left_out() {
    let mut items = Items::default();
    items.push(Place::HERE, shape([5.; 2], Blend::Normal));
    items.push(Place::HERE, shape([120., 5.], Blend::Normal));
    let hidden = items.open();
    items.push(Place::HERE, shape([5.; 2], Blend::Normal));
    let nothing = Group {
        opacity: 0.,
        ..Group::default()
    };
    items.close(hidden, Place::HERE, nothing);
    assert_eq!(listed(items.clone(), WINDOW, |nodes| nodes.len()), 2);
    // A window sees less.
    let window = Block {
        min: [50; 2],
        size: [10; 2],
    };
    assert_eq!(listed(items, window, |nodes| nodes.len()), 1);
    // A shadow from outside can fall into the picture.
    let shadow = nothing_picture::Shadow {
        sigma: 1.,
        offset: [-30., 0.],
        color: Color {
            red: 0.,
            green: 0.,
            blue: 0.,
            alpha: 1.,
        },
    };
    let about = Group {
        merged: Some(Merged {
            effects: vec![Effect::DropShadow(shadow)],
            blend: Blend::Normal,
        }),
        ..Group::default()
    };
    let items = group(about, &[shape([120., 5.], Blend::Normal)]);
    listed(items, WINDOW, |nodes| {
        let [_, group, shape] = nodes else {
            panic!("a scene, a group and a shape");
        };
        assert_eq!(shape.area.min, [120., 5.]);
        // It is softened by three pixels, and one more lies around it.
        assert_eq!((group.area.min, group.area.max), ([86., 1.], [100., 19.]));
    });
}

#[test]
fn glass_shows_what_stands_beyond_the_edge() {
    let behind = |within| Group {
        behind: Some(Behind { sigma: 4., within }),
        ..Group::default()
    };
    let inside = nothing_picture::Scene {
        extent: [80.; 2],
        background: None,
        effects: Vec::new(),
        content: Content::Flat {
            view: Place::HERE,
            items: group(behind(None), &[shape([5.; 2], Blend::Normal)]),
        },
    };
    let mut items = Items::default();
    let left = Place {
        across: [1., 0., -40.],
        down: [0., 1., 0.],
    };
    items.push(left, Kind::Scene(Shared::new(inside)));
    listed(items, WINDOW, |nodes| {
        // Of the scene, a part to the left of the picture is needed too.
        assert_eq!(nodes[1].seen.min, [-13., 0.]);
        assert_eq!(nodes[1].seen.max, [40., 80.]);
        assert_eq!(nodes[2].softened, nodes[1].seen);
    });
}

#[test]
fn a_shape_with_two_corners_covers_nothing() {
    let line = Trace::new(
        vec![Verb::Move, Verb::Line],
        vec![[0.; 2], [50.; 2]],
        Vec::new(),
        Rule::NonZero,
    );
    let Kind::Drawing(mut drawing) = shape([0.; 2], Blend::Normal) else {
        unreachable!();
    };
    drawing.shape = Shape::Outline(Shared::new(Outline::Trace(line.unwrap())));
    let mut items = Items::default();
    items.push(Place::HERE, Kind::Drawing(drawing));
    assert!(listed(items, WINDOW, |nodes| nodes[1].area.is_empty()));
}
