//! Which planes the rays of a pixel can meet, from near to far, so that no ray
//! has to look at all of them.
use super::{STEP, Seen, Sight, album::Spot, part::Part};
use crate::{
    edge::within,
    pixels::{Area, Block, ToPixels},
};
use nothing_picture::Lens;
use std::ops::Range;

/// Pixels look up their planes together, in boxes with such sides. `lens.wgsl`
/// knows it, too.
pub(super) const TILE: u32 = 64;

/// How long it takes a ray to read a plane that it meets, in glances at others.
/// `lens.wgsl` knows it, too.
const READ: u64 = 8;

/// So few planes are looked at faster than told apart.
const FEW: usize = 3;

/// How much farther away a plane counts that lies on another one, for each that
/// it lies on. The one on top is met first, although numbers are rounded.
pub(super) const ON_TOP: f64 = 1e-6;

/// How far rounded distances can be off.
const ROUNDED: f64 = 1e-5;

/// Tells for each tile which planes its rays can meet.
pub(super) struct Tiles {
    /// How many there are next to each other.
    pub(super) across: u32,
    /// One for each tile, row by row.
    pub(super) lists: Vec<List>,
    pub(super) planes: Vec<Near>,
}

/// The planes of a tile.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct List {
    /// Where they start and end in [`Tiles::planes`].
    pub(super) ends: [usize; 2],
    /// See [`glances`].
    pub(super) glances: u64,
}

/// A plane where the rays of some pixels can meet something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Near {
    /// In [`Sight::planes`].
    pub(super) plane: usize,
    /// How far ahead that starts and ends.
    pub(super) nearest: f64,
    pub(super) farthest: f64,
}

/// What stands on a part of a plane, and where rays have to meet the plane to
/// read some of it.
struct Stands<'a> {
    plane: &'a Seen<'a>,
    /// From the plane's units to pixels of the image, and back.
    place: ToPixels,
    back: ToPixels,
    area: Area,
    ahead: Range<f64>,
    /// See [`slope`](super::part::Stand::slope).
    slope: f64,
}

/// How often a ray glances at a plane at most, if it goes on through all of
/// them. `followed` in `lens.wgsl` looks for one after the other. Each time it
/// starts at the first one that goes on behind the last one that it met, and
/// stops where one starts behind the best that it has found. On its way it also
/// glances up to three times at each that isn't there.
fn glances(planes: &[Near]) -> u64 {
    let mut first = 0;
    let each = planes.iter().map(|plane| {
        while planes[first].farthest <= plane.nearest {
            first += 1;
        }
        let end = planes.partition_point(|other| other.nearest < plane.farthest);
        READ + 3 + (end - first) as u64
    });
    each.sum()
}

impl Sight<'_> {
    /// Look at the planes from all tiles of a block. `spots` tells what stands
    /// on each part of them, and `reads` how much of that a ray takes in, in
    /// pixels.
    pub(super) fn tiles(
        &self,
        shown: Block,
        spots: &[(Part, Option<Spot>)],
        reads: impl Fn(&Part) -> f64,
    ) -> Tiles {
        let stands = self.planes.iter().map(|plane| {
            let slope = plane.stand.slope(&self.aside);
            let parts = (0..).zip(&spots[plane.parts.clone()]);
            let parts = parts.filter_map(|(number, (part, spot))| {
                let Spot { block, by } = spot.as_ref()?;
                let there = block.area().moved(by.map(|by| -f64::from(by)));
                Some(Stands {
                    plane,
                    place: part.place,
                    back: part.place.back()?,
                    area: there.wider(reads(part)),
                    ahead: plane.ahead(number),
                    slope,
                })
            });
            parts.collect()
        });
        let stands: Vec<Vec<_>> = stands.collect();
        let size = shown.size.map(|side| side.div_ceil(TILE));
        let mut tiles = Tiles {
            across: size[0],
            lists: vec![List::default(); (size[0] * size[1]) as usize],
            planes: Vec::new(),
        };
        let all: Vec<_> = (0..self.planes.len()).collect();
        let mut waiting = vec![(Block { min: [0; 2], size }, all)];
        while let Some((some, planes)) = waiting.pop() {
            let area = ToPixels::scaled([f64::from(TILE); 2]).area_of(&some.area());
            let area = area.moved(shown.min.map(f64::from)).within(shown.area());
            let near = self.near(&planes, area, &stands);
            if near.len() > FEW && some.count() > 1 {
                let planes: Vec<_> = near.iter().map(|near| near.plane).collect();
                let [one, other] = some.halves();
                waiting.extend([(one, planes.clone()), (other, planes)]);
                continue;
            }
            let start = tiles.planes.len();
            let list = List {
                ends: [start, start + near.len()],
                glances: glances(&near),
            };
            tiles.planes.extend(near);
            let ([left, top], [right, bottom]) = (some.min, some.max());
            for y in top as usize..bottom as usize {
                let row = y * size[0] as usize;
                let row = row + left as usize..row + right as usize;
                tiles.lists[row].fill(list);
            }
        }
        tiles
    }

    /// Those of some planes where the light of an area can meet something.
    fn near(&self, planes: &[usize], area: Area, stands: &[Vec<Stands<'_>>]) -> Vec<Near> {
        let scene = ToPixels::scaled([self.lens.projection; 2]).after(&self.aside);
        let light = scene.area_of(&area);
        let near = planes.iter().filter_map(|&number| {
            let stands = stands[number].iter();
            let met = stands.filter_map(|stands| stands.met(self.lens, &light));
            let met = met.reduce(|one, other| {
                let nearest = one.start.min(other.start);
                nearest..one.end.max(other.end)
            })?;
            let counts = 1. - self.planes[number].lies_on as f64 * ON_TOP;
            Some(Near {
                plane: number,
                nearest: met.start * counts * (1. - ROUNDED),
                farthest: met.end * counts * (1. + ROUNDED),
            })
        });
        let mut near: Vec<_> = near.collect();
        near.sort_by(|a, b| a.nearest.total_cmp(&b.nearest));
        near
    }
}

impl Seen<'_> {
    /// How far ahead rays meet it if they read one of its parts.
    fn ahead(&self, part: usize) -> Range<f64> {
        let start = |part: usize| self.nearest * STEP.powi(part as i32);
        let (is_first, is_last) = (part == 0, part + 1 == self.parts.len());
        let from = if is_first { 0. } else { start(part) };
        let to = if is_last {
            f64::INFINITY
        } else {
            start(part + 1)
        };
        from * (1. - ROUNDED)..to * (1. + ROUNDED)
    }
}

impl Stands<'_> {
    /// How far ahead light meets some of it at least and at most, if it lands in
    /// a box of the picture.
    fn met(&self, lens: &Lens, light: &Area) -> Option<Range<f64>> {
        // A ray to the edge of a pixel tells how far away the plane is, and
        // another one next to it what is there.
        let ahead = wider(&self.ahead, self.slope);
        let part = Lens {
            near: ahead.start.max(lens.near),
            far: ahead.end.min(lens.far),
            ..*lens
        };
        let seen = part
            .view(light.min, light.max)?
            .of(self.plane.pose)
            .ok()??;
        let corners = seen.corners.iter().map(|corner| self.place.at(*corner));
        let corners: Vec<_> = corners.collect();
        let mut met = f64::INFINITY..0.;
        for pair in corners[1..].windows(2) {
            within([corners[0], pair[0], pair[1]], &self.area, |part| {
                for corner in part {
                    let ahead = self.plane.stand.ahead(self.back.at(corner));
                    met = met.start.min(ahead)..met.end.max(ahead);
                }
            });
        }
        if met.start > met.end {
            return None;
        }
        let met = wider(&met, self.slope);
        let start = met.start.max(self.ahead.start).max(lens.near);
        let end = met.end.min(self.ahead.end).min(lens.far);
        (start <= end).then_some(start..end)
    }
}

/// Distances that go on until one divided by them is so much more or less.
fn wider(ahead: &Range<f64>, slope: f64) -> Range<f64> {
    let rest = 1. / ahead.end - slope;
    let end = if rest > 0. { 1. / rest } else { f64::INFINITY };
    1. / (1. / ahead.start + slope)..end
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Items, Lens, Plane, Pose, Space};

    const SIZE: [u32; 2] = [640, 400];

    /// Numbers between 0 and 1 that jump around.
    fn random(seed: usize) -> f64 {
        ((seed as f64 + 0.5).sin() * 43_758.547).rem_euclid(1.)
    }

    /// Planes everywhere in front of a lens, turned in all ways.
    fn space(count: usize, radius: f64) -> Space {
        let planes = (0..count).map(|number| {
            let some = |which: usize| random(number * 7 + which) - 0.5;
            let position = [some(0) * 900., some(1) * 600., some(2) * 700. - 400.];
            let (a, b) = (some(3) * 3.).sin_cos();
            let (c, d) = (some(4) * 2.).sin_cos();
            Plane {
                pose: Pose {
                    position,
                    axes: [[b, 0., -a], [a * c, d, b * c], [a * d, -c, b * d]],
                },
                items: Items::default(),
            }
        });
        Space {
            lens: Lens {
                pose: Pose::at([0., 0., 300.]),
                projection: 500.,
                radius,
                focus: 700.,
                near: 1.,
                far: 5000.,
            },
            planes: planes.collect(),
        }
    }

    /// Which planes a ray meets if it goes the way of `followed` in `lens.wgsl`,
    /// and how often it glances at one. It knows how far ahead each plane is.
    fn followed(list: &[Near], ahead: &[f64]) -> (Vec<usize>, u64) {
        let (mut met, mut glances) = (Vec::new(), 0);
        let (mut first, mut before) = (0, 0.);
        loop {
            let mut after = f64::INFINITY;
            let mut nearest = None;
            for (number, near) in list.iter().enumerate().skip(first) {
                glances += 1;
                if near.nearest >= after {
                    break;
                }
                if near.farthest <= before {
                    first += usize::from(number == first);
                    continue;
                }
                let order = ahead[near.plane];
                let stands = (near.nearest..=near.farthest).contains(&order);
                if stands && order > before && order < after {
                    after = order;
                    nearest = Some(near.plane);
                }
            }
            let Some(nearest) = nearest else {
                return (met, glances);
            };
            before = after;
            met.push(nearest);
            glances += READ;
        }
    }

    #[test]
    fn a_ray_finds_all_that_it_can_meet() {
        for (count, radius) in [(3, 0.), (60, 0.), (60, 25.), (400, 10.)] {
            let space = space(count, radius);
            let here = (ToPixels::scaled([1.; 2]), false);
            let extent = SIZE.map(f64::from);
            let shown = Block {
                min: [7, -9],
                size: SIZE,
            };
            let sight = Sight::new(&space, extent, here, shown.area()).unwrap();
            // A card stands around the zero point of each plane.
            let card = Area {
                min: [-70., -40.],
                max: [70., 40.],
            };
            let spots: Vec<_> = (sight.parts.iter())
                .map(|part| {
                    let part = part.halved([0; 2], &space.lens);
                    let seen = part.place.area_of(&card).within(part.seen);
                    let block = Block::around(seen);
                    let spot = Spot { block, by: [0; 2] };
                    (part, (!block.is_empty()).then_some(spot))
                })
                .collect();
            let tiles = sight.tiles(shown, &spots, |_| 1.);

            let mut all = 0;
            for ray in 0..5_000 {
                let some = |which: usize| random(ray * 5 + which);
                let at = [0, 1].map(|axis| some(axis) * extent[axis]);
                let (sine, cosine) = (some(2) * 6.3).sin_cos();
                let away = some(3).sqrt() * radius;
                let through = [away * cosine, away * sine];
                // One ray says how far ahead a plane is, and another one through
                // the same pixel where to read it.
                let bend = |at: [f64; 2]| {
                    let aside = sight.aside.at([at[0] + 7., at[1] - 9.]);
                    [0, 1].map(|axis| aside[axis] - through[axis] / space.lens.focus)
                };
                let nearby = at.map(|at| at.floor() + some(4));
                let (edge, middle) = (bend(at), bend(nearby));
                let mut stands = Vec::new();
                let ahead = sight.planes.iter().enumerate().map(|(number, plane)| {
                    let [eye, across, down, ahead] = plane.stand.numbers([0.; 4]);
                    let ways = [across, down, ahead];
                    let start = |axis: usize| {
                        let [right, lower, _] = ways.map(|way| f64::from(way[axis]));
                        f64::from(eye[axis]) + right * through[0] + lower * through[1]
                    };
                    let way = |[x, y]: [f64; 2], axis: usize| {
                        let [right, lower, ahead] = ways.map(|way| f64::from(way[axis]));
                        x * right + y * lower + ahead
                    };
                    let distance = -start(2) / way(edge, 2);
                    if !(space.lens.near..space.lens.far).contains(&distance) {
                        return f64::NAN;
                    }
                    let there = -start(2) / way(middle, 2);
                    let point = [0, 1].map(|axis| start(axis) + way(middle, axis) * there);
                    let part = (distance / plane.nearest).log(STEP).max(0.) as usize;
                    let (part, spot) = &spots[plane.parts.clone()][part.min(plane.parts.len() - 1)];
                    let there = part.place.at(point);
                    let is_there = spot.as_ref().is_some_and(|spot| {
                        let Area { min, max } = spot.block.area();
                        (0..2).all(|axis| (min[axis]..max[axis]).contains(&there[axis]))
                    });
                    if is_there {
                        stands.push(number);
                    }
                    distance
                });
                let ahead: Vec<_> = ahead.collect();
                all += stands.len();
                let [x, y] = at.map(|at| at as usize / TILE as usize);
                let List { ends, glances } = tiles.lists[y * tiles.across as usize + x];
                let list = &tiles.planes[ends[0]..ends[1]];
                let (met, most) = followed(list, &ahead);
                assert!(most <= glances, "{count} {radius}: {most} of {glances}");
                assert!(met.is_sorted_by(|a, b| ahead[*a] < ahead[*b]));
                for plane in &stands {
                    let near = list.iter().find(|near| near.plane == *plane);
                    let ahead = ahead[*plane];
                    let message = || format!("{count} {radius}: {plane} at {ahead}, {near:?}");
                    assert!(met.contains(plane), "{}", message());
                }
            }
            assert!(all > 10 * count, "{all}");
            // A tile knows only a part of many planes.
            let known = tiles.lists.iter().map(|list| list.ends[1] - list.ends[0]);
            let mean = known.sum::<usize>() / tiles.lists.len();
            assert!(count <= FEW || mean < count / 12, "{count}: {mean}");
        }
    }
}
