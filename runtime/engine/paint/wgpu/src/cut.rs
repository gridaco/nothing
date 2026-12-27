//! Outlines cut into triangles.
//!
//! Curves become straight lines, and [`mod@sweep`] cuts what is inside into bands
//! with two straight sides. Nothing here can fail or lose a part of a shape:
//! where numbers round, a band becomes a hair wider or narrower than it should
//! be.
mod flatten;
mod kept;
mod sweep;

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
    /// The box around all of these lines.
    pub(crate) around: Bounds,
    /// Where triangles have corners, in the outline's units. Those that meet at
    /// a point share it. No corner stands on the side of another triangle. So
    /// where triangles meet, both follow the same line, and nothing shows
    /// between them, however the shape is turned.
    pub(crate) corners: Vec<[f32; 2]>,
    /// The numbers of the corners of each triangle.
    pub(crate) triangles: Vec<[u32; 3]>,
    /// The box around all triangles.
    pub(crate) bounds: Bounds,
}

impl Cut {
    /// No line strays farther than `stray` from the curve it follows. Outside
    /// of what is `near`, all of it may be wrong.
    pub(crate) fn new(outline: &Outline, stray: f64, near: Option<Bounds>) -> Self {
        let (chains, rule) = flatten(outline, stray, near);
        let (mut corners, mut triangles) = (Vec::new(), Vec::new());
        for chains in apart(&chains) {
            let mut sides = Vec::new();
            for points in chains {
                Side::add(points, &mut sides);
            }
            divide(&sweep(&sides, rule), &mut corners, &mut triangles);
        }
        let used = triangles.iter().flatten();
        Self {
            around: around(chains.iter().flatten()),
            bounds: around(used.map(|&corner| &corners[corner as usize])),
            chains,
            corners,
            triangles,
        }
    }

    /// About how much memory its lists take.
    fn bytes(&self) -> usize {
        self.chains.bytes() + size_of_val(&*self.corners) + size_of_val(&*self.triangles)
    }

    /// The lines at which the triangles end, in the outline's units. The last
    /// point of each chain is followed by its first one.
    pub(crate) fn chains(&self) -> impl Iterator<Item = &[[f32; 2]]> {
        self.chains.iter()
    }

    /// These lines one by one.
    pub(crate) fn lines(&self) -> impl Iterator<Item = [[f32; 2]; 2]> {
        self.chains().flat_map(|points| {
            let next = points.iter().cycle().skip(1);
            points.iter().zip(next).map(|(&from, &to)| [from, to])
        })
    }

    /// Where the corners of each triangle are, in the outline's units.
    pub(crate) fn triangles(&self) -> impl Iterator<Item = [[f32; 2]; 3]> {
        let at = |corner: u32| self.corners[corner as usize];
        self.triangles.iter().map(move |corners| corners.map(at))
    }

    /// How far the triangles may stray from these lines, in the outline's
    /// units, because their corners are rounded.
    pub(crate) fn astray(&self) -> f64 {
        let ends = self.bounds.min.into_iter().chain(self.bounds.max);
        let farthest = ends.map(f64::abs).filter(|end| end.is_finite());
        farthest.fold(0., f64::max) * f64::from(f32::EPSILON)
    }

    /// Whether it is a box with level and upright sides.
    pub(crate) fn is_box(&self) -> bool {
        let Bounds { min, max } = self.bounds;
        let corner = |at: &[f32; 2]| {
            let mut axes = at.map(f64::from).into_iter().zip(min.into_iter().zip(max));
            axes.all(|(at, (min, max))| at == min || at == max)
        };
        self.triangles.len() == 2 && self.triangles().flatten().all(|at| corner(&at))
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
        Outline::Trace(trace) => trace.around(),
    }
}

fn around<'a>(points: impl Iterator<Item = &'a [f32; 2]>) -> Bounds {
    let mut bounds = Bounds::NOTHING;
    for point in points {
        bounds.meet(point.map(f64::from));
    }
    bounds
}

/// Cut bands into triangles. Where the corner of one band stands on the top or
/// the bottom of another, that one gets a corner there too.
fn divide(bands: &[Band], corners: &mut Vec<[f32; 2]>, triangles: &mut Vec<[u32; 3]>) {
    let ends = bands.iter().flat_map(|band| {
        let [top, bottom] =
            [(band.from, band.top), (band.to, band.bottom)].map(|(y, ends)| ends.map(|x| [y, x]));
        top.into_iter().chain(bottom)
    });
    let mut stops: Vec<[f32; 2]> = ends.collect();
    let order = |a: &[f32; 2], b: &[f32; 2]| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]));
    stops.sort_unstable_by(order);
    stops.dedup_by(|a, b| order(a, b).is_eq());
    let first = corners.len();
    corners.extend(stops.iter().map(|&[y, x]| [x, y]));

    let number = |y: f32, x: f32| stops.partition_point(|stop| order(stop, &[y, x]).is_lt());
    let x = |stop: usize| stops[stop][1];
    // Both ends of a band are stops, and all between them lie on it too. One that
    // is thinner than numbers can tell may run back.
    let next = |at: usize, end: usize| if at < end { at + 1 } else { end };
    triangles.reserve(bands.len() * 2);
    for band in bands {
        let [mut above, last_above] = band.top.map(|x| number(band.from, x));
        let [mut below, last_below] = band.bottom.map(|x| number(band.to, x));
        let starts = [above, below].map(x);
        // Step along both, always where the next corner is nearer.
        while above != last_above || below != last_below {
            let [a, b] = [next(above, last_above), next(below, last_below)];
            let steps_above =
                below == last_below || above != last_above && x(a) - starts[0] <= x(b) - starts[1];
            let step = if steps_above { a } else { b };
            triangles.push([above, step, below].map(|stop| (first + stop) as u32));
            if steps_above {
                above = a;
            } else {
                below = b;
            }
        }
    }
}

#[cfg(test)]
mod tests;
