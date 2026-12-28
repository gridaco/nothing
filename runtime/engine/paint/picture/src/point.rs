//! What shows at one point, by nothing but the rules of this crate.
//!
//! It answers what somebody points at, and it tells the tests of a painter
//! what they should see. It is no painter: it knows no pixels, and it can't say
//! how much a scene blur leaves of a color. Sampled artwork has an explicit
//! grid, so the query evaluates its filters at just the texels it needs.
mod blend;
mod color;
mod filtered;
mod image;
mod reach;
use image::Samples;

use crate::{
    Blend, Bounds, BoxShadow, Color, Content, Effect, Group, Ink, Iter, Kind, Mask, Merged,
    Outline, Picture, Place, Point, Reading, Scene, Shape, Space,
};
use color::weighed;
use reach::Reach;

/// Red, green, blue and alpha as they are stored, all multiplied by the alpha.
pub type Shade = [f64; 4];

const NOTHING: Shade = [0.; 4];

/// Every shadow asks once more what casts it, and shadows of shadows would ask
/// forever. After this many they aren't there.
const SHADOWS: usize = 1000;

/// One sample of a picture: where it is taken, in the picture's pixels.
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    /// The point that shapes cover or don't.
    pub edges: Point,
    /// The point whose color they have there. A painter reads colors at the
    /// center of a pixel, while edges cross it anywhere.
    pub colors: Point,
    /// How far it is from there to the next pixel on the right, and to the one
    /// below. Footage is averaged over that much.
    pub pixel: [Point; 2],
}

impl From<Point> for Sample {
    /// One point, and nothing around it.
    fn from(point: Point) -> Self {
        Self {
            edges: point,
            colors: point,
            pixel: [[0.; 2]; 2],
        }
    }
}

/// A sample in the units of the things that stand there.
#[derive(Clone, Copy)]
struct Spot {
    sample: Sample,
    /// Things so near count as if they stood right there.
    reach: Reach,
}

impl Spot {
    /// The same points in the units of a thing that stands there. `None` if it
    /// is squeezed to a line.
    fn stand(&self, place: &Place) -> Option<Self> {
        let back = place.back()?;
        Self {
            sample: Sample {
                edges: back.at(self.sample.edges),
                colors: back.at(self.sample.colors),
                pixel: self.sample.pixel.map(|step| back.way(step)),
            },
            reach: self.reach.mapped(|way| back.way(way)),
        }
        .known()
    }

    fn known(self) -> Option<Self> {
        let Sample { edges, colors, .. } = self.sample;
        let known = edges.iter().chain(&colors).all(|n| n.is_finite());
        known.then_some(self)
    }

    fn moved(mut self, [x, y]: Point) -> Self {
        for point in [&mut self.sample.edges, &mut self.sample.colors] {
            *point = [point[0] + x, point[1] + y];
        }
        self
    }

    /// Where a Gaussian and an offset bring here what this one sees.
    fn softened(self, sigma: f32, [x, y]: [f32; 2]) -> Self {
        let mut spot = self.moved([-f64::from(x), -f64::from(y)]);
        spot.reach = self.reach.softened(sigma);
        spot
    }

    fn sees(&self, outline: &Outline) -> bool {
        outline.holds(self.sample.edges)
            || outline.any_curve(|curve| self.reach.meets(curve, self.sample.edges))
    }

    /// Drawing and masking use the same tessellated edges on a stored grid.
    fn covered(&self, outline: &Outline, query: Query) -> bool {
        if query == Query::Coverage && self.reach.is_point() {
            outline.covers_sample(self.sample.edges, self.sample.pixel)
        } else {
            self.sees(outline)
        }
    }

    /// Whether it sees something that is outside of an outline.
    fn sees_past(&self, outline: &Outline) -> bool {
        !outline.holds(self.sample.edges)
            || outline.any_curve(|curve| self.reach.meets(curve, self.sample.edges))
    }

    /// Take the nearest points in a box from the zero point on.
    fn stay_within(&mut self, sides: [f64; 2]) {
        for point in [&mut self.sample.edges, &mut self.sample.colors] {
            for (at, side) in point.iter_mut().zip(sides) {
                // The far edge itself is outside.
                *at = at.min(side.next_down()).max(0.);
            }
        }
    }

    /// The sides of the box that an image is averaged over.
    fn size(&self, least: Point) -> Point {
        let reach = self.reach.size();
        [0, 1].map(|axis| reach[axis].max(least[axis]).max(1.))
    }
}

impl Picture {
    /// The color at one point. A Gaussian brings everything there that is no
    /// more than three deviations away, and as strong as it was. What is
    /// softened [`Behind`](crate::Behind) a group shows as if it weren't, and a
    /// [`Look`](crate::Look) leaves everything as it is.
    pub fn at(&self, sample: impl Into<Sample>) -> Shade {
        self.query(sample.into(), &mut Samples::new(usize::MAX), Query::Point)
    }

    /// As [`at`](Self::at), with a byte budget for cached artwork samples.
    /// A single point in a filtered image may depend on its entire source.
    /// Returns `None` if the query would exceed that budget.
    pub fn at_with_limit(&self, sample: impl Into<Sample>, bytes: usize) -> Option<Shade> {
        let mut samples = Samples::new(bytes);
        let shade = self.query(sample.into(), &mut samples, Query::Point);
        (!samples.exceeded()).then_some(shade)
    }

    fn query(&self, sample: Sample, samples: &mut Samples, query: Query) -> Shade {
        let scale = Place::scaled(self.scale);
        let spot = Spot {
            sample,
            reach: Reach::default(),
        };
        let mut walk = Walk {
            query,
            colors: vec![NOTHING],
            steps: Vec::new(),
            shadows: 0,
        };
        if let Some(spot) = spot.stand(&scale) {
            walk.steps.push(Step::Scene(&self.scene, spot));
        }
        // Groups nest thousands deep, so they wait on the heap.
        while let Some(step) = walk.steps.pop() {
            walk.take(step, samples);
            if samples.exceeded() {
                break;
            }
        }
        walk.colors[0]
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Query {
    /// An exact point in a scene.
    Point,
    /// A single center represents a uniformly covered part of a grid.
    Uniform,
    /// One of the coverage samples of a stored pixel.
    Coverage,
}

struct Walk<'a> {
    query: Query,
    /// The color on every image that isn't laid down yet.
    colors: Vec<Shade>,
    steps: Vec<Step<'a>>,
    shadows: usize,
}

enum Step<'a> {
    Scene(&'a Scene, Spot),
    /// Without what its camera makes of it.
    Bare(&'a Scene, Spot),
    Things(Iter<'a>, Spot),
    /// A new image starts.
    Start,
    /// What was painted since then is laid down.
    Lay(Blend),
    /// What paints a mask is done, so the group itself can start.
    Masked(Reading, Box<Step<'a>>),
    Group {
        group: &'a Group,
        inside: Iter<'a>,
        spot: Spot,
        shows: f64,
    },
    /// A new image, after these effects.
    Image {
        effects: &'a [Effect],
        inside: Inside<'a>,
        spot: Spot,
    },
    /// The last image gets the shadow that the one before it casts.
    DropShadow(Color),
    InnerShadow(Color),
    /// Everything in a group is painted. This was there before, and so much of
    /// the group shows.
    Weigh(Shade, f64),
}

/// What stands on an image that effects change.
#[derive(Clone)]
enum Inside<'a> {
    Group(Iter<'a>),
    /// Its outermost colors go on past its edges.
    Scene(&'a Scene),
}

impl<'a> Walk<'a> {
    fn take(&mut self, step: Step<'a>, samples: &mut Samples) {
        match step {
            Step::Scene(scene, spot) => {
                if !spot.sees(&Outline::from(Bounds::of(scene.extent))) {
                    return;
                }
                if scene.effects.is_empty() {
                    return self.scene(scene, spot);
                }
                self.steps.push(Step::Lay(Blend::Normal));
                self.steps.push(Step::Image {
                    effects: &scene.effects,
                    inside: Inside::Scene(scene),
                    spot,
                });
            }
            Step::Bare(scene, spot) => self.scene(scene, spot),
            Step::Things(mut things, spot) => {
                let Some(thing) = things.next() else {
                    return;
                };
                self.steps.push(Step::Things(things, spot));
                let Some(spot) = spot.stand(&thing.item.place) else {
                    return;
                };
                match &thing.item.kind {
                    Kind::Drawing(drawing) => {
                        let shows = match &drawing.shape {
                            Shape::Outline(outline) => share(spot.covered(outline, self.query)),
                            Shape::Crisp(outline) => {
                                share(outline.covers_center(spot.sample.colors, spot.sample.pixel))
                            }
                            Shape::Mark(mark) => mark.at(spot),
                        };
                        self.ink(&drawing.inks, spot, shows, samples);
                    }
                    Kind::BoxShadow(shadow) => {
                        if shadow.falls(spot) {
                            self.lay(weighed(&shadow.shadow.color), Blend::Normal);
                        }
                    }
                    Kind::Footage(frame) => {
                        if spot.sees(&Outline::from(Bounds::of(frame.size().map(f64::from)))) {
                            let [[a, b], [c, d]] = spot.sample.pixel;
                            let size = spot.size([a.hypot(c), b.hypot(d)]);
                            self.lay(frame.color(spot.sample.colors, size), Blend::Normal);
                        }
                    }
                    Kind::Bent(bent) => self.lay(bent.at(spot, samples), Blend::Normal),
                    Kind::Scene(scene) => {
                        self.steps.push(Step::Lay(Blend::Normal));
                        self.steps.push(Step::Scene(scene, spot));
                        self.steps.push(Step::Start);
                    }
                    Kind::Group(group) => {
                        let mut open = Step::Group {
                            group,
                            inside: thing.inside,
                            spot,
                            shows: f64::from(group.opacity),
                        };
                        if let Some(Mask::Painted { reading, .. }) = &group.mask {
                            self.steps.push(Step::Masked(*reading, Box::new(open)));
                            self.steps.push(Step::Things(thing.mask, spot));
                            open = Step::Start;
                        }
                        self.steps.push(open);
                    }
                }
            }
            Step::Start => self.colors.push(NOTHING),
            Step::Lay(blend) => {
                let color = self.image();
                self.lay(color, blend);
            }
            Step::Masked(reading, group) => {
                let mask = self.image();
                let through = match reading {
                    Reading::Alpha => mask[3],
                    Reading::Brightness => 0.2126 * mask[0] + 0.7152 * mask[1] + 0.0722 * mask[2],
                    Reading::Luminance => {
                        let linear = |v: f64| {
                            if mask[3] > 0. {
                                color::light(v / mask[3]) * mask[3]
                            } else {
                                0.
                            }
                        };
                        0.2126 * linear(mask[0])
                            + 0.7152 * linear(mask[1])
                            + 0.0722 * linear(mask[2])
                    }
                };
                if let Step::Group {
                    group,
                    inside,
                    spot,
                    shows,
                } = *group
                {
                    let shows = shows * through;
                    self.steps.push(Step::Group {
                        group,
                        inside,
                        spot,
                        shows,
                    });
                }
            }
            Step::Group {
                group,
                inside,
                spot,
                shows,
            } => {
                let through = match &group.mask {
                    Some(Mask::Outline { place, outline }) => share(
                        spot.stand(place)
                            .is_some_and(|spot| spot.covered(outline, self.query)),
                    ),
                    Some(Mask::Silhouette(mesh)) => share(mesh.triangle(spot).is_some()),
                    Some(Mask::Painted { .. }) | None => 1.,
                };
                let clip = group.clip.as_ref().map_or(1., |clip| {
                    let cover = clip.by.iter().fold(NOTHING, |cover, bent| {
                        blended(bent.at(spot, samples), cover, Blend::Normal)
                    });
                    let [.., alpha] = cover;
                    if clip.inverted { 1. - alpha } else { alpha }
                });
                let below = self.colors.last().copied().unwrap_or(NOTHING);
                let shows = shows * through * clip;
                // A saturated sum must fade its source before clamping.
                let add = group
                    .merged
                    .as_ref()
                    .is_some_and(|m| m.blend == Blend::PlusLighter);
                if !add {
                    self.steps.push(Step::Weigh(below, shows));
                }
                match &group.merged {
                    Some(Merged { effects, blend }) => {
                        self.steps.push(Step::Lay(*blend));
                        if add {
                            self.steps.push(Step::Weigh(NOTHING, shows));
                        }
                        self.steps.push(Step::Image {
                            effects,
                            inside: Inside::Group(inside),
                            spot,
                        });
                    }
                    None => self.steps.push(Step::Things(inside, spot)),
                }
            }
            Step::Image {
                effects,
                inside,
                spot,
            } => self.effect(effects, inside, spot),
            Step::DropShadow(color) => {
                let ([.., cast], image) = self.cast();
                let shadow = weighed(&color).map(|part| part * cast);
                self.colors.push(blended(image, shadow, Blend::Normal));
            }
            Step::InnerShadow(color) => {
                let ([.., cast], [red, green, blue, alpha]) = self.cast();
                let share = f64::from(color.alpha) * (1. - cast);
                let shaded =
                    |part: f64, color: f32| (1. - share) * part + share * alpha * f64::from(color);
                self.colors.push([
                    shaded(red, color.red),
                    shaded(green, color.green),
                    shaded(blue, color.blue),
                    alpha,
                ]);
            }
            Step::Weigh(below, shows) => {
                if let Some(color) = self.colors.last_mut() {
                    *color = [0, 1, 2, 3].map(|n| below[n] + (color[n] - below[n]) * shows);
                }
            }
        }
    }

    fn scene(&mut self, scene: &'a Scene, spot: Spot) {
        if let Some(background) = &scene.background {
            self.lay(weighed(background), Blend::Normal);
        }
        match &scene.content {
            Content::Flat { view, items } => {
                if let Some(spot) = spot.stand(view) {
                    self.steps.push(Step::Things(items.iter(), spot));
                }
            }
            Content::Space(space) => {
                let middle = scene.extent.map(|side| -side / 2.);
                self.space(space, spot.moved(middle));
            }
        }
    }

    /// Lay down what the light from the middle of the opening meets, from the
    /// farthest plane to the nearest. The rest of the opening counts as far as
    /// it reaches.
    fn space(&mut self, space: &'a Space, spot: Spot) {
        let mut met: Vec<_> = (space.planes.iter())
            .filter_map(|plane| {
                let (there, ahead) = space.lens.meets(plane, spot)?;
                Some((ahead, plane.items.iter(), there))
            })
            .collect();
        met.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (_, items, there) in met.into_iter().rev() {
            self.steps.push(Step::Lay(Blend::Normal));
            self.steps.push(Step::Things(items, there));
            self.steps.push(Step::Start);
        }
    }

    /// Start with the last effect, because it says where to look at what the
    /// ones before it left.
    fn effect(&mut self, effects: &'a [Effect], inside: Inside<'a>, mut spot: Spot) {
        if let Inside::Scene(scene) = inside {
            spot.stay_within(scene.extent);
        }
        let Some((effect, effects)) = effects.split_last() else {
            self.steps.push(match inside {
                Inside::Group(things) => Step::Things(things, spot),
                Inside::Scene(scene) => Step::Bare(scene, spot),
            });
            self.colors.push(NOTHING);
            return;
        };
        let image = |spot| Step::Image {
            effects,
            inside: inside.clone(),
            spot,
        };
        let (shadow, step): (_, fn(Color) -> Step<'a>) = match effect {
            Effect::Blur { sigma } => {
                self.steps.push(image(spot.softened(*sigma, [0.; 2])));
                return;
            }
            Effect::Look(_) => {
                self.steps.push(image(spot));
                return;
            }
            Effect::DropShadow(shadow) => (shadow, Step::DropShadow),
            Effect::InnerShadow(shadow) => (shadow, Step::InnerShadow),
        };
        if self.shadows < SHADOWS {
            self.shadows += 1;
            self.steps.push(step(shadow.color));
            self.steps.push(image(spot));
            self.steps
                .push(image(spot.softened(shadow.sigma, shadow.offset)));
        } else {
            self.steps.push(image(spot));
        }
    }

    /// The topmost image, which is finished.
    fn image(&mut self) -> Shade {
        let color = self.colors.pop().unwrap_or(NOTHING);
        // A mask or isolated group is stored in premultiplied bytes
        // before any enclosing group reads it.
        if self.query != Query::Point {
            color.map(|c| f64::from((c * 255.).round() as u8) / 255.)
        } else {
            color
        }
    }

    /// What casts a shadow, and what it falls on.
    fn cast(&mut self) -> (Shade, Shade) {
        let image = self.image();
        (self.image(), image)
    }

    /// Lay a color on the topmost image.
    fn lay(&mut self, color: Shade, blend: Blend) {
        if let Some(below) = self.colors.last_mut() {
            *below = blended(color, *below, blend);
        }
    }

    fn ink(&mut self, inks: &[Ink], spot: Spot, shows: f64, samples: &mut Samples) {
        let Some(first) = inks.first().filter(|_| shows > 0.) else {
            return;
        };
        let pile = inks.iter().enumerate().fold(NOTHING, |pile, (above, ink)| {
            let blend = if above == 0 { Blend::Normal } else { ink.blend };
            blended(ink.fill.at(spot, samples), pile, blend)
        });
        self.lay(pile.map(|part| part * shows), first.blend);
    }
}

fn share(inside: bool) -> f64 {
    f64::from(u8::from(inside))
}

fn blended(color: Shade, below: Shade, blend: Blend) -> Shade {
    blend.apply(color, below)
}

impl BoxShadow {
    fn falls(&self, spot: Spot) -> bool {
        let from = spot.softened(self.shadow.sigma, self.shadow.offset);
        let cast = |caster: &Outline| {
            if self.inset {
                from.sees_past(caster)
            } else {
                from.sees(caster)
            }
        };
        let cast = self.caster.as_ref().map_or(self.inset, cast);
        let on = if self.inset {
            spot.sees(&self.edge)
        } else {
            spot.sees_past(&self.edge)
        };
        cast && on
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Alpha, Bent, Clip, Drawing, Fill, Format, Gradient, Grid, Items, Lens, Mesh, Pixels, Plane,
        Pose, Ramp, Shadow, Shared, Stop,
    };
    use std::sync::Arc;

    fn color(red: f32, green: f32, blue: f32, alpha: f32) -> Color {
        Color {
            red,
            green,
            blue,
            alpha,
        }
    }

    fn bounds(min: f64, max: f64) -> Bounds {
        Bounds {
            min: [min; 2],
            max: [max; 2],
        }
    }

    fn boxed(min: f64, max: f64, inks: Vec<Ink>) -> Kind {
        let outline = Outline::Box {
            bounds: bounds(min, max),
            radii: [[0.; 2]; 4],
        };
        Kind::Drawing(Drawing {
            shape: Shape::Outline(Shared::new(outline)),
            inks,
        })
    }

    fn ink(color: Color, blend: Blend) -> Ink {
        Ink {
            fill: Fill::Color(color),
            blend,
        }
    }

    fn near(a: Shade, b: Shade) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
    }

    #[test]
    fn inks_are_piled_before_the_lowest_one_blends() {
        let mut items = Items::default();
        items.push(
            Place::HERE,
            boxed(0., 9., vec![ink(color(0.5, 0.5, 1., 1.), Blend::Normal)]),
        );
        let inks = vec![
            ink(color(1., 0.5, 0., 1.), Blend::Multiply),
            ink(color(0.5, 0., 0., 0.5), Blend::Screen),
        ];
        items.push(Place::HERE, boxed(0., 5., inks));
        let picture = Picture::of([9; 2], items);
        // The pile is 1 - (1 - 1)(1 - 0.25), 0.5 and 0, and it darkens blue.
        assert!(near(picture.at([1.; 2]), [0.5, 0.25, 0., 1.]));
        assert!(near(picture.at([7.; 2]), [0.5, 0.5, 1., 1.]));
    }

    #[test]
    fn a_group_shows_as_far_as_mask_clip_and_opacity_say() {
        let white = || ink(color(1., 1., 1., 1.), Blend::Normal);
        let grid = Grid::new(vec![[0., 0.], [1., 0.], [0., 1.]], vec![[0, 1, 2]]).unwrap();
        let mesh = Mesh::new(Shared::new(grid), vec![[0., 0.], [40., 0.], [0., 40.]]).unwrap();
        let half = Pixels::new(
            [1; 2],
            Format::Color(Alpha::Straight),
            Arc::new(vec![255, 0, 0, 51]),
        );
        let clip = |inverted| Clip {
            by: vec![Bent {
                image: half.clone().unwrap().into(),
                mesh: mesh.clone(),
            }],
            inverted,
        };
        let show = |clip, reading, blend: Option<Blend>| {
            let mut mask = Items::default();
            mask.push(
                Place::HERE,
                boxed(0., 9., vec![ink(color(1., 0., 0., 0.5), Blend::Normal)]),
            );
            let mut items = Items::default();
            let below = vec![ink(color(0., 0., 1., 0.5), Blend::Normal)];
            items.push(Place::HERE, boxed(0., 9., below));
            let group = items.open();
            items.push(Place::HERE, boxed(0., 9., vec![white()]));
            let about = Group {
                clip,
                merged: blend.map(Merged::new),
                opacity: 0.5,
                ..Group::default()
            };
            items.close_masked(group, Place::HERE, about, mask, reading);
            Picture::of([9; 2], items).at([4.; 2])
        };
        let mixed = |shows: f64| {
            let part = |from: f64, to: f64| from + (to - from) * shows;
            [part(0., 1.), part(0., 1.), part(0.5, 1.), part(0.5, 1.)]
        };
        let red = f64::from(0.2126_f32);
        for (shown, shows) in [
            (show(None, Reading::Alpha, None), 0.25),
            (show(None, Reading::Alpha, Some(Blend::Normal)), 0.25),
            (show(None, Reading::Brightness, None), 0.25 * red),
            (show(Some(clip(false)), Reading::Alpha, None), 0.05),
            (show(Some(clip(true)), Reading::Alpha, None), 0.2),
        ] {
            assert!(near(shown, mixed(shows)), "{shown:?} {:?}", mixed(shows));
        }
        // White that multiplies changes only what is see-through.
        let multiplied = show(None, Reading::Alpha, Some(Blend::Multiply));
        assert!(
            near(multiplied, [0.125, 0.125, 0.625, 0.625]),
            "{multiplied:?}"
        );
    }

    #[test]
    fn colors_are_read_at_a_point_of_their_own() {
        let stop = |at, red| Stop {
            at,
            color: color(red, 0., 0., 1.),
        };
        let gradient = Gradient::new(
            Ramp::Linear {
                from: [0.; 2],
                to: [10., 0.],
            },
            vec![stop(0., 0.), stop(0.5, 1.), stop(0.5, 0.), stop(1., 0.5)],
        )
        .unwrap();
        let fill = Fill::Gradient(gradient);
        let mut items = Items::default();
        let blend = Blend::Normal;
        items.push(Place::HERE, boxed(0., 10., vec![Ink { fill, blend }]));
        let picture = Picture::of([10; 2], items);
        let red = |edges: f64, colors: f64| {
            let sample = Sample {
                colors: [colors, 5.],
                ..Sample::from([edges, 5.])
            };
            picture.at(sample)[0]
        };
        assert!((red(9.9, 2.5) - 0.5).abs() < 1e-9);
        assert!((red(9.9, 5.) - 0.).abs() < 1e-9);
        assert!((red(9.9, 12.) - 0.5).abs() < 1e-9);
        assert_eq!(red(10.1, 2.5), 0.);
    }

    #[test]
    fn footage_that_shrinks_is_averaged() {
        let bytes = [0, 100, 200, 60].map(|gray| [gray, gray, gray, 255]);
        let frame = Pixels::new(
            [4, 1],
            Format::Color(Alpha::Opaque),
            Arc::new(bytes.concat()),
        );
        let gray = |scale: f64, at: f64| {
            let mut items = Items::default();
            let place = Place {
                across: [scale, 0., 0.],
                down: [0., scale, 0.],
            };
            items.push(place, Kind::Footage(frame.clone().unwrap()));
            let sample = Sample {
                pixel: [[1., 0.], [0., 1.]],
                ..Sample::from([at, 0.])
            };
            (Picture::of([8, 1], items).at(sample)[0] * 255.).round()
        };
        // Four on two pixels, four on one, and three quarters of a pixel each.
        assert_eq!([gray(0.5, 0.5), gray(0.5, 1.5)], [50., 130.]);
        assert_eq!(gray(0.25, 0.5), 90.);
        assert_eq!(gray(0.75, 0.5), 25.);
        // One that grows is read between its pixels.
        assert_eq!([gray(1., 1.5), gray(1., 2.)], [100., 150.]);
        assert_eq!([gray(2., 3.), gray(2., 4.)], [100., 150.]);
        // All of it fits on a small part of a pixel.
        assert_eq!([gray(0.01, 0.01), gray(1e-6, 0.)], [90.; 2]);
    }

    #[test]
    fn deep_groups_need_no_deep_stack() {
        let mut items = Items::default();
        let open: Vec<_> = (0..100_000).map(|_| items.open()).collect();
        items.push(
            Place::HERE,
            boxed(0., 9., vec![ink(color(1., 0., 0., 1.), Blend::Normal)]),
        );
        for group in open.into_iter().rev() {
            items.close(group, Place::HERE, Group::default());
        }
        assert_eq!(Picture::of([9; 2], items).at([1.; 2]), [1., 0., 0., 1.]);
    }

    /// A white ball with a radius of 10 around a point, in a group with these
    /// effects.
    fn ball([x, y]: Point, effects: Vec<Effect>) -> Picture {
        let outline = Outline::Ellipse(Bounds {
            min: [x - 10., y - 10.],
            max: [x + 10., y + 10.],
        });
        let mut items = Items::default();
        let group = items.open();
        items.push(
            Place::HERE,
            Kind::Drawing(Drawing {
                shape: Shape::Outline(Shared::new(outline)),
                inks: vec![ink(color(1., 1., 1., 1.), Blend::Normal)],
            }),
        );
        let merged = Some(Merged {
            effects,
            blend: Blend::Normal,
        });
        let about = Group {
            merged,
            ..Group::default()
        };
        // Everything is twice as wide.
        let wide = Place {
            across: [2., 0., 0.],
            down: [0., 1., 0.],
        };
        items.close(group, wide, about);
        Picture::of([200, 100], items)
    }

    #[test]
    fn a_blur_brings_things_as_far_as_it_reaches() {
        let blurs = |sigmas: &[f32]| {
            let blurs = sigmas.iter().map(|&sigma| Effect::Blur { sigma });
            ball([50., 50.], blurs.collect())
        };
        // Two that follow each other are one with 5 = (9 + 16)^1/2.
        for (picture, radius) in [
            (blurs(&[]), 10.),
            (blurs(&[4.]), 22.),
            (blurs(&[3., 4.]), 25.),
        ] {
            for step in 0..90 {
                let (sine, cosine) = f64::from(step * 4).to_radians().sin_cos();
                let shows = |radius: f64| {
                    picture.at([(50. + cosine * radius) * 2., 50. + sine * radius])[3] > 0.
                };
                assert!(shows(radius - 1e-3), "{radius} at {step}");
                assert!(!shows(radius + 1e-3), "{radius} at {step}");
            }
        }
    }

    #[test]
    fn a_shadow_falls_beside_what_casts_it() {
        let shadow = Shadow {
            sigma: 1.,
            offset: [20., 0.],
            color: color(1., 0., 0., 0.5),
        };
        let red = [0.5, 0., 0., 0.5];
        let white = [1.; 4];
        let drop = ball([30., 50.], vec![Effect::DropShadow(shadow)]);
        for (x, there) in [
            (19., NOTHING),
            (21., white),
            (39., white),
            (41., red),
            (62.9, red),
            (63.1, NOTHING),
        ] {
            assert_eq!(drop.at([x * 2., 50.]), there, "{x}");
        }
        // The other way round only what the caster leaves free is shaded.
        let inner = ball([30., 50.], vec![Effect::InnerShadow(shadow)]);
        for (x, there) in [
            (19., NOTHING),
            (21., [1., 0.5, 0.5, 1.]),
            (39.9, white),
            (41., NOTHING),
        ] {
            assert_eq!(inner.at([x * 2., 50.]), there, "{x}");
        }
        let boxed = |inset| {
            let edge = Outline::from(bounds(10., 40.));
            let mut items = Items::default();
            let shadow = BoxShadow {
                edge: Shared::new(edge.clone()),
                caster: Some(edge),
                shadow,
                inset,
            };
            items.push(Place::HERE, Kind::BoxShadow(shadow));
            let picture = Picture::of([100, 50], items);
            [15., 32., 34., 50., 62., 64.].map(|x| picture.at([x, 25.])[3] > 0.)
        };
        assert_eq!(boxed(false), [false, false, false, true, true, false]);
        assert_eq!(boxed(true), [true, true, false, false, false, false]);
    }

    #[test]
    fn shadows_of_shadows_come_to_an_end() {
        let shadow = Effect::DropShadow(Shadow {
            sigma: 1.,
            offset: [1., 1.],
            color: color(0., 0., 0., 1.),
        });
        let picture = ball([30., 50.], vec![shadow; 60]);
        assert_eq!(picture.at([60., 50.]), [1.; 4]);
        assert_eq!(picture.at([5., 50.]), NOTHING);
    }

    #[test]
    fn a_lens_shows_what_its_light_meets_first() {
        let lens = Lens {
            pose: Pose::at([50., 50., 200.]),
            projection: 200.,
            radius: 0.,
            focus: 200.,
            near: 1.,
            far: 1000.,
        };
        // Both are red on the left and blue on the right, each half as wide as
        // the scene. One faces the camera, the other one is turned so that its
        // right side comes near.
        let plane = |pose| {
            let side = |x: f64, color| {
                let edge = Bounds {
                    min: [x, -25.],
                    max: [x + 25., 25.],
                };
                Kind::Drawing(Drawing {
                    shape: Shape::Outline(Shared::new(Outline::from(edge))),
                    inks: vec![ink(color, Blend::Normal)],
                })
            };
            let mut items = Items::default();
            items.push(Place::HERE, side(-25., color(1., 0., 0., 1.)));
            items.push(Place::HERE, side(0., color(0., 0., 1., 1.)));
            Plane { pose, items }
        };
        let half = std::f64::consts::FRAC_1_SQRT_2;
        let turned = Pose {
            position: [50., 50., 0.],
            axes: [[half, 0., half], [0., 1., 0.], [-half, 0., half]],
        };
        let picture = |lens, planes| Picture {
            size: [100; 2],
            scale: [1.; 2],
            scene: Scene {
                extent: [100.; 2],
                background: Some(color(0., 1., 0., 1.)),
                content: Content::Space(Space { lens, planes }),
                effects: Vec::new(),
            },
        };
        let (red, green, blue) = ([1., 0., 0., 1.], [0., 1., 0., 1.], [0., 0., 1., 1.]);
        let one = picture(lens, vec![plane(turned)]);
        // Its right end is 25 * 2^-1/2 nearer and as far to the side, so it
        // lands at 50 + 17.68 * 200 / 182.32.
        for (x, there) in [
            (33., green),
            (34., red),
            (49., red),
            (51., blue),
            (69.3, blue),
            (69.5, green),
        ] {
            assert_eq!(one.at([x, 50.]), there, "{x}");
        }
        // Moved by a quarter, the flat one shows blue where the other is red.
        let flat = plane(Pose::at([37.5, 50., 0.]));
        let two = picture(lens, vec![flat, plane(turned)]);
        assert_eq!([49., 51., 61.].map(|x| two.at([x, 50.])), [blue; 3]);
        assert_eq!([13., 37.].map(|x| two.at([x, 50.])), [red; 2]);
        assert_eq!(two.at([43., 50.]), blue);
        // Out of focus a plane counts as far as its light spreads.
        let open = Lens {
            radius: 4.,
            focus: 400.,
            ..lens
        };
        let spread = picture(open, vec![plane(Pose::at([50., 50., 0.]))]);
        let shown = [22.9, 23.1, 76.9, 77.1].map(|x| spread.at([x, 50.]) != green);
        assert_eq!(shown, [false, true, true, false]);
    }

    #[test]
    fn a_camera_shows_the_edge_of_its_scene_past_it() {
        let shadow = |by| {
            Effect::DropShadow(Shadow {
                sigma: 0.,
                offset: [by, 0.],
                color: color(1., 0., 0., 1.),
            })
        };
        // Half of the left third of the scene is there, and the right third.
        let picture = |effects| {
            let mut items = Items::default();
            let half = vec![ink(color(0., 0., 1., 0.5), Blend::Normal)];
            items.push(Place::HERE, boxed(0., 10., half));
            let right = Place {
                across: [1., 0., 20.],
                ..Place::HERE
            };
            let full = vec![ink(color(0., 1., 0., 1.), Blend::Normal)];
            items.push(right, boxed(0., 10., full));
            let mut picture = Picture::of([30, 10], items);
            picture.scene.effects = effects;
            picture
        };
        let (blue, green, red) = ([0., 0., 0.5, 0.5], [0., 1., 0., 1.], [1., 0., 0., 1.]);
        let mixed = [0.25, 0., 0.5, 0.75];
        for (effects, expected) in [
            (vec![], [blue, NOTHING, green]),
            // The shadow comes from the left, where the edge goes on.
            (vec![shadow(10.)], [mixed, [0.5, 0., 0., 0.5], green]),
            // And from the right.
            (vec![shadow(-10.)], [blue, red, green]),
            (vec![shadow(-100.)], [[0.5, 0., 0.5, 1.], red, green]),
        ] {
            let picture = picture(effects);
            let shown = [5., 15., 25.].map(|x| picture.at([x, 5.]));
            for (shown, expected) in shown.into_iter().zip(expected) {
                assert!(near(shown, expected), "{shown:?} {expected:?}");
            }
        }
        // Nothing of it shows past the edge itself.
        assert_eq!(picture(vec![shadow(10.)]).at([31., 5.]), NOTHING);
    }
}
