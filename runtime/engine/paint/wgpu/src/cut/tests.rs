use super::*;
use nothing_picture::{Rule, Trace, Verb};
use std::collections::HashMap;

/// The same numbers every time.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963);
        self.0 >> 33
    }

    fn below(&mut self, end: u64) -> u64 {
        self.next() % end
    }
}

fn trace(contours: &[Vec<[f32; 2]>], rule: Rule) -> Outline {
    let mut verbs = Vec::new();
    for contour in contours {
        verbs.push(Verb::Move);
        verbs.extend(contour.iter().skip(1).map(|_| Verb::Line));
        verbs.push(Verb::Close);
    }
    Outline::Trace(Trace::new(verbs, contours.concat(), Vec::new(), rule).unwrap())
}

/// How often lines run around a point, clockwise.
fn around(contours: &[Vec<[f32; 2]>], [x, y]: [f64; 2]) -> i32 {
    let mut turns = 0;
    for contour in contours {
        for (at, from) in contour.iter().enumerate() {
            let to = contour[(at + 1) % contour.len()];
            let [[ax, ay], [bx, by]] = [*from, to].map(|point| point.map(f64::from));
            if (ay <= y) != (by <= y) && ax + (y - ay) / (by - ay) * (bx - ax) > x {
                turns += if by > ay { 1 } else { -1 };
            }
        }
    }
    turns
}

fn doubled([a, b, c]: [[f32; 2]; 3]) -> f64 {
    let [a, b, c] = [a, b, c].map(|point| point.map(f64::from));
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn covers(triangle: [[f32; 2]; 3], point: [f64; 2]) -> bool {
    let sides = [0, 1, 2].map(|at| {
        let [a, b] = [triangle[at], triangle[(at + 1) % 3]].map(|point| point.map(f64::from));
        (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0])
    });
    sides.iter().all(|&side| side > 0.) || sides.iter().all(|&side| side < 0.)
}

fn cut(contours: &[Vec<[f32; 2]>], rule: Rule, near: Option<Bounds>) -> Vec<[[f32; 2]; 3]> {
    let cut = Cut::new(&trace(contours, rule), 0.01, near);
    cut.corners.as_chunks().0.to_vec()
}

/// How far a point is from the nearest line of an outline.
fn from_outline(contours: &[Vec<[f32; 2]>], [x, y]: [f64; 2]) -> f64 {
    let mut nearest = f64::INFINITY;
    for contour in contours {
        for (at, from) in contour.iter().enumerate() {
            let to = contour[(at + 1) % contour.len()];
            let [[ax, ay], [bx, by]] = [*from, to].map(|point| point.map(f64::from));
            let square = (bx - ax).powi(2) + (by - ay).powi(2);
            let along = ((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / square.max(1e-30);
            let along = along.clamp(0., 1.);
            let off = [ax + (bx - ax) * along - x, ay + (by - ay) * along - y];
            nearest = nearest.min(off[0].hypot(off[1]));
        }
    }
    nearest
}

/// The sides that only one triangle has. Inside a shape, two share each of
/// them, unless a corner stands on the side of another triangle.
fn outer(triangles: &[[[f32; 2]; 3]]) -> Vec<[[f64; 2]; 2]> {
    let mut sides = HashMap::<[[u32; 2]; 2], i32>::new();
    for triangle in triangles {
        let clockwise = doubled(*triangle) > 0.;
        for at in 0..3 {
            let (a, b) = (triangle[at], triangle[(at + 1) % 3]);
            let (a, b) = if clockwise { (a, b) } else { (b, a) };
            let bits = |point: [f32; 2]| point.map(f32::to_bits);
            *sides.entry([bits(a), bits(b)]).or_default() += 1;
            *sides.entry([bits(b), bits(a)]).or_default() -= 1;
        }
    }
    let outer = sides.into_iter().filter(|(_, count)| *count > 0);
    let numbers = |bits: [u32; 2]| bits.map(|bits| f64::from(f32::from_bits(bits)));
    outer.map(|(side, _)| side.map(numbers)).collect()
}

/// All that ends, ends at the outline.
fn leaves_no_gap(
    contours: &[Vec<[f32; 2]>],
    rule: Rule,
    triangles: &[[[f32; 2]; 3]],
    area: &Bounds,
) {
    for [a, b] in outer(triangles) {
        let middle = [0, 1].map(|axis| (a[axis] + b[axis]) / 2.);
        let away =
            (0..2).any(|axis| middle[axis] < area.min[axis] || middle[axis] > area.max[axis]);
        assert!(
            away || from_outline(contours, middle) < 1e-5,
            "a gap from {a:?} to {b:?} by {rule:?} in {contours:?}"
        );
    }
}

/// Look at points between two corners.
fn check(contours: &[Vec<[f32; 2]>], area: Bounds, near: Option<Bounds>, dice: &mut Dice) {
    for rule in [Rule::NonZero, Rule::EvenOdd] {
        let triangles = cut(contours, rule, near);
        for _ in 0..40 {
            let point = [0, 1].map(|axis| {
                let part = dice.next() as f64 / f64::from(1_u32 << 31);
                area.min[axis] + (area.max[axis] - area.min[axis]) * part
            });
            let turns = around(contours, point);
            let inside = match rule {
                Rule::NonZero => turns != 0,
                Rule::EvenOdd => turns % 2 != 0,
            };
            // A point this close to a line may fall on either side of it.
            let beside_a_line = [[1e-5, 0.], [-1e-5, 0.], [0., 1e-5], [0., -1e-5]]
                .iter()
                .any(|[x, y]| around(contours, [point[0] + x, point[1] + y]) != turns);
            let covering = triangles.iter().filter(|it| covers(**it, point)).count();
            assert!(
                beside_a_line || covering == usize::from(inside),
                "{covering} triangles cover {point:?} by {rule:?}: {contours:?}"
            );
        }
        leaves_no_gap(contours, rule, &triangles, &area);
    }
}

fn square(min: f64, max: f64) -> Bounds {
    Bounds {
        min: [min; 2],
        max: [max; 2],
    }
}

#[test]
fn a_box_takes_two_triangles() {
    let bounds = Bounds {
        min: [1., 2.],
        max: [5., 4.],
    };
    let radii = [[0.; 2]; 4];
    let cut = Cut::new(&Outline::Box { bounds, radii }, 0.01, None);
    assert_eq!(cut.corners.len(), 6);
    assert_eq!(cut.bounds, bounds);
}

#[test]
fn what_is_inside_is_covered_once() {
    // Corners on a small grid make sides that meet, touch and lie on each
    // other, which is where cutting goes wrong.
    for (grid, contours) in [(4, 1), (6, 2), (12, 3), (1 << 20, 2)] {
        let mut dice = Dice(grid + contours);
        for _ in 0..100 {
            let made: Vec<Vec<_>> = (0..contours)
                .map(|_| {
                    let corners = 3 + dice.below(7);
                    let mut corner =
                        || [0; 2].map(|_| dice.below(grid + 1) as f32 * 10. / grid as f32);
                    (0..corners).map(|_| corner()).collect()
                })
                .collect();
            check(&made, square(0., 10.), None, &mut dice);
            // Farther out anything may be there.
            let near = square(3., 6.);
            check(&made, near, Some(near), &mut dice);
        }
    }
}

#[test]
fn many_sides_that_all_cross_are_cut_too() {
    let mut dice = Dice(7);
    let wild: Vec<_> = (0..120)
        .map(|_| [0; 2].map(|_| dice.below(1 << 20) as f32 / 1e4))
        .collect();
    check(&[wild], square(0., 100.), None, &mut dice);
    // A star whose sides cross in one point.
    let star = (0..40).flat_map(|spoke| {
        let angle = spoke as f32 * std::f32::consts::PI / 40.;
        let (y, x) = angle.sin_cos();
        [
            [50. + 40. * x, 50. + 40. * y],
            [50. - 40. * x, 50. - 40. * y],
        ]
    });
    check(&[star.collect()], square(0., 100.), None, &mut dice);
}

/// Far from zero the corners are rounded by whole pixels.
#[test]
fn triangles_end_where_the_lines_say() {
    let mut dice = Dice(5);
    let mut farthest = 0_f64;
    for far in [0., 3e3, 9e6] {
        for _ in 0..300 {
            let point = |_| [(); 2].map(|()| far + dice.below(4000) as f32 / 40.);
            let contour: Vec<_> = (0..7).map(point).collect();
            let cut = Cut::new(&trace(&[contour], Rule::EvenOdd), 0.01, None);
            let lines: Vec<_> = cut.lines().map(|line| line.to_vec()).collect();
            for end in outer(cut.corners.as_chunks().0).concat() {
                let off = from_outline(&lines, end);
                assert!(off <= cut.astray(), "{end:?} is {off} away from {lines:?}");
                farthest = farthest.max(off);
            }
        }
    }
    assert!(farthest > 0.2, "{farthest}");
}

#[test]
fn the_area_of_a_circle_comes_out() {
    let circle = Outline::Ellipse(Bounds {
        min: [0.; 2],
        max: [200.; 2],
    });
    let cut = Cut::new(&circle, 0.01, None);
    let area: f64 = cut
        .corners
        .as_chunks()
        .0
        .iter()
        .map(|it| doubled(*it).abs() / 2.)
        .sum();
    let circle = std::f64::consts::PI * 100. * 100.;
    // Lines inside a circle leave out less than a hundredth all around.
    assert!(area < circle && circle - area < 0.01 * 200. * std::f64::consts::PI);
}

#[test]
fn an_empty_outline_leaves_nothing() {
    for contours in [
        vec![],
        vec![vec![[1., 1.]]],
        vec![vec![[1., 1.], [5., 1.], [3., 1.]]],
    ] {
        assert!(cut(&contours, Rule::NonZero, None).is_empty());
    }
}
