//! The box that a shader of an author paints in: the smallest one that holds
//! everything that was painted before it, however little of that can be seen.
use crate::{
    Bounds, BoxShadow, Effect, GAUSSIAN_DEVIATIONS, Group, Iter, Kind, Mask, Merged, Mesh, Outline,
    Place, Shape, Within,
};

type Point = [f64; 2];

/// Tell each [`Look`](crate::Look) of a group where it paints. The things stand
/// in the group.
pub(crate) fn limit(effects: &mut [Effect], inside: Iter<'_>) {
    if !(effects.iter()).any(|effect| matches!(effect, Effect::Look(_))) {
        return;
    }
    let mut extent = around(inside);
    for effect in effects {
        extent = extent.after(effect);
        if let Effect::Look(look) = effect {
            look.within = extent.bounds().map_or(Within::Nowhere, Within::Box);
        }
    }
}

/// An upright box around some points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Extent {
    min: Point,
    max: Point,
}

impl Extent {
    const NOTHING: Self = Self {
        min: [f64::INFINITY; 2],
        max: [f64::NEG_INFINITY; 2],
    };
    const EVERYWHERE: Self = Self {
        min: [f64::NEG_INFINITY; 2],
        max: [f64::INFINITY; 2],
    };

    fn is_empty(&self) -> bool {
        !(0..2).all(|axis| self.min[axis] < self.max[axis])
    }

    fn meet(&mut self, point: Point) {
        for (axis, at) in point.into_iter().enumerate() {
            self.min[axis] = self.min[axis].min(at);
            self.max[axis] = self.max[axis].max(at);
        }
    }

    /// What is squeezed to a line shows nothing, so it adds nothing.
    fn add(&mut self, other: Self) {
        if !other.is_empty() {
            self.meet(other.min);
            self.meet(other.max);
        }
    }

    fn within(self, other: Self) -> Self {
        Self {
            min: [0, 1].map(|axis| self.min[axis].max(other.min[axis])),
            max: [0, 1].map(|axis| self.max[axis].min(other.max[axis])),
        }
    }

    /// So much farther out on each side.
    fn grown(self, by: f64) -> Self {
        if self.is_empty() {
            return self;
        }
        Self {
            min: self.min.map(|at| at - by),
            max: self.max.map(|at| at + by),
        }
    }

    /// Where a Gaussian and an offset bring what is in here.
    fn softened(self, sigma: f32, by: [f32; 2]) -> Self {
        let soft = self.grown(GAUSSIAN_DEVIATIONS * f64::from(sigma));
        let moved = |from: Point| [0, 1].map(|axis| from[axis] + f64::from(by[axis]));
        Self {
            min: moved(soft.min),
            max: moved(soft.max),
        }
    }

    /// Where something can be once an effect has changed what is in here. It
    /// makes no difference how much of that can be seen.
    fn after(self, effect: &Effect) -> Self {
        match effect {
            Effect::Blur { sigma } => self.softened(*sigma, [0.; 2]),
            Effect::DropShadow(shadow) => {
                let mut both = self;
                both.add(self.softened(shadow.sigma, shadow.offset));
                both
            }
            Effect::InnerShadow(_) => self,
            Effect::Look(look) => self.grown(f64::from(look.reach)),
        }
    }

    /// The same with fewer digits. Nothing lies outside because of that, and
    /// nothing in a scene goes on past the largest number.
    fn bounds(&self) -> Option<Bounds> {
        // The last ones of those that were there come from rounding.
        const ROUNDED: f64 = 1e-12;
        let below = |at: f64| {
            let near = at as f32;
            let below = if f64::from(near) - at > ROUNDED * at.abs() {
                near.next_down()
            } else {
                near
            };
            below.clamp(f32::MIN, f32::MAX)
        };
        (!self.is_empty()).then(|| Bounds {
            min: self.min.map(below),
            max: self.max.map(|at| -below(-at)),
        })
    }
}

impl From<Bounds> for Extent {
    fn from(bounds: Bounds) -> Self {
        Self {
            min: bounds.min.map(f64::from),
            max: bounds.max.map(f64::from),
        }
    }
}

/// From the units of a thing to those along which it is measured.
#[derive(Clone, Copy)]
struct Way([[f64; 3]; 2]);

impl Way {
    const HERE: Self = Self([[1., 0., 0.], [0., 1., 0.]]);

    /// For a thing that stands here.
    fn stand(self, place: &Place) -> Self {
        let first = [place.across, place.down].map(|row| row.map(f64::from));
        Self(self.0.map(|[a, b, c]| {
            let part = |at: usize| a * first[0][at] + b * first[1][at];
            [part(0), part(1), part(2) + c]
        }))
    }

    fn at(self, [x, y]: Point) -> Point {
        self.0.map(|[a, b, c]| a * x + b * y + c)
    }

    fn around(self, points: impl IntoIterator<Item = Point>) -> Extent {
        let mut extent = Extent::NOTHING;
        for point in points {
            extent.meet(self.at(point));
        }
        extent
    }

    fn of_box(self, extent: impl Into<Extent>) -> Extent {
        let extent = extent.into();
        if extent.is_empty() {
            return Extent::NOTHING;
        }
        let ([left, top], [right, bottom]) = (extent.min, extent.max);
        self.around([[left, top], [right, top], [left, bottom], [right, bottom]])
    }

    /// The images of a box from the zero point on.
    fn of_sides(self, sides: [f64; 2]) -> Extent {
        self.of_box(Extent {
            min: [0.; 2],
            max: sides,
        })
    }

    fn of_mesh(self, mesh: &Mesh) -> Extent {
        // No triangle may need some of the points.
        let corners = mesh.grid().triangles().as_flattened();
        self.around(corners.iter().map(|&corner| mesh.points()[corner]))
    }

    /// Exactly around it, also where it is round.
    fn of_outline(self, outline: &Outline) -> Extent {
        let mut extent = Extent::NOTHING;
        outline.any_curve(|curve| {
            let ends = self.0.map(|[a, b, c]| {
                // Along one axis it is a fraction of two sums.
                let parts = curve.iter();
                let parts = parts.map(|[x, y, weight]| [a * x + b * y + c * weight, *weight]);
                farthest(&parts.collect::<Vec<_>>())
            });
            extent.meet([ends[0][0], ends[1][0]]);
            extent.meet([ends[0][1], ends[1][1]]);
            false
        });
        extent
    }

    fn of_box_shadow(self, about: &BoxShadow) -> Extent {
        match &about.caster {
            // It falls all over the box, more or less.
            _ if about.inset => self.of_outline(&about.edge),
            Some(caster) => {
                let caster = Self::HERE.of_outline(caster);
                self.of_box(caster.softened(about.shadow.sigma, about.shadow.offset))
            }
            None => Extent::NOTHING,
        }
    }
}

/// The lowest and the highest point of a curve that runs along one axis. Its
/// points are multiplied by their weights.
fn farthest(curve: &[[f64; 2]]) -> [f64; 2] {
    // Where it turns back, a sum of three parts is zero: the first one times
    // the square of what is left of the way, the second one times both shares,
    // and the third one times the square of what is done.
    let cross = |a: usize, b: usize| curve[b][0] * curve[a][1] - curve[a][0] * curve[b][1];
    let turns = match curve.len() {
        3 => roots(cross(0, 1), cross(0, 2), cross(1, 2)),
        4 => {
            let step = |at: usize| curve[at + 1][0] - curve[at][0];
            roots(step(0), 2. * step(1), step(2))
        }
        _ => [f64::NAN; 2],
    };
    let turns = turns.into_iter().filter(|turn| (0. ..=1.).contains(turn));
    let mut ends = [f64::INFINITY, f64::NEG_INFINITY];
    for share in [0., 1.].into_iter().chain(turns) {
        let mut points = curve.to_vec();
        while points.len() > 1 {
            let between =
                |pair: &[[f64; 2]]| [0, 1].map(|n| pair[0][n] * (1. - share) + pair[1][n] * share);
            points = points.windows(2).map(between).collect();
        }
        let [at, weight] = points[0];
        ends = [ends[0].min(at / weight), ends[1].max(at / weight)];
    }
    ends
}

/// How much of the way is done where such a sum is zero.
fn roots(first: f64, both: f64, last: f64) -> [f64; 2] {
    let half = -(both + (both * both - 4. * first * last).sqrt().copysign(both)) / 2.;
    // Done, for each part that is left.
    [half / last, first / half].map(|ratio| {
        if ratio.is_infinite() {
            1.
        } else {
            ratio / (1. + ratio)
        }
    })
}

enum Step<'a> {
    Things(Iter<'a>, Way),
    /// What paints a mask gets a box of its own.
    Mask(Iter<'a>, Way),
    /// The last two boxes are those of a group and of its mask.
    Close(&'a Group, Way),
}

/// Around everything that stands in a group, along its own axes. Groups nest
/// thousands deep, so they wait on the heap.
fn around(inside: Iter<'_>) -> Extent {
    let mut boxes = vec![Extent::NOTHING];
    let mut steps = vec![Step::Things(inside, Way::HERE)];
    while let Some(step) = steps.pop() {
        let extent = match step {
            Step::Mask(things, way) => {
                boxes.push(Extent::NOTHING);
                steps.push(Step::Things(things, way));
                continue;
            }
            Step::Close(group, way) => {
                let mut last = || boxes.pop().unwrap_or(Extent::NOTHING);
                let mask = last();
                closed(group, way, last(), mask)
            }
            Step::Things(mut things, way) => {
                let Some(thing) = things.next() else {
                    continue;
                };
                steps.push(Step::Things(things, way));
                let way = way.stand(&thing.item.place);
                match &thing.item.kind {
                    Kind::Drawing(drawing) => way.of_outline(match &drawing.shape {
                        Shape::Outline(outline) => outline,
                        Shape::Mark(mark) => &mark.footprint,
                    }),
                    Kind::BoxShadow(shadow) => way.of_box_shadow(shadow),
                    Kind::Footage(frame) => way.of_sides(frame.size().map(f64::from)),
                    Kind::Bent(bent) => way.of_mesh(&bent.mesh),
                    Kind::Scene(scene) => way.of_sides(scene.extent),
                    Kind::Group(group) => {
                        let inside = if effects(group).is_empty() {
                            way
                        } else {
                            Way::HERE
                        };
                        steps.push(Step::Close(group, way));
                        steps.push(Step::Mask(thing.mask, way));
                        steps.push(Step::Things(thing.inside, inside));
                        boxes.push(Extent::NOTHING);
                        continue;
                    }
                }
            }
        };
        if let Some(last) = boxes.last_mut() {
            last.add(extent);
        }
    }
    boxes[0]
}

/// The effects of a group are measured along its own axes.
fn effects(group: &Group) -> &[Effect] {
    (group.merged.as_ref()).map_or(&[], |Merged { effects, .. }| effects)
}

/// What a group shows, once it is known where its things are and what paints
/// its mask.
fn closed(group: &Group, way: Way, inside: Extent, mask: Extent) -> Extent {
    let mut extent = match effects(group) {
        [] => inside,
        effects => way.of_box(effects.iter().fold(inside, Extent::after)),
    };
    let mask = match &group.mask {
        Some(Mask::Outline { place, outline }) => Some(way.stand(place).of_outline(outline)),
        Some(Mask::Silhouette(mesh)) => Some(way.of_mesh(mesh)),
        Some(Mask::Painted { .. }) => Some(mask),
        None => None,
    };
    let clip = group.clip.as_ref().filter(|clip| !clip.inverted);
    let clip = clip.map(|clip| {
        let mut all = Extent::NOTHING;
        clip.by
            .iter()
            .for_each(|bent| all.add(way.of_mesh(&bent.mesh)));
        all
    });
    if let Some(behind) = &group.behind {
        // Scenes limit it in one of these ways. Without any it has no box.
        extent.add(match &behind.within {
            Some(outline) => way.of_outline(outline),
            None if mask.is_some() || clip.is_some() => Extent::EVERYWHERE,
            None => Extent::NOTHING,
        });
    }
    [mask, clip]
        .into_iter()
        .flatten()
        .fold(extent, Extent::within)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Alpha, Bent, Blend, Clip, Color, Content, Drawing, Fill, Format, Grid, Ink, Items, Look,
        OpenGroup, Picture, Pixels, Reading, Rule, Scene, Shader, Shadow, Shared, Trace, Verb,
    };
    use std::sync::Arc;

    fn look(reach: f32) -> Effect {
        let shader = Shader {
            file: "look.wgsl".into(),
            text: String::new(),
        };
        Effect::Look(Look::new(Shared::new(shader), Vec::new(), reach))
    }

    fn with(effects: Vec<Effect>) -> Group {
        Group {
            merged: Some(Merged {
                effects,
                blend: Blend::Normal,
            }),
            ..Group::default()
        }
    }

    /// The boxes of all looks among the effects of a group with some things.
    fn boxes(effects: Vec<Effect>, fill: impl FnOnce(&mut Items)) -> Vec<Option<[[f32; 2]; 2]>> {
        let mut items = Items::default();
        let group = items.open();
        fill(&mut items);
        items.close(group, Place::HERE, with(effects));
        let Kind::Group(group) = &items.iter().next().unwrap().item.kind else {
            unreachable!("it is a group");
        };
        let looks = self::effects(group)
            .iter()
            .filter_map(|effect| match effect {
                Effect::Look(look) => Some(match look.within() {
                    Within::Nowhere => None,
                    Within::Box(bounds) => Some([bounds.min, bounds.max]),
                    Within::Everywhere => unreachable!("the group is closed"),
                }),
                _ => None,
            });
        looks.collect()
    }

    fn within(fill: impl FnOnce(&mut Items)) -> Option<[[f32; 2]; 2]> {
        boxes(vec![look(0.)], fill)[0]
    }

    fn drawn(outline: Outline, alpha: f32) -> Kind {
        let color = Color {
            red: 1.,
            green: 1.,
            blue: 1.,
            alpha,
        };
        Kind::Drawing(Drawing {
            shape: Shape::Outline(Shared::new(outline)),
            inks: vec![Ink {
                fill: Fill::Color(color),
                blend: Blend::Normal,
            }],
        })
    }

    fn boxed(min: [f32; 2], max: [f32; 2]) -> Outline {
        Outline::from(Bounds { min, max })
    }

    /// A box that nobody sees.
    fn clear(min: [f32; 2], max: [f32; 2]) -> Kind {
        drawn(boxed(min, max), 0.)
    }

    fn at([x, y]: [f32; 2]) -> Place {
        Place {
            across: [1., 0., x],
            down: [0., 1., y],
        }
    }

    /// Turned by a right angle and a half, and as long as it is wide.
    fn turned([x, y]: [f32; 2]) -> Place {
        Place {
            across: [1., -1., x],
            down: [1., 1., y],
        }
    }

    fn shadow(sigma: f32, offset: [f32; 2]) -> Shadow {
        let color = Color {
            red: 0.,
            green: 0.,
            blue: 0.,
            alpha: 0.,
        };
        Shadow {
            sigma,
            offset,
            color,
        }
    }

    /// Everything that shows is inside, and something shows next to each side.
    #[test]
    fn it_is_the_smallest_box_around_a_shape() {
        let mut random = 3_u32;
        let mut next = |low: f32, high: f32| {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            low + (high - low) * ((random >> 16) as f32 / 65_536.)
        };
        for number in 0..60 {
            let mut point = || [next(-20., 20.), next(-20., 20.)];
            let bounds = Bounds {
                min: [-18., -11.],
                max: [16., 13.],
            };
            let outline = match number % 5 {
                0 => Outline::Ellipse(bounds),
                1 => Outline::Box {
                    bounds,
                    radii: [[3., 9.], [17., 4.], [0., 0.], [12., 15.]],
                },
                kind => {
                    let (verb, weights) = [
                        (Verb::Quad, vec![]),
                        (Verb::Conic, vec![0.3, 1.7, 0.7]),
                        (Verb::Cubic, vec![]),
                    ][kind - 2]
                        .clone();
                    let verbs = vec![Verb::Move, verb, verb, verb];
                    let count = verbs.iter().map(|verb| verb.points()).sum();
                    let points = (0..count).map(|_| point()).collect();
                    let trace = Trace::new(verbs, points, weights, Rule::NonZero);
                    Outline::Trace(trace.unwrap())
                }
            };
            let mut part = || next(-1., 1.);
            let place = Place {
                across: [part(), part(), 60.],
                down: [part(), part(), 60.],
            };
            let area = place.across[0] * place.down[1] - place.across[1] * place.down[0];
            if area.abs() < 0.2 {
                continue;
            }
            let shape = drawn(outline, 1.);
            let [min, max] = within(|items| items.push(place, shape.clone())).unwrap();
            let mut items = Items::default();
            items.push(place, shape);
            let picture = Picture::of([120; 2], items);
            let shows = |at: Point| picture.at(at)[3] > 0.;
            let far = [0, 1].map(|axis| f64::from(max[axis] - min[axis]));
            for axis in 0..2 {
                for side in [min[axis], max[axis]].map(f64::from) {
                    let is_far = side == f64::from(max[axis]);
                    let next_to = |by: f64| {
                        (0..=4000).any(|step| {
                            let along = f64::from(step) / 4000. * (far[1 - axis] + 2.) - 1.;
                            let mut at = [0.; 2];
                            at[axis] = side + if is_far { by } else { -by };
                            at[1 - axis] = f64::from(min[1 - axis]) + along;
                            shows(at)
                        })
                    };
                    assert!(!next_to(1e-4), "{number} {axis} {side}");
                    // A sharp corner is thinner than the steps right next to it.
                    let inside = [0.01, 0.03, 0.1].iter().any(|by| next_to(-by));
                    assert!(inside, "{number} {axis} {side}");
                }
            }
        }
    }

    #[test]
    fn it_never_goes_on_without_an_end() {
        let far = f32::MAX;
        let steps = vec![look(far), look(1.), look(far)];
        let boxes = boxes(steps, |items| {
            items.push(at([100., -70.]), clear([1., 2.], [3., 4.]));
        });
        assert_eq!(boxes, [Some([[-far; 2], [far; 2]]); 3]);
    }

    #[test]
    fn what_nobody_sees_counts() {
        let two = |items: &mut Items| {
            items.push(Place::HERE, clear([10., 20.], [30., 40.]));
            items.push(at([100., 0.]), clear([0., 0.], [5., 5.]));
        };
        assert_eq!(within(two), Some([[10., 0.], [105., 40.]]));
        // Without anything there is no box, and what is squeezed adds nothing.
        assert_eq!(within(|_| ()), None);
        let flat = Place {
            across: [0.; 3],
            down: [0.; 3],
        };
        assert_eq!(
            within(|items| items.push(flat, clear([1., 1.], [2., 2.]))),
            None
        );
        let empty = Trace::new(vec![Verb::Move], vec![[7., 7.]], vec![], Rule::NonZero);
        let empty = Outline::Trace(empty.unwrap());
        assert_eq!(
            within(|items| {
                two(items);
                items.push(flat, clear([1., 1.], [2., 2.]));
                items.push(at([500., 0.]), drawn(empty, 1.));
            }),
            Some([[10., 0.], [105., 40.]])
        );
    }

    #[test]
    fn each_step_adds_as_much_as_it_can() {
        let steps = vec![
            look(0.),
            Effect::Blur { sigma: 2. },
            look(5.),
            Effect::DropShadow(shadow(1., [40., -30.])),
            look(0.),
            Effect::InnerShadow(shadow(9., [90., 90.])),
            look(1.),
        ];
        let boxes = boxes(steps, |items| {
            items.push(Place::HERE, clear([0., 0.], [10., 10.]));
        });
        let expected = [
            [[0., 0.], [10., 10.]],
            [[-11., -11.], [21., 21.]],
            [[-11., -44.], [64., 21.]],
            [[-12., -45.], [65., 22.]],
        ];
        assert_eq!(boxes, expected.map(Some));
    }

    /// Without effects, a group only moves its things.
    #[test]
    fn the_effects_of_a_child_leave_a_box_along_its_own_axes() {
        let round = || {
            let bounds = Bounds {
                min: [-10.; 2],
                max: [10.; 2],
            };
            drawn(Outline::Ellipse(bounds), 1.)
        };
        let child = |group: Group| {
            let [min, max] = within(|items| {
                let child = items.open();
                items.push(Place::HERE, round());
                items.close(child, turned([50., 50.]), group);
            })
            .unwrap();
            let sides = [50. - min[0], 50. - min[1], max[0] - 50., max[1] - 50.];
            assert!(sides.iter().all(|side| (side - sides[0]).abs() < 1e-4));
            sides[0]
        };
        let exact = 10. * 2_f32.sqrt();
        assert!((child(Group::default()) - exact).abs() < 1e-4);
        assert!((child(with(vec![])) - exact).abs() < 1e-4);
        // As a box its corners are the farthest points.
        assert_eq!(child(with(vec![Effect::Blur { sigma: 0. }])), 20.);
        assert_eq!(child(with(vec![Effect::Blur { sigma: 1. }])), 26.);
        assert_eq!(child(with(vec![look(2.)])), 24.);
    }

    #[test]
    fn a_mask_and_a_clip_take_the_rest_away() {
        let grid = Grid::new(vec![[0.; 2]; 4], vec![[0, 1, 2]]).unwrap();
        // No triangle needs the last point.
        let corners = vec![[2., 3.], [30., 3.], [2., 40.], [900., 900.]];
        let mesh = Mesh::new(Shared::new(grid), corners).unwrap();
        let image = Pixels::new([1; 2], Format::Color(Alpha::Straight), Arc::new(vec![0; 4]));
        let clip = |inverted| Clip {
            by: vec![Bent {
                image: image.clone().unwrap(),
                mesh: mesh.clone(),
            }],
            inverted,
        };
        let outline = Mask::Outline {
            place: at([4., 0.]),
            outline: Shared::new(boxed([0., 0.], [12., 90.])),
        };
        let limited = |close: &dyn Fn(&mut Items, OpenGroup)| {
            within(|items| {
                let child = items.open();
                items.push(Place::HERE, clear([0., 0.], [100., 50.]));
                close(items, child);
            })
        };
        let by =
            |group: Group| limited(&|items, child| items.close(child, Place::HERE, group.clone()));
        let all = [[0., 0.], [100., 50.]];
        assert_eq!(by(Group::default()), Some(all));
        let mask = |mask| Group {
            mask: Some(mask),
            ..Group::default()
        };
        assert_eq!(by(mask(outline.clone())), Some([[4., 0.], [16., 50.]]));
        assert_eq!(
            by(mask(Mask::Silhouette(mesh.clone()))),
            Some([[2., 3.], [30., 40.]])
        );
        for (inverted, expected) in [
            (false, [[4., 3.], [16., 40.]]),
            (true, [[4., 0.], [16., 50.]]),
        ] {
            let group = Group {
                clip: Some(clip(inverted)),
                ..mask(outline.clone())
            };
            assert_eq!(by(group), Some(expected));
        }
        let painted = limited(&|items, child| {
            let mut mask = Items::default();
            mask.push(at([90., 10.]), clear([0., 0.], [20., 20.]));
            items.close_masked(child, Place::HERE, Group::default(), mask, Reading::Alpha);
        });
        assert_eq!(painted, Some([[90., 10.], [100., 30.]]));
        // Glass shows something without any ink, as far as it is limited.
        let glass = |within: Option<Outline>, mask| {
            let group = Group {
                behind: Some(crate::Behind {
                    sigma: 3.,
                    within: within.map(Shared::new),
                }),
                mask,
                ..Group::default()
            };
            self::within(|items| {
                let child = items.open();
                items.close(child, Place::HERE, group);
            })
        };
        let small = || Some(boxed([1., 1.], [5., 6.]));
        assert_eq!(glass(small(), None), Some([[1., 1.], [5., 6.]]));
        assert_eq!(
            glass(small(), Some(outline.clone())),
            Some([[4., 1.], [5., 6.]])
        );
        assert_eq!(glass(None, Some(outline)), Some([[4., 0.], [16., 90.]]));
    }

    #[test]
    fn a_scene_and_a_video_count_as_a_whole() {
        let empty = Scene {
            extent: [80., 40.],
            background: None,
            content: Content::Flat {
                view: Place::HERE,
                items: Items::default(),
            },
            effects: Vec::new(),
        };
        let scene = Kind::Scene(Shared::new(empty));
        assert_eq!(
            within(|items| items.push(turned([0., 0.]), scene)),
            Some([[-40., 0.], [80., 120.]])
        );
        let frame = Pixels::new([2, 1], Format::Color(Alpha::Straight), Arc::new(vec![0; 8]));
        let frame = Kind::Footage(frame.unwrap());
        assert_eq!(
            within(|items| items.push(at([3., 4.]), frame)),
            Some([[3., 4.], [5., 5.]])
        );
    }

    #[test]
    fn a_box_shadow_counts_where_it_falls() {
        let fallen = |caster: Option<Outline>, inset| {
            within(|items| {
                items.push(
                    Place::HERE,
                    Kind::BoxShadow(BoxShadow {
                        edge: Shared::new(boxed([0., 0.], [20., 20.])),
                        caster,
                        shadow: shadow(2., [30., 1.]),
                        inset,
                    }),
                );
            })
        };
        let caster = || Some(boxed([-1., -1.], [21., 21.]));
        assert_eq!(fallen(caster(), false), Some([[23., -6.], [57., 28.]]));
        assert_eq!(fallen(None, false), None);
        for caster in [caster(), None] {
            assert_eq!(fallen(caster, true), Some([[0., 0.], [20., 20.]]));
        }
    }

    #[test]
    fn fewer_digits_never_make_the_box_smaller() {
        let extent = Extent {
            min: [0.1, -0.1],
            max: [0.1 + 1., 7.],
        };
        let bounds = extent.bounds().unwrap();
        for axis in 0..2 {
            assert!(f64::from(bounds.min[axis]) <= extent.min[axis]);
            assert!(f64::from(bounds.max[axis]) >= extent.max[axis]);
        }
        assert_eq!(bounds.max[1], 7.);
    }

    #[test]
    fn deep_groups_need_no_deep_stack() {
        let box_of = |depth: usize| {
            within(|items| {
                let open: Vec<_> = (0..depth).map(|_| items.open()).collect();
                items.push(Place::HERE, clear([0., 0.], [1., 1.]));
                for group in open.into_iter().rev() {
                    items.close(group, at([1., 0.]), Group::default());
                }
            })
        };
        assert_eq!(box_of(100_000), Some([[100_000., 0.], [100_001., 1.]]));
    }
}
