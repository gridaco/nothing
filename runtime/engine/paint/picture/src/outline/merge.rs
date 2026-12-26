//! One shape from several.
//!
//! The curves of the result are parts of those that went in. A contour that no
//! other one crosses stays as it was drawn.
mod group;
mod strand;
mod sweep;

use super::{Contour, Curve, Outline, Pen, Rule, curve::back};
use crate::vector::{Point, length, minus};
use group::{Edge, Group, groups};
use strand::{Strand, share};
use sweep::{Course, Run, Sweep};

/// How shapes are put together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merge {
    /// What is in any of them.
    Union,
    /// What is in all of them.
    Intersection,
    /// What is in the first one and in none of the others.
    Subtraction,
    /// What is in an odd number of them.
    Exclusion,
}

impl Outline {
    /// The edge of what several shapes make together. A shape that is left open
    /// counts as if a line closed it.
    pub fn merged(shapes: &[&Self], how: Merge) -> Self {
        let edges = edges(shapes);
        let mut found = Vec::new();
        for group in groups(&edges) {
            merge(&edges, &group, shapes, how, Course::Straight, &mut found);
        }
        // A closed shape that nothing touches stays what it is.
        let mut whole: Vec<usize> = (found.iter())
            .filter_map(|ring| match ring {
                Ring::Whole { edge, .. } => Some(*edge),
                Ring::New(_) => None,
            })
            .collect();
        whole.sort_unstable();
        if whole.len() == found.len()
            && let Some(shape) = whole.first().map(|edge| edges[*edge].shape)
            && whole.iter().all(|edge| edges[*edge].is_closed)
            && (0..edges.len())
                .filter(|edge| edges[*edge].shape == shape)
                .eq(whole)
        {
            return shapes[shape].clone();
        }
        let mut pen = Pen::default();
        for ring in &found {
            pen.ring(match ring {
                Ring::Whole { edge, .. } => &edges[*edge].curves,
                Ring::New(curves) => curves,
            });
        }
        Self::Trace(pen.finish(Rule::EvenOdd))
    }

    /// The edge of what is inside, as closed contours that touch each other at
    /// most. What is inside lies to the right of each.
    pub fn rings(&self) -> Vec<Contour> {
        let mut edges = edges(&[self]);
        let mut found = Vec::new();
        for group in groups(&edges) {
            let course = Course::Around;
            merge(&edges, &group, &[self], Merge::Union, course, &mut found);
        }
        let rings = found.into_iter().map(|ring| match ring {
            Ring::New(curves) => curves,
            Ring::Whole { edge, is_back } => {
                let curves = std::mem::take(&mut edges[edge].curves);
                if is_back { back(&curves) } else { curves }
            }
        });
        rings
            .filter_map(|curves| Contour::new(curves, true))
            .collect()
    }
}

/// All that several shapes draw.
fn edges(shapes: &[&Outline]) -> Vec<Edge> {
    let mut edges = Vec::new();
    for (shape, outline) in shapes.iter().enumerate() {
        let contours = outline.contours().into_iter();
        edges.extend(contours.filter_map(|contour| Edge::new(contour, shape)));
    }
    edges
}

/// A contour of the result.
enum Ring {
    /// One that went in, by its number. It may have been found the other way
    /// around.
    Whole {
        edge: usize,
        is_back: bool,
    },
    New(Vec<Curve>),
}

/// In which of some shapes a point lies, while it crosses their edges.
#[derive(Clone)]
struct Inside {
    how: Merge,
    /// How often each one runs around it, and what counts as inside.
    shapes: Vec<(i32, Rule)>,
    count: usize,
}

impl Inside {
    fn is_in(&self, shape: usize) -> bool {
        match self.shapes[shape] {
            (winding, Rule::NonZero) => winding != 0,
            (winding, Rule::EvenOdd) => winding % 2 != 0,
        }
    }

    fn cross(&mut self, shape: usize, winding: i32) {
        self.count -= usize::from(self.is_in(shape));
        self.shapes[shape].0 += winding;
        self.count += usize::from(self.is_in(shape));
    }

    fn is_kept(&self) -> bool {
        match self.how {
            Merge::Union => self.count > 0,
            Merge::Intersection => self.count == self.shapes.len(),
            Merge::Subtraction => self.count == 1 && self.is_in(0),
            Merge::Exclusion => !self.count.is_multiple_of(2),
        }
    }
}

/// Merge contours that touch each other.
fn merge(
    edges: &[Edge],
    group: &Group,
    shapes: &[&Outline],
    how: Merge,
    course: Course,
    found: &mut Vec<Ring>,
) {
    let around = group.around.iter().map(|(shape, _)| *shape);
    let mut members: Vec<usize> = (group.edges.iter().map(|edge| edges[*edge].shape))
        .chain(around)
        .collect();
    members.sort_unstable();
    members.dedup();
    let can_be_kept = match how {
        Merge::Union | Merge::Exclusion => true,
        Merge::Intersection => members.len() == shapes.len(),
        Merge::Subtraction => members[0] == 0,
    };
    if !can_be_kept {
        return;
    }
    let tiny = group.tiny;
    let member = |shape: usize| members.partition_point(|member| *member < shape);
    // Which contour each curve belongs to, and which member of the group.
    let mut curves: Vec<(Curve, usize, usize)> = Vec::new();
    let mut next = Vec::new();
    for &edge in &group.edges {
        let member = member(edges[edge].shape);
        let first = curves.len();
        curves.extend((edges[edge].curves.iter()).map(|curve| (*curve, edge, member)));
        next.extend(first + 1..curves.len());
        next.push(first);
    }
    let strands: Vec<Strand> = (curves.iter().enumerate())
        .flat_map(|(number, (curve, ..))| Strand::of(curve, number))
        .collect();
    // What lies above all of them.
    let mut outside = Inside {
        how,
        shapes: members
            .iter()
            .map(|shape| (0, shapes[*shape].rule()))
            .collect(),
        count: 0,
    };
    for (shape, winding) in &group.around {
        outside.cross(member(*shape), *winding);
    }
    let mut here = outside.clone();
    // Their edge runs where what is kept isn't as it is outside of them.
    let sweep = Sweep::new(&strands, &next, tiny, |strand| {
        if let Some(strand) = strand {
            let strand = &strands[strand];
            here.cross(
                curves[strand.of].2,
                if strand.runs_right() { 1 } else { -1 },
            );
        } else {
            here.clone_from(&outside);
        }
        here.is_kept() != outside.is_kept()
    });
    // The curves that have strands, one contour after another.
    let mut drawn: Vec<usize> = strands.iter().map(|strand| strand.of).collect();
    drawn.dedup();
    for mut ring in sweep.rings(course) {
        if course == Course::Around && outside.is_kept() {
            // What it ran around isn't kept, but a hole in what is.
            ring.reverse();
            ring.iter_mut().for_each(Run::turn);
        }
        let parts = parts(&ring, &strands);
        found.push(match whole(&parts, &curves, &drawn, tiny) {
            Some(edge) => Ring::Whole {
                edge,
                is_back: parts[0].shares != [0., 1.],
            },
            None => Ring::New(drawn_again(&parts, &curves, tiny)),
        });
    }
}

/// A part of a curve that went in.
#[derive(Clone, Copy)]
struct Part {
    curve: usize,
    /// It runs from the first one to the second one.
    shares: [f64; 2],
    ends: [Point; 2],
}

impl Part {
    fn runs_on(&self, next: &Self) -> bool {
        self.curve == next.curve
            && self.shares[1] == next.shares[0]
            && (self.shares[0] < self.shares[1]) == (next.shares[0] < next.shares[1])
    }
}

fn parts(ring: &[Run], strands: &[Strand]) -> Vec<Part> {
    let mut parts: Vec<Part> = Vec::new();
    for run in ring {
        let strand = &strands[run.strand];
        let shares = [run.from, run.to].map(|x| share(&strand.curve, x));
        let [left, right] = strand.shares;
        let next = Part {
            curve: strand.of,
            shares: shares.map(|share| left * (1. - share) + right * share),
            ends: shares.map(|share| strand.curve.at(share)),
        };
        match parts.last_mut() {
            Some(last) if last.runs_on(&next) => {
                last.shares[1] = next.shares[1];
                last.ends[1] = next.ends[1];
            }
            _ => parts.push(next),
        }
    }
    if let [first, .., last] = &mut parts[..]
        && last.runs_on(first)
    {
        first.shares[0] = last.shares[0];
        first.ends[0] = last.ends[0];
        parts.pop();
    }
    parts
}

/// The contour that a ring is all of. It is drawn again the way it was, not the
/// way the ring runs.
fn whole(
    parts: &[Part],
    curves: &[(Curve, usize, usize)],
    drawn: &[usize],
    tiny: f64,
) -> Option<usize> {
    let edge = curves[parts[0].curve].1;
    let first = drawn.partition_point(|curve| curves[*curve].1 < edge);
    let count = (drawn[first..].iter())
        .take_while(|curve| curves[**curve].1 == edge)
        .count();
    let drawn = &drawn[first..first + count];
    let start = drawn.iter().position(|curve| *curve == parts[0].curve)?;
    let runs_forth = parts[0].shares == [0., 1.];
    let is_all = parts.len() == count
        && parts.iter().enumerate().all(|(number, part)| {
            let along = if runs_forth { number } else { count - number };
            part.curve == drawn[(start + along) % count]
                && part.shares == if runs_forth { [0., 1.] } else { [1., 0.] }
        });
    // Lines that run up and down and up again enclose nothing.
    let mut upright: f64 = (curves.iter().filter(|(_, of, _)| *of == edge))
        .map(|(curve, ..)| minus(curve.end(), curve.start()))
        .filter(|step| step[0] == 0.)
        .map(length)
        .sum();
    for (number, part) in parts.iter().enumerate() {
        let next = &parts[(number + 1) % parts.len()];
        upright -= length(minus(next.ends[0], part.ends[1]));
    }
    (is_all && upright.abs() <= tiny).then_some(edge)
}

/// The curves of a ring, with a line wherever it runs up or down between them.
fn drawn_again(parts: &[Part], curves: &[(Curve, usize, usize)], tiny: f64) -> Vec<Curve> {
    let count = parts.len();
    // Where two of them meet, one point is both.
    let joints: Vec<Option<Point>> = (0..count)
        .map(|number| {
            let [before, after] = [&parts[number], &parts[(number + 1) % count]];
            let [end, start] = [before.ends[1], after.ends[0]];
            let is_end = |share: f64| share == 0. || share == 1.;
            let is_joint = length(minus(start, end)) <= 4. * tiny;
            is_joint.then(|| {
                if is_end(before.shares[1]) {
                    end
                } else if is_end(after.shares[0]) {
                    start
                } else {
                    [0, 1].map(|axis| (end[axis] + start[axis]) / 2.)
                }
            })
        })
        .collect();
    // It begins where the first curve that went in begins, or as near to that
    // as there is one.
    let first = (0..count).min_by_key(|number| {
        let part = &parts[*number];
        let is_cut = part.shares[0] != 0. && part.shares[0] != 1.;
        (is_cut, part.curve + usize::from(part.shares[0] == 1.))
    });
    let mut ring = Vec::with_capacity(count);
    for number in (0..count).map(|number| (first.unwrap_or(0) + number) % count) {
        let part = &parts[number];
        let start = joints[(number + count - 1) % count].unwrap_or(part.ends[0]);
        let end = joints[number].unwrap_or(part.ends[1]);
        let [from, to] = part.shares;
        ring.push(curves[part.curve].0.part(from, to).between(start, end));
        if joints[number].is_none() {
            ring.push(Curve::line(end, parts[(number + 1) % count].ends[0]));
        }
    }
    ring
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Bounds,
        outline::inside::crossings,
        vector::{away, right},
    };
    use std::f64::consts::{FRAC_1_SQRT_2, TAU};

    fn trace(rule: Rule, draw: impl FnOnce(&mut Pen)) -> Outline {
        let mut pen = Pen::default();
        draw(&mut pen);
        Outline::Trace(pen.finish(rule))
    }

    fn ring(points: &[Point]) -> Outline {
        trace(Rule::NonZero, |pen| {
            pen.start(points[0]);
            points[1..].iter().for_each(|&point| pen.line(point));
            pen.close();
        })
    }

    fn sharp(min: Point, max: Point) -> Outline {
        Outline::Box {
            bounds: Bounds { min, max },
            radii: [[0.; 2]; 4],
        }
    }

    fn circle([x, y]: Point, radius: f64) -> Outline {
        Outline::Ellipse(Bounds {
            min: [x - radius, y - radius],
            max: [x + radius, y + radius],
        })
    }

    /// The corners of each contour, from the first one that comes first.
    fn corners(outline: &Outline) -> Vec<Vec<Point>> {
        let contours = outline.contours().into_iter();
        let mut corners: Vec<Vec<Point>> = contours
            .map(|contour| {
                assert!(contour.is_closed);
                let mut points: Vec<Point> = contour.curves.iter().map(Curve::start).collect();
                let first = (0..points.len())
                    .min_by(|a, b| points[*a].partial_cmp(&points[*b]).unwrap())
                    .unwrap();
                points.rotate_left(first);
                points
            })
            .collect();
        corners.sort_by(|a, b| a.partial_cmp(b).unwrap());
        corners
    }

    const ALL: [Merge; 4] = [
        Merge::Union,
        Merge::Intersection,
        Merge::Subtraction,
        Merge::Exclusion,
    ];

    /// How often closed contours run around a point, clockwise.
    fn winding(rings: &[Contour], at: Point) -> i32 {
        let curves = rings.iter().flat_map(|ring| &ring.curves);
        curves.map(|curve| crossings(curve, at)).sum()
    }

    /// Whether a merged shape holds the points that it should, so many across
    /// and down, and its rings run around each of them once.
    fn check(shapes: &[&Outline], how: Merge, count: u32) {
        check_from([-9.77, -6.41], 121.8 / f64::from(count), shapes, how, count);
    }

    fn check_from(first: Point, step: f64, shapes: &[&Outline], how: Merge, count: u32) {
        let made = Outline::merged(shapes, how);
        let rings = made.rings();
        let truth = |at: Point| {
            let inside = shapes.iter().map(|shape| shape.holds(at));
            let count = inside.filter(|is_in| *is_in).count();
            match how {
                Merge::Union => count > 0,
                Merge::Intersection => count == shapes.len(),
                Merge::Subtraction => count == 1 && shapes[0].holds(at),
                Merge::Exclusion => count % 2 == 1,
            }
        };
        for row in 0..count {
            for column in 0..count {
                let at = [
                    first[0] + f64::from(column) * step,
                    first[1] + f64::from(row) * step,
                ];
                let is_in = truth(at);
                // On an edge a rounding decides.
                let is_clear = [[1e-4, 0.], [-1e-4, 0.], [0., 1e-4], [0., -1e-4]]
                    .iter()
                    .all(|off| truth([at[0] + off[0], at[1] + off[1]]) == is_in);
                if is_clear {
                    let found = (made.holds(at), winding(&rings, at));
                    let wanted = (is_in, i32::from(is_in));
                    assert_eq!(found, wanted, "{how:?} at {at:?}: {shapes:?}");
                }
            }
        }
    }

    #[test]
    fn two_boxes_make_what_they_should() {
        let [a, b] = [sharp([0., 0.], [4., 4.]), sharp([2., 1.], [6., 3.])];
        let made = ALL.map(|how| corners(&Outline::merged(&[&a, &b], how)));
        let notch = [[4., 1.], [2., 1.], [2., 3.], [4., 3.]];
        let union = vec![
            [0., 0.],
            [4., 0.],
            [4., 1.],
            [6., 1.],
            [6., 3.],
            [4., 3.],
            [4., 4.],
            [0., 4.],
        ];
        let mut rest = vec![[0., 0.], [4., 0.]];
        rest.extend(notch);
        rest.extend([[4., 4.], [0., 4.]]);
        assert_eq!(made[0], [union]);
        assert_eq!(made[1], [vec![[2., 1.], [4., 1.], [4., 3.], [2., 3.]]]);
        assert_eq!(made[2], [rest]);
        // Where they cross, both of their edges go straight on.
        assert_eq!(made[3], [&a, &b].map(|shape| corners(shape).remove(0)));
    }

    #[test]
    fn what_nothing_touches_stays_as_it_was_drawn() {
        let backward = ring(&[[20., 0.], [20., 9.], [30., 9.]]);
        let round = circle([5., 5.], 3.);
        let nothing = Outline::Trace(Pen::default().finish(Rule::NonZero));
        assert_eq!(Outline::merged(&[&round], Merge::Union), round);
        for empty in [&nothing, &sharp([5., 5.], [5., 5.])] {
            assert_eq!(Outline::merged(&[&round, empty], Merge::Union), round);
        }
        assert_eq!(
            Outline::merged(&[&round, &backward], Merge::Subtraction),
            round
        );
        assert_eq!(
            Outline::merged(&[&backward, &round], Merge::Subtraction),
            backward
        );
        let both = Outline::merged(&[&round, &backward], Merge::Union).contours();
        assert_eq!(both[0].start, round.contours()[0].start);
        assert_eq!(both[0].curves.len(), 4);
        assert_eq!(both[1], backward.contours()[0]);
        for how in ALL {
            assert_eq!(
                corners(&Outline::merged(&[&nothing, &nothing], how)).len(),
                0
            );
        }
        // Nothing is in both of them.
        let made = Outline::merged(&[&round, &backward], Merge::Intersection);
        assert!(made.contours().is_empty());
    }

    #[test]
    fn a_small_shape_in_a_huge_one_keeps_its_digits() {
        // Its sides run aslant, so the boxes around them hold the small one too.
        let huge = ring(&[[0., -2e7], [3e7, 1e7], [0., 4e7], [-2e7, 1e7]]);
        let small = sharp([0.25, 0.5], [0.265625, 0.53125]);
        let made = ALL.map(|how| Outline::merged(&[&huge, &small], how));
        assert_eq!(made[0], huge);
        assert_eq!(made[1], small);
        let both = [huge.contours(), small.contours()].concat();
        assert_eq!(made[2].contours(), both);
        assert_eq!(made[3].contours(), both);
    }

    #[test]
    fn what_only_looks_near_stays_out_of_a_group() {
        // The bend of the leaf points at a corner of the wedge in the plate, so
        // no straight gap lies between the two. It stays far away from both.
        let plate = ring(&[[104., 1.], [100., -4.], [76., 16.], [89., 40.]]);
        let rest = trace(Rule::NonZero, |pen| {
            pen.polygon([[100., 0.], [88., 38.], [90., 20.]]);
            pen.start([0., 62.]);
            pen.quad([88., 62.], [0., 38.]);
            pen.close();
        });
        for how in ALL {
            check(&[&plate, &rest], how, 60);
        }
    }

    #[test]
    fn a_ring_between_two_others_counts_even_a_hair_apart() {
        // It has many short lines, and both others have a few long curves.
        let lines = 720;
        let points = (0..lines).map(|line| {
            let turn = TAU * f64::from(line) / f64::from(lines);
            [turn.cos(), turn.sin()].map(|way| 50. + 40.002 * way)
        });
        let between = ring(&points.collect::<Vec<_>>());
        let [inner, outer] = [40., 40.004].map(|radius| circle([50., 50.], radius));
        for how in ALL {
            check(&[&inner, &between, &outer], how, 60);
        }
    }

    #[test]
    fn rings_in_rings_count_how_often_they_run_around() {
        // Two rings of each shape, one in the other, that run either way.
        let rings = |radii: [f64; 2], ways: usize, rule| {
            trace(rule, |pen| {
                for (number, radius) in radii.into_iter().enumerate() {
                    let ring = circle([50., 50.], radius).contours().remove(0).curves;
                    if ways >> number & 1 == 0 {
                        pen.ring(&ring);
                    } else {
                        pen.ring(&ring.iter().rev().map(Curve::back).collect::<Vec<_>>());
                    }
                }
            })
        };
        for number in 0..64 {
            let rule = |bit: usize| [Rule::NonZero, Rule::EvenOdd][number >> bit & 1];
            let shapes = [
                rings([40., 20.], number, rule(4)),
                rings([30., 10.], number >> 2, rule(5)),
            ];
            for how in ALL {
                check(&shapes.each_ref(), how, 20);
            }
        }
    }

    #[test]
    fn what_is_inside_lies_to_the_right_of_its_rings() {
        // Where its line crosses itself, a bow is two rings.
        let bow = |rule| {
            trace(rule, |pen| {
                pen.polygon([[10., 10.], [90., 90.], [90., 10.], [10., 90.]]);
            })
        };
        // Lines that run there and back hold nothing.
        let sprout = ring(&[[10., 50.], [90., 50.], [30., 50.], [30., 80.], [10., 80.]]);
        let shapes = [
            (bow(Rule::EvenOdd), 2),
            (bow(Rule::NonZero), 2),
            (sprout, 1),
            (circle([50., 50.], 30.), 1),
            (Outline::default(), 0),
        ];
        for (shape, count) in shapes {
            let rings = shape.rings();
            assert_eq!(rings.len(), count, "{shape:?}");
            for (number, share) in [0.2, 0.5, 0.8].into_iter().enumerate() {
                for ring in &rings {
                    let curve = &ring.curves[number % ring.curves.len()];
                    let way = curve.way(share).unwrap();
                    let beside = |far| away(curve.at(share), right(way), far);
                    assert!(shape.holds(beside(0.01)) && !shape.holds(beside(-0.01)));
                }
            }
        }
        // What nothing crosses keeps its curves, whichever way it was drawn.
        let square = [[10., 10.], [10., 90.], [90., 90.], [90., 10.]];
        let turned = ring(&square).rings();
        assert_eq!(turned[0].curves, back(&ring(&square).contours()[0].curves));
        check(&[&bow(Rule::EvenOdd)], Merge::Union, 40);
    }

    #[test]
    fn a_side_that_two_share_is_gone() {
        // One of them is off by a rounding.
        for off in [0., 5e-7, -5e-7] {
            let [a, b] = [sharp([0., 0.], [4., 4.]), sharp([4. + off, 0.], [9., 4.])];
            let made = corners(&Outline::merged(&[&a, &b], Merge::Union));
            assert_eq!(made.len(), 1, "{off}");
            assert!(
                made[0]
                    .iter()
                    .all(|[x, _]| *x < 0.1 || *x > 8.9 || (*x - 4.).abs() < 1e-5)
            );
            let made = Outline::merged(&[&a, &b], Merge::Intersection);
            assert!(made.contours().is_empty(), "{off}");
        }
        // So it is if it runs aslant.
        let [a, b] = [
            ring(&[[0., 0.], [3., 1.], [2., 5.]]),
            ring(&[[3., 1.], [7., 3.], [2., 5.]]),
        ];
        let made = corners(&Outline::merged(&[&a, &b], Merge::Union));
        assert_eq!(made, [vec![[0., 0.], [3., 1.], [7., 3.], [2., 5.]]]);
    }

    #[test]
    fn a_shape_twice_is_itself_or_nothing() {
        let shape = trace(Rule::NonZero, |pen| {
            pen.start([10., 10.]);
            pen.cubic([40., 0.], [60., 50.], [30., 60.]);
            pen.quad([0., 70.], [10., 10.]);
            pen.close();
        });
        let count = |how| Outline::merged(&[&shape, &shape], how).contours().len();
        assert_eq!(ALL.map(count), [1, 1, 0, 0]);
        let curves = shape.contours()[0].curves.clone();
        let made = Outline::merged(&[&shape, &shape], Merge::Union).contours();
        assert_eq!(made[0].curves, curves);
    }

    #[test]
    fn curves_stay_curves() {
        let [a, b] = [circle([10., 10.], 6.), circle([18., 10.], 6.)];
        let made = Outline::merged(&[&a, &b], Merge::Union).contours();
        assert_eq!(made.len(), 1);
        // Each circle keeps two quarters and a part of the other two.
        assert_eq!(made[0].curves.len(), 8);
        for curve in &made[0].curves {
            for step in 0..=8 {
                let [x, y] = curve.at(f64::from(step) / 8.);
                let away = [10., 18.].map(|middle: f64| ((x - middle).hypot(y - 10.) - 6.).abs());
                assert!(away[0].min(away[1]) < 1e-5);
            }
        }
        // They cross where they should.
        let high = 10. - 20_f64.sqrt();
        let crossing = made[0].curves.iter().map(Curve::start);
        let near = crossing.filter(|[x, y]| (x - 14.).hypot(y - high) < 1e-5);
        assert_eq!(near.count(), 1);
    }

    #[test]
    fn an_open_shape_is_closed_by_a_line() {
        let open = trace(Rule::NonZero, |pen| {
            pen.start([0., 0.]);
            pen.line([8., 0.]);
            pen.line([4., 6.]);
        });
        let made = Outline::merged(&[&open], Merge::Union);
        assert_eq!(corners(&made), [vec![[0., 0.], [8., 0.], [4., 6.]]]);
    }

    #[test]
    fn a_shape_that_overlaps_itself_has_one_edge() {
        let twice = |rule| {
            trace(rule, |pen| {
                for left in [0., 5.] {
                    pen.start([left, 0.]);
                    pen.line([left + 10., 0.]);
                    pen.line([left + 10., 10.]);
                    pen.line([left, 10.]);
                    pen.close();
                }
            })
        };
        let made = corners(&Outline::merged(&[&twice(Rule::NonZero)], Merge::Union));
        assert_eq!(made.len(), 1);
        let made = corners(&Outline::merged(&[&twice(Rule::EvenOdd)], Merge::Union));
        let [left, right] = [[0., 5.], [10., 15.]]
            .map(|[from, to]| vec![[from, 0.], [to, 0.], [to, 10.], [from, 10.]]);
        assert_eq!(made.len(), 2);
        assert_eq!(made[0], left);
        assert!(right.iter().all(|corner| made[1].contains(corner)));
    }

    #[test]
    fn shapes_that_only_touch_stay_two() {
        let [a, b] = [circle([10., 10.], 5.), circle([20., 10.], 5.)];
        let made = Outline::merged(&[&a, &b], Merge::Union).contours();
        assert_eq!(made.len(), 2);
        let made = Outline::merged(&[&a, &b], Merge::Intersection).contours();
        assert!(made.is_empty());
        // One in the other one, that touches it from inside.
        let [a, b] = [circle([10., 10.], 5.), circle([12., 10.], 3.)];
        let made = Outline::merged(&[&a, &b], Merge::Union).contours();
        assert_eq!(made.len(), 1);
    }

    #[test]
    fn edges_that_cross_halfway_are_cut_there() {
        let bow = trace(Rule::NonZero, |pen| {
            pen.start([0., 0.]);
            pen.quad([50., 75.], [50., 50.]);
            pen.close();
        });
        // At 37.5, in the middle of the side that it crosses.
        let boxed = sharp([25., 25.], [50., 50.]);
        check(&[&boxed, &bow], Merge::Union, 40);
    }

    #[test]
    fn a_cubic_can_be_steeper_than_its_points() {
        // It runs forward all the way, and its points don't.
        let steep = trace(Rule::NonZero, |pen| {
            pen.start([6.25, 18.75]);
            pen.cubic([56.25, 50.], [0., 31.25], [75., 56.25]);
            pen.close();
        });
        // It begins where the other one does, and crosses it on the way.
        let straight = ring(&[[6.25, 18.75], [100., 81.25], [100., 0.]]);
        for how in ALL {
            check(&[&steep, &straight], how, 40);
        }
    }

    #[test]
    fn edges_that_touch_can_change_places_there() {
        // Two of its curves have the same slope and the same bend where they
        // cross, at 62.5 and 50. Beside it they are a hair apart.
        let hook = trace(Rule::NonZero, |pen| {
            pen.start([100., 0.]);
            pen.quad([50., 100.], [50., 0.]);
            pen.quad([100., 100.], [0., 0.]);
            pen.close();
        });
        // So have these two, at 66.7 and 16.7.
        let bow = trace(Rule::NonZero, |pen| {
            pen.start([50., 25.]);
            pen.quad([75., 0.], [100., 50.]);
        });
        let waves = trace(Rule::EvenOdd, |pen| {
            pen.start([50., 100.]);
            pen.quad([50., 0.], [75., 25.]);
            pen.quad([75., 0.], [0., 50.]);
        });
        for how in ALL {
            check_from([57.51, 45.02], 0.11, &[&hook], how, 90);
            check_from([61.51, 11.52], 0.11, &[&bow, &waves], how, 90);
        }
    }

    #[test]
    fn edges_that_touch_halfway_keep_their_order() {
        let arch = trace(Rule::NonZero, |pen| {
            pen.start([75., 100.]);
            pen.quad([25., 100.], [0., 75.]);
            // It touches the side of the box in the middle of both.
            pen.quad([50., 25.], [100., 75.]);
            pen.close();
        });
        let boxed = sharp([25., 0.], [100., 50.]);
        for how in ALL {
            check(&[&arch, &boxed], how, 40);
        }
    }

    #[test]
    fn a_shape_with_a_point_that_is_nowhere_counts_as_empty() {
        let shape = circle([5., 5.], 3.);
        for number in [f64::NAN, f64::INFINITY] {
            let nowhere = trace(Rule::NonZero, |pen| {
                pen.start([0., 0.]);
                pen.quad([number, 9.], [9., 9.]);
            });
            // Nothing goes on looking for it.
            assert!(!nowhere.holds([30., 5.]));
            assert_eq!(Outline::merged(&[&shape, &nowhere], Merge::Union), shape);
        }
    }

    #[test]
    fn many_shapes_hold_what_the_rule_says() {
        let shapes: Vec<Outline> = (0..7)
            .map(|number| {
                let way = |turn: f64, far: f64| {
                    let (sine, cosine) = (f64::from(number) * 0.7 + turn * TAU).sin_cos();
                    [50. + far * cosine, 50. + far * sine]
                };
                let rule = [Rule::NonZero, Rule::EvenOdd][number as usize % 2];
                trace(rule, |pen| {
                    pen.start(way(0., 40.));
                    pen.cubic(way(0.3, 60.), way(0.7, 45.), way(0.5, 10.));
                    pen.conic(way(0.1, 30.), way(0.4, 35.), 1.7);
                    pen.line(way(0.8, 20.));
                    pen.quad(way(0.9, 70.), way(0.2, 25.));
                    pen.close();
                })
            })
            .collect();
        let refs: Vec<&Outline> = shapes.iter().collect();
        for refs in [&refs[..], &refs[..2], &refs[3..6]] {
            for how in ALL {
                check(refs, how, 60);
            }
        }
    }

    /// Random numbers never lie on each other, and drawings do.
    #[test]
    fn shapes_on_a_grid_hold_what_the_rule_says() {
        let mut dice = 1_u64;
        let mut roll = |sides: u64| {
            dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (dice >> 33) % sides
        };
        for number in 0..8000 {
            let cells = [2, 4][number / 4 % 2];
            let shapes = [0, 1].map(|_| {
                let mut at =
                    || [roll(cells + 1), roll(cells + 1)].map(|at| (at * 100 / cells) as f64);
                let ends = [at(), at()];
                let [min, max] = [f64::min, f64::max]
                    .map(|end| [0, 1].map(|axis| end(ends[0][axis], ends[1][axis])));
                let curves = [0; 4].map(|_| [at(), at(), at()]);
                match roll(5) {
                    0 => sharp(min, max),
                    1 => Outline::Ellipse(Bounds { min, max }),
                    kind => trace([Rule::NonZero, Rule::EvenOdd][number / 8 % 2], |pen| {
                        pen.start(ends[0]);
                        for [a, b, to] in curves {
                            match kind {
                                2 => pen.quad(a, to),
                                3 => pen.conic(a, to, FRAC_1_SQRT_2),
                                _ => pen.cubic(a, b, to),
                            }
                        }
                        pen.close();
                    }),
                }
            });
            check(&shapes.each_ref(), ALL[number % 4], 8);
        }
    }
}
