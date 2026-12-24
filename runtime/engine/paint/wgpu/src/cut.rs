//! Outlines cut into triangles.
//!
//! Curves become straight lines, and [`mod@sweep`] cuts what is inside into bands
//! with two straight sides. Nothing here can fail or lose a part of a shape:
//! where numbers round, a band becomes a hair wider or narrower than it should
//! be.
mod flatten;
mod kept;
mod sweep;

use crate::pixels::Area;
use flatten::{Chains, flatten};
pub(crate) use kept::{Cuts, Shape};
use nothing_picture::{Bounds, Outline};
use sweep::{Band, Side, sweep};

/// Triangles that cover the inside of an outline exactly once.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cut {
    /// The lines that the outline follows. Some may have the inside on both of
    /// their sides.
    chains: Chains,
    /// Three for each triangle, in the outline's units. No corner stands on
    /// the side of another triangle. So where triangles meet, both follow the
    /// same line, and nothing shows between them, however the shape is turned.
    pub(crate) corners: Vec<[f32; 2]>,
    /// The box around all of them.
    pub(crate) bounds: Bounds,
}

impl Cut {
    /// No line strays farther than `stray` from the curve it follows. Outside
    /// of what is `near`, all of it may be wrong.
    pub(crate) fn new(outline: &Outline, stray: f64, near: Option<Area>) -> Self {
        let (chains, rule) = flatten(outline, stray, near);
        let mut corners = Vec::new();
        for chains in apart(&chains) {
            let mut sides = Vec::new();
            for points in chains {
                Side::add(points, &mut sides);
            }
            triangles(&sweep(&sides, rule), &mut corners);
        }
        let edge = |pick: fn(f32, f32) -> f32, from: f32| {
            let pick = |edge: [f32; 2], at: &[f32; 2]| [pick(edge[0], at[0]), pick(edge[1], at[1])];
            corners.iter().fold([from; 2], pick)
        };
        let bounds = Bounds {
            min: edge(f32::min, f32::INFINITY),
            max: edge(f32::max, f32::NEG_INFINITY),
        };
        Self {
            chains,
            corners,
            bounds,
        }
    }

    /// The lines at which the triangles end, in the outline's units.
    pub(crate) fn lines(&self) -> impl Iterator<Item = [[f32; 2]; 2]> {
        self.chains.iter().flat_map(|points| {
            let next = points.iter().cycle().skip(1);
            points.iter().zip(next).map(|(&from, &to)| [from, to])
        })
    }

    /// How far the triangles may stray from these lines, in the outline's
    /// units, because their corners are rounded.
    pub(crate) fn astray(&self) -> f64 {
        let ends = self.bounds.min.into_iter().chain(self.bounds.max);
        let farthest = ends.map(f32::abs).filter(|end| end.is_finite());
        f64::from(farthest.fold(0., f32::max)) * f64::from(f32::EPSILON)
    }

    /// Whether it is a box with level and upright sides.
    pub(crate) fn is_box(&self) -> bool {
        let Bounds { min, max } = self.bounds;
        let corner =
            |at: &[f32; 2]| (0..2).all(|axis| at[axis] == min[axis] || at[axis] == max[axis]);
        self.corners.len() == 6 && self.corners.iter().all(corner)
    }
}

/// The chains in groups that are apart. The letters of a text are swept one by
/// one.
fn apart(chains: &Chains) -> Vec<Vec<&[[f32; 2]]>> {
    struct Part<'a> {
        points: &'a [[f32; 2]],
        min: [f32; 2],
        max: [f32; 2],
    }
    let parts = chains.iter().filter(|points| points.len() > 2);
    let mut parts: Vec<_> = parts
        .map(|points| {
            let edge = |pick: fn(f32, f32) -> f32| {
                [0, 1].map(|axis| points.iter().map(|at| at[axis]).reduce(pick).unwrap())
            };
            Part {
                points,
                min: edge(f32::min),
                max: edge(f32::max),
            }
        })
        .collect();
    // They are compared one after another, the way that they are spread most.
    let spread = |axis: usize| {
        let least = parts.iter().map(|part| part.min[axis]).reduce(f32::min);
        let most = parts.iter().map(|part| part.max[axis]).reduce(f32::max);
        most.unwrap_or_default() - least.unwrap_or_default()
    };
    let along = usize::from(spread(1) > spread(0));
    parts.sort_by(|a, b| a.min[along].total_cmp(&b.min[along]));
    // Each one names an earlier one of its group, or itself.
    let mut earlier: Vec<_> = (0..parts.len()).collect();
    fn first(earlier: &mut [usize], mut part: usize) -> usize {
        while earlier[part] != part {
            earlier[part] = earlier[earlier[part]];
            part = earlier[part];
        }
        part
    }
    // The ones before it that reach this far.
    let mut near = Vec::<usize>::new();
    for (at, part) in parts.iter().enumerate() {
        near.retain(|&other| parts[other].max[along] >= part.min[along]);
        for other in &near {
            let (it, across) = (&parts[*other], 1 - along);
            if it.min[across] <= part.max[across] && part.min[across] <= it.max[across] {
                let [a, b] = [at, *other].map(|part| first(&mut earlier, part));
                earlier[a.max(b)] = a.min(b);
            }
        }
        near.push(at);
    }
    let mut groups = Vec::<Vec<_>>::new();
    let mut numbers = vec![0; parts.len()];
    for (at, part) in parts.iter().enumerate() {
        let first = first(&mut earlier, at);
        if first == at {
            numbers[at] = groups.len();
            groups.push(Vec::new());
        }
        groups[numbers[first]].push(part.points);
    }
    groups
}

/// A box around an outline. Its curves can stay well inside.
pub(crate) fn rough(outline: &Outline) -> Bounds {
    match outline {
        Outline::Ellipse(bounds) | Outline::Box { bounds, .. } => *bounds,
        Outline::Trace(trace) => {
            let edge = |pick: fn(f32, f32) -> f32, from: f32| {
                let points = trace.points().iter();
                points.fold([from; 2], |edge, at| {
                    [pick(edge[0], at[0]), pick(edge[1], at[1])]
                })
            };
            Bounds {
                min: edge(f32::min, f32::INFINITY),
                max: edge(f32::max, f32::NEG_INFINITY),
            }
        }
    }
}

/// Cut bands into triangles. Where the corner of one band stands on the top or
/// the bottom of another, that one gets a corner there too.
fn triangles(bands: &[Band], corners: &mut Vec<[f32; 2]>) {
    let ends = bands.iter().flat_map(|band| {
        let [top, bottom] =
            [(band.from, band.top), (band.to, band.bottom)].map(|(y, ends)| ends.map(|x| [y, x]));
        top.into_iter().chain(bottom)
    });
    let mut stops: Vec<[f32; 2]> = ends.collect();
    let order = |a: &[f32; 2], b: &[f32; 2]| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]));
    stops.sort_unstable_by(order);
    stops.dedup();
    let between = |y: f32, [left, right]: [f32; 2]| {
        let from = stops.partition_point(|stop| order(stop, &[y, left]).is_le());
        let to = stops.partition_point(|stop| order(stop, &[y, right]).is_lt());
        let inner = stops.get(from..to).unwrap_or_default();
        let last = (left != right).then_some(right);
        let xs = [left].into_iter().chain(inner.iter().map(|stop| stop[1]));
        xs.chain(last).map(move |x| [x, y])
    };
    corners.reserve(bands.len() * 6);
    let (mut top, mut bottom) = (Vec::new(), Vec::new());
    for band in bands {
        top.clear();
        top.extend(between(band.from, band.top));
        bottom.clear();
        bottom.extend(between(band.to, band.bottom));
        let (mut above, mut below) = (0, 0);
        // Step along both, always where the next corner is nearer.
        loop {
            let [next_above, next_below] =
                [top.get(above + 1), bottom.get(below + 1)].map(|next| next.copied());
            let steps_above = match (next_above, next_below) {
                (Some(a), Some(b)) => a[0] - top[0][0] <= b[0] - bottom[0][0],
                (Some(_), None) => true,
                (None, Some(_)) => false,
                (None, None) => break,
            };
            let [a, b] = [top[above], bottom[below]];
            if steps_above {
                corners.extend([a, top[above + 1], b]);
                above += 1;
            } else {
                corners.extend([a, bottom[below + 1], b]);
                below += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests;
