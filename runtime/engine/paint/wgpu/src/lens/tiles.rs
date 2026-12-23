//! Which planes the rays of a pixel can meet, from near to far, so that no ray
//! has to look at all of them.
use super::{Sight, album::Spot, part::Part};
use crate::pixels::{Area, Block, ToPixels};

/// Pixels look up their planes together, in boxes with such sides. `lens.wgsl`
/// knows it, too.
const TILE: u32 = 64;

/// So few planes are looked at faster than told apart.
const FEW: usize = 3;

/// How much farther away a plane counts that lies on another one, for each that
/// it lies on. The one on top is met first, although numbers are rounded.
pub(super) const ON_TOP: f64 = 1e-6;

/// How far rounded distances can be off.
const ROUNDED: f64 = 1e-5;

/// Tells for each tile where its planes start and end in a list.
pub(super) struct Tiles {
    /// How many there are next to each other.
    pub(super) across: u32,
    /// Two numbers for each tile, row by row.
    pub(super) lists: Vec<[usize; 2]>,
    pub(super) planes: Vec<Near>,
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
        // What a ray can meet of each part.
        let stands: Vec<_> = (spots.iter())
            .map(|(part, spot)| {
                let Spot { block, by } = spot.as_ref()?;
                let there = block.area().moved(by.map(|by| -f64::from(by)));
                Some((part.place, there.wider(reads(part))))
            })
            .collect();
        let size = shown.size.map(|side| side.div_ceil(TILE));
        let mut tiles = Tiles {
            across: size[0],
            lists: vec![[0; 2]; (size[0] * size[1]) as usize],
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
            tiles.planes.extend(near);
            let ([left, top], [right, bottom]) = (some.min, some.max());
            for y in top as usize..bottom as usize {
                let row = y * size[0] as usize;
                let row = row + left as usize..row + right as usize;
                tiles.lists[row].fill([start, tiles.planes.len()]);
            }
        }
        tiles
    }

    /// Those of some planes that the light of an area can meet.
    fn near(&self, planes: &[usize], area: Area, stands: &[Option<(ToPixels, Area)>]) -> Vec<Near> {
        let scene = ToPixels::scaled([self.lens.projection; 2]).after(&self.aside);
        let light = scene.area_of(&area);
        let Some(view) = self.lens.view(light.min, light.max) else {
            return Vec::new();
        };
        let near = planes.iter().filter_map(|&number| {
            let plane = &self.planes[number];
            let seen = view.of(plane.pose).ok()??;
            let is_met = stands[plane.parts.clone()].iter().flatten();
            let is_met = is_met.into_iter().any(|(place, stands)| {
                let mut area = Area::NOTHING;
                for corner in &seen.corners {
                    area.reach(place.at(*corner));
                }
                !area.within(*stands).is_empty()
            });
            let counts = 1. - plane.lies_on as f64 * ON_TOP;
            is_met.then_some(Near {
                plane: number,
                nearest: seen.nearest * counts * (1. - ROUNDED),
                farthest: seen.farthest * counts * (1. + ROUNDED),
            })
        });
        let mut near: Vec<_> = near.collect();
        near.sort_by(|a, b| a.nearest.total_cmp(&b.nearest));
        near
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Items, Lens, Plane, Pose, Sheet, Space};

    const SIZE: [u32; 2] = [640, 400];

    /// Numbers between 0 and 1 that jump around.
    fn random(seed: usize) -> f64 {
        (seed as f64 * 0.754_877_666).fract()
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
                sheet: Sheet {
                    origin: [0.; 2],
                    pixels_per_unit: 1.,
                    size: [1; 2],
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

    fn dot(a: [f64; 3], b: [f32; 4]) -> f64 {
        (0..3).map(|axis| a[axis] * f64::from(b[axis])).sum()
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

            let mut met = 0;
            for ray in 0..20_000 {
                let some = |which: usize| random(ray * 5 + which);
                let at = [0, 1].map(|axis| some(axis) * extent[axis]);
                let [x, y] = at.map(|at| at as usize / TILE as usize);
                let [start, end] = tiles.lists[y * tiles.across as usize + x];
                let list = &tiles.planes[start..end];
                assert!(list.is_sorted_by(|a, b| a.nearest <= b.nearest));

                let (sine, cosine) = (some(2) * 6.3).sin_cos();
                let away = some(3).sqrt() * radius;
                let through = [away * cosine, away * sine];
                let aside = sight.aside.at([at[0] + 7., at[1] - 9.]);
                let bend = [0, 1].map(|axis| aside[axis] - through[axis] / space.lens.focus);
                for (number, plane) in sight.planes.iter().enumerate() {
                    let [eye, across, down, ahead] = plane.stand.numbers([0.; 4]);
                    let on = |axis: usize| [across, down, ahead].map(|way| f64::from(way[axis]));
                    let start = |axis: usize| {
                        let [right, lower, _] = on(axis);
                        f64::from(eye[axis]) + right * through[0] + lower * through[1]
                    };
                    let ways = [across, down, ahead];
                    let way = |axis: usize| {
                        let way = ways.map(|way| way[axis]);
                        dot([bend[0], bend[1], 1.], [way[0], way[1], way[2], 0.])
                    };
                    let distance = -start(2) / way(2);
                    if !(space.lens.near..space.lens.far).contains(&distance) {
                        continue;
                    }
                    let point = [0, 1].map(|axis| start(axis) + way(axis) * distance);
                    let stands = |(part, spot): &(Part, Option<Spot>)| {
                        let there = part.place.at(point);
                        spot.as_ref().is_some_and(|spot| {
                            let Area { min, max } = spot.block.area();
                            (0..2).all(|axis| (min[axis]..max[axis]).contains(&there[axis]))
                        })
                    };
                    if !spots[plane.parts.clone()].iter().any(stands) {
                        continue;
                    }
                    met += 1;
                    let near = list.iter().find(|near| near.plane == number);
                    let known =
                        near.is_some_and(|near| (near.nearest..=near.farthest).contains(&distance));
                    assert!(known, "{count} {radius}: {number} at {distance}, {near:?}");
                }
            }
            assert!(met > 1000, "{met}");
            // A tile knows only a part of many planes.
            let known = tiles.lists.iter().map(|[start, end]| end - start);
            let mean = known.sum::<usize>() / tiles.lists.len();
            assert!(count <= FEW || mean < count / 4, "{count}: {mean}");
        }
    }
}
