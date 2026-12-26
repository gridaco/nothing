//! Which contours have to be merged together.
//!
//! Points have about seven digits, so nobody can tell more finely than that
//! where a large shape touches others. A small one that lies inside of it and
//! touches nothing still keeps all of its own digits.
use super::super::{
    Contour, Curve,
    inside::crossings,
    point::{Point, dot, length, minus, right},
};
use crate::Bounds;

/// Lines that are nearer to each other than this share of how far they are from
/// zero are the same.
const DIGITS: f64 = 1. / 2_097_152.;

/// A contour of one of the shapes.
pub(super) struct Edge {
    pub(super) shape: usize,
    /// The last one ends where the first one starts.
    pub(super) curves: Vec<Curve>,
    /// Whether it was closed already.
    pub(super) is_closed: bool,
    around: Bounds,
    /// The smallest distance that its points can tell.
    tiny: f64,
}

impl Edge {
    pub(super) fn new(contour: Contour, shape: usize) -> Option<Self> {
        if !contour.is_finite() {
            return None;
        }
        let mut curves = contour.curves;
        let end = curves.last()?.end();
        if end != contour.start {
            curves.push(Curve::line(end, contour.start));
        }
        let around = around(&curves);
        let far = around.min.into_iter().chain(around.max);
        Some(Self {
            shape,
            curves,
            is_closed: contour.is_closed,
            around,
            tiny: far.fold(0., |far: f64, at| far.max(at.abs())) * DIGITS,
        })
    }

    /// How often it runs around a point that it doesn't touch.
    fn winding(&self, at: Point) -> i32 {
        self.curves.iter().map(|curve| crossings(curve, at)).sum()
    }
}

/// Curves stay in the box around their points. It can be flat.
fn around<'a>(curves: impl IntoIterator<Item = &'a Curve>) -> Bounds {
    let mut around = Bounds::NOTHING;
    for point in curves.into_iter().flat_map(Curve::frame) {
        around.meet(point);
    }
    around
}

/// Contours that touch each other, directly or by way of others.
pub(super) struct Group {
    pub(super) edges: Vec<usize>,
    /// The smallest distance that counts between them.
    pub(super) tiny: f64,
    /// The shapes with other contours that run around all of these, and how
    /// often each one does.
    pub(super) around: Vec<(usize, i32)>,
}

pub(super) fn groups(edges: &[Edge]) -> Vec<Group> {
    let mut starting: Vec<usize> = (0..edges.len()).collect();
    starting.sort_by(|a, b| edges[*a].around.min[0].total_cmp(&edges[*b].around.min[0]));
    let mut firsts: Vec<usize> = (0..edges.len()).collect();
    // For each contour those that lie in the same place and don't touch it.
    let mut beside: Vec<Vec<usize>> = vec![Vec::new(); edges.len()];
    let mut open: Vec<usize> = Vec::new();
    for here in starting {
        let edge = &edges[here];
        let tiny = |other: usize| edge.tiny.max(edges[other].tiny);
        open.retain(|&other| edges[other].around.max[0] + tiny(other) >= edge.around.min[0]);
        for &other in &open {
            let firsts_of = [here, other].map(|edge| first(&mut firsts, edge));
            if firsts_of[0] == firsts_of[1]
                || !are_near(&edge.around, &edges[other].around, tiny(other))
            {
                continue;
            }
            if touch(edge, &edges[other], tiny(other)) {
                firsts[firsts_of[0].max(firsts_of[1])] = firsts_of[0].min(firsts_of[1]);
            } else {
                beside[here].push(other);
                beside[other].push(here);
            }
        }
        open.push(here);
    }
    let mut groups: Vec<Group> = Vec::new();
    let mut numbers = vec![0; edges.len()];
    for here in 0..edges.len() {
        let of = first(&mut firsts, here);
        if of == here {
            // What holds for one of its points holds for all of them.
            let at = edges[here].curves[0].start();
            let others = beside[here]
                .iter()
                .filter(|other| first(&mut firsts, **other) != here);
            let around = others.map(|other| (edges[*other].shape, edges[*other].winding(at)));
            numbers[here] = groups.len();
            groups.push(Group {
                edges: Vec::new(),
                tiny: 0.,
                around: around.filter(|(_, winding)| *winding != 0).collect(),
            });
        }
        let group = &mut groups[numbers[of]];
        group.edges.push(here);
        group.tiny = group.tiny.max(edges[here].tiny);
    }
    groups
}

/// The first one of those that belong together.
fn first(firsts: &mut [usize], mut here: usize) -> usize {
    while firsts[here] != here {
        firsts[here] = firsts[firsts[here]];
        here = firsts[here];
    }
    here
}

fn are_near(a: &Bounds, b: &Bounds, tiny: f64) -> bool {
    (0..2).all(|axis| a.min[axis] <= b.max[axis] + tiny && b.min[axis] <= a.max[axis] + tiny)
}

/// Whether two contours come so near to each other that they may touch.
fn touch(a: &Edge, b: &Edge, tiny: f64) -> bool {
    // Go along the longer side of where both of them are.
    let [wide, high] = [0, 1].map(|axis| {
        let ends = [a, b].map(|edge| [edge.around.min[axis], edge.around.max[axis]]);
        ends[0][1].min(ends[1][1]) - ends[0][0].max(ends[1][0])
    });
    let along = usize::from(high > wide);
    let mut starting: Vec<(Bounds, Curve, usize)> = Vec::new();
    for (side, (edge, other)) in [(a, b), (b, a)].into_iter().enumerate() {
        let curves = (edge.curves.iter()).map(|curve| (around([curve]), *curve, side));
        starting.extend(curves.filter(|(around, ..)| are_near(around, &other.around, tiny)));
    }
    starting.sort_by(|(a, ..), (b, ..)| a.min[along].total_cmp(&b.min[along]));
    let mut open = [Vec::new(), Vec::new()];
    for (around, curve, side) in &starting {
        let others: &mut Vec<(&Bounds, &Curve)> = &mut open[1 - side];
        others.retain(|(other, _)| other.max[along] + tiny >= around.min[along]);
        let mut near = others
            .iter()
            .filter(|(other, _)| are_near(around, other, tiny));
        if near.any(|(_, other)| !are_apart(curve, other, tiny)) {
            return true;
        }
        open[*side].push((around, curve));
    }
    false
}

/// Whether a straight gap that is wider than this lies between two curves,
/// along one of them.
fn are_apart(a: &Curve, b: &Curve, tiny: f64) -> bool {
    [a, b].into_iter().any(|along| {
        let across = right(minus(along.end(), along.start()));
        let [a, b] = [a, b].map(|curve| {
            let points = curve.frame().map(|point| dot(point, across));
            points.fold([f64::INFINITY, f64::NEG_INFINITY], |[least, most], at| {
                [least.min(at), most.max(at)]
            })
        });
        (b[0] - a[1]).max(a[0] - b[1]) > tiny * length(across)
    })
}
