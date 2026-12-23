//! What shows at one point, by nothing but the rules of this crate.
//!
//! It answers what somebody points at, and it tells the tests of a painter
//! what they should see. It is no painter: it knows no pixels, and it can't say
//! how much a blur leaves of a color.
use crate::{
    Bent, Blend, Bounds, Content, Fill, Gradient, Group, Ink, Iter, Kind, Mark, Mask, Merged, Mesh,
    Outline, Picture, Pixels, Place, Ramp, Reading, Rule, Scene, Shape, Tone, Trace, Verb,
};

type Point = [f64; 2];

/// Red, green, blue and alpha as they are stored, all multiplied by the alpha.
pub type Shade = [f64; 4];

const NOTHING: Shade = [0.; 4];

/// Where to look at a picture, in its pixels.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// The point that shapes cover or don't.
    pub edges: Point,
    /// The point whose color they have there. A painter reads colors at the
    /// center of a pixel, while edges cross it anywhere.
    pub colors: Point,
    /// How far it is from there to the next pixel on the right, and to the one
    /// below. Footage is averaged over that much.
    pub pixel: [Point; 2],
}

impl From<Point> for Look {
    /// One point, and nothing around it.
    fn from(point: Point) -> Self {
        Self {
            edges: point,
            colors: point,
            pixel: [[0.; 2]; 2],
        }
    }
}

impl Look {
    /// The same points in the units of a thing that stands there. `None` if it
    /// is squeezed to a line.
    fn stand(&self, place: &Place) -> Option<Self> {
        let ([a, b, c], [d, e, f]) = (place.across.map(f64::from), place.down.map(f64::from));
        let area = a * e - b * d;
        let along = |[x, y]: Point| [(e * x - b * y) / area, (a * y - d * x) / area];
        let back = |[x, y]: Point| along([x - c, y - f]);
        let there = Self {
            edges: back(self.edges),
            colors: back(self.colors),
            pixel: self.pixel.map(along),
        };
        let known = there
            .edges
            .iter()
            .chain(&there.colors)
            .all(|n| n.is_finite());
        known.then_some(there)
    }
}

impl Picture {
    /// The color at one point. What an effect changes shows as if the effect
    /// weren't there.
    pub fn at(&self, look: impl Into<Look>) -> Shade {
        let scale = Place {
            across: [self.scale[0], 0., 0.],
            down: [0., self.scale[1], 0.],
        };
        let mut colors = vec![NOTHING];
        if let Some(look) = look.into().stand(&scale) {
            let mut steps = vec![Step::Scene(&self.scene, look)];
            // Groups nest thousands deep, so they wait on the heap.
            while let Some(step) = steps.pop() {
                step.take(&mut colors, &mut steps);
            }
        }
        colors[0]
    }
}

enum Step<'a> {
    Scene(&'a Scene, Look),
    Things(Iter<'a>, Look),
    /// A new image starts.
    Start,
    /// What was painted since then is laid down.
    Lay(Blend),
    /// What paints a mask is done, so the group itself can start.
    Masked(Reading, Box<Step<'a>>),
    Group {
        group: &'a Group,
        inside: Iter<'a>,
        look: Look,
        shows: f64,
    },
    /// Everything in a group is painted. This was there before, and so much of
    /// the group shows.
    Weigh(Shade, f64),
}

impl<'a> Step<'a> {
    fn take(self, colors: &mut Vec<Shade>, steps: &mut Vec<Self>) {
        match self {
            Self::Scene(scene, look) => {
                let edges = Bounds {
                    min: [0.; 2],
                    max: scene.extent.map(|side| side as f32),
                };
                if !within(&edges, look.edges) {
                    return;
                }
                if let Some(background) = &scene.background {
                    lay(colors, weighed(background), Blend::Normal);
                }
                if let Content::Flat { view, items } = &scene.content
                    && let Some(look) = look.stand(view)
                {
                    steps.push(Self::Things(items.iter(), look));
                }
            }
            Self::Things(mut things, look) => {
                let Some(thing) = things.next() else {
                    return;
                };
                steps.push(Self::Things(things, look));
                let Some(look) = look.stand(&thing.item.place) else {
                    return;
                };
                match &thing.item.kind {
                    Kind::Drawing(drawing) => {
                        let shows = match &drawing.shape {
                            Shape::Outline(outline) => share(outline.holds(look.edges)),
                            Shape::Mark(mark) => mark.at(look),
                        };
                        ink(colors, &drawing.inks, look.colors, shows);
                    }
                    Kind::BoxShadow(shadow) => {
                        let [x, y] = shadow.shadow.offset.map(f64::from);
                        let from = [look.edges[0] - x, look.edges[1] - y];
                        let caster = shadow.caster.as_ref();
                        let cast = caster.is_some_and(|caster| caster.holds(from));
                        let edge = shadow.edge.holds(look.edges);
                        if edge == shadow.inset && cast != shadow.inset {
                            lay(colors, weighed(&shadow.shadow.color), Blend::Normal);
                        }
                    }
                    Kind::Footage(frame) => {
                        let edges = Bounds {
                            min: [0.; 2],
                            max: frame.size().map(|side| side as f32),
                        };
                        if within(&edges, look.edges) {
                            let [[a, b], [c, d]] = look.pixel;
                            let size = [a.hypot(c), b.hypot(d)].map(|size| size.max(1.));
                            lay(colors, frame.color(look.colors, size), Blend::Normal);
                        }
                    }
                    Kind::Bent(bent) => lay(colors, bent.at(look), Blend::Normal),
                    Kind::Scene(scene) => {
                        steps.push(Self::Lay(Blend::Normal));
                        steps.push(Self::Scene(scene, look));
                        steps.push(Self::Start);
                    }
                    Kind::Group(group) => {
                        let mut open = Self::Group {
                            group,
                            inside: thing.inside,
                            look,
                            shows: f64::from(group.opacity),
                        };
                        if let Some(Mask::Painted { reading, .. }) = &group.mask {
                            steps.push(Self::Masked(*reading, Box::new(open)));
                            steps.push(Self::Things(thing.mask, look));
                            open = Self::Start;
                        }
                        steps.push(open);
                    }
                }
            }
            Self::Start => colors.push(NOTHING),
            Self::Lay(blend) => {
                if let Some(color) = colors.pop() {
                    lay(colors, color, blend);
                }
            }
            Self::Masked(reading, group) => {
                let mask = colors.pop().unwrap_or(NOTHING);
                let through = match reading {
                    Reading::Alpha => mask[3],
                    Reading::Brightness => 0.2126 * mask[0] + 0.7152 * mask[1] + 0.0722 * mask[2],
                };
                if let Self::Group {
                    group,
                    inside,
                    look,
                    shows,
                } = *group
                {
                    let shows = shows * through;
                    steps.push(Self::Group {
                        group,
                        inside,
                        look,
                        shows,
                    });
                }
            }
            Self::Group {
                group,
                inside,
                look,
                shows,
            } => {
                let through = match &group.mask {
                    Some(Mask::Outline { place, outline }) => {
                        share((look.stand(place)).is_some_and(|look| outline.holds(look.edges)))
                    }
                    Some(Mask::Silhouette(mesh)) => share(mesh.triangle(look.edges).is_some()),
                    Some(Mask::Painted { .. }) | None => 1.,
                };
                let clip = group.clip.as_ref().map_or(1., |clip| {
                    let mut cover = vec![NOTHING];
                    for bent in &clip.by {
                        lay(&mut cover, bent.at(look), Blend::Normal);
                    }
                    let [.., alpha] = cover[0];
                    if clip.inverted { 1. - alpha } else { alpha }
                });
                let below = colors.last().copied().unwrap_or(NOTHING);
                steps.push(Self::Weigh(below, shows * through * clip));
                if let Some(Merged { blend, .. }) = &group.merged {
                    colors.push(NOTHING);
                    steps.push(Self::Lay(*blend));
                }
                steps.push(Self::Things(inside, look));
            }
            Self::Weigh(below, shows) => {
                if let Some(color) = colors.last_mut() {
                    *color = [0, 1, 2, 3].map(|n| below[n] + (color[n] - below[n]) * shows);
                }
            }
        }
    }
}

fn share(inside: bool) -> f64 {
    f64::from(u8::from(inside))
}

fn weighed(color: &crate::Color) -> Shade {
    let alpha = f64::from(color.alpha);
    let part = |part: f32| f64::from(part) * alpha;
    [part(color.red), part(color.green), part(color.blue), alpha]
}

/// Lay a color on the topmost image.
fn lay(colors: &mut [Shade], color: Shade, blend: Blend) {
    if let Some(below) = colors.last_mut() {
        *below = blended(color, *below, blend);
    }
}

/// The formula of [`Blend`].
fn blended(color: Shade, below: Shade, blend: Blend) -> Shade {
    let (u, v) = (color[3], below[3]);
    let channel = |n: usize| {
        let (s, d) = (color[n], below[n]);
        // Multiplied by both alphas.
        let both = match blend {
            Blend::Normal => s * v,
            Blend::Multiply => s * d,
            Blend::Screen => s * v + d * u - s * d,
        };
        s * (1. - v) + d * (1. - u) + both
    };
    [channel(0), channel(1), channel(2), u + v - u * v]
}

fn ink(colors: &mut [Shade], inks: &[Ink], at: Point, shows: f64) {
    let Some(first) = inks.first().filter(|_| shows > 0.) else {
        return;
    };
    let pile = inks.iter().enumerate().fold(NOTHING, |pile, (above, ink)| {
        let blend = if above == 0 { Blend::Normal } else { ink.blend };
        blended(ink.fill.at(at), pile, blend)
    });
    lay(colors, pile.map(|part| part * shows), first.blend);
}

impl Fill {
    fn at(&self, at: Point) -> Shade {
        match self {
            Self::Color(color) => weighed(color),
            Self::Gradient(gradient) => gradient.at(at),
            Self::Image { pixels, place } => match Look::from(at).stand(place) {
                Some(look) => pixels.color(look.colors, [1.; 2]),
                None => NOTHING,
            },
        }
    }
}

impl Gradient {
    fn at(&self, [x, y]: Point) -> Shade {
        let from = |center: [f32; 2]| [x - f64::from(center[0]), y - f64::from(center[1])];
        let t = match self.ramp {
            Ramp::Linear { from: start, to } => {
                let [dx, dy] = [0, 1].map(|axis| f64::from(to[axis]) - f64::from(start[axis]));
                let [x, y] = from(start);
                (x * dx + y * dy) / (dx * dx + dy * dy)
            }
            Ramp::Radial { center, radius } => {
                let [x, y] = from(center);
                x.hypot(y) / f64::from(radius)
            }
            Ramp::Sweep { center } => {
                let [x, y] = from(center);
                (y.atan2(x) / std::f64::consts::TAU).rem_euclid(1.)
            }
            Ramp::Diamond { center, radii } => {
                let [x, y] = from(center);
                x.abs() / f64::from(radii[0]) + y.abs() / f64::from(radii[1])
            }
        };
        let after = self.stops.iter().position(|stop| f64::from(stop.at) > t);
        let mix = |last: &crate::Stop, next: &crate::Stop| {
            let share = (t - f64::from(last.at)) / (f64::from(next.at) - f64::from(last.at));
            let part = |of: fn(&crate::Color) -> f32| {
                let [last, next] = [last, next].map(|stop| f64::from(of(&stop.color)));
                last + (next - last) * share
            };
            let alpha = part(|color| color.alpha);
            [
                part(|color| color.red) * alpha,
                part(|color| color.green) * alpha,
                part(|color| color.blue) * alpha,
                alpha,
            ]
        };
        match (after, self.stops.first(), self.stops.last()) {
            (Some(0), Some(first), _) => weighed(&first.color),
            (Some(next), ..) => mix(&self.stops[next - 1], &self.stops[next]),
            (None, _, Some(last)) => weighed(&last.color),
            _ => NOTHING,
        }
    }
}

impl Pixels {
    /// The average of all pixels that a box around a point covers, or the
    /// nearest ones if it covers none. A box as large as a pixel changes evenly
    /// from one to the next.
    fn color(&self, at: Point, size: [f64; 2]) -> Shade {
        let axis = |axis: usize| {
            let last = f64::from(self.size()[axis].saturating_sub(1));
            let low = (at[axis] - size[axis] / 2.).clamp(0., last);
            let high = (at[axis] + size[axis] / 2.).clamp(1., last + 1.);
            let covered = |start: f64| high.min(start + 1.) - low.max(start);
            let all = low as usize..high.ceil() as usize;
            let parts = all.map(|start| (start, covered(start as f64) / (high - low)));
            parts.collect::<Vec<_>>()
        };
        let (rows, columns) = (axis(1), axis(0));
        let mut color = NOTHING;
        for (y, down) in rows {
            for &(x, across) in &columns {
                let first = (y * self.size()[0] as usize + x) * 4;
                let Some(pixel) = self.bytes().get(first..first + 4) else {
                    continue;
                };
                let stored = [0, 1, 2, 3].map(|n| f64::from(pixel[n]) / 255.);
                let alpha = match self.format() {
                    crate::Format::Color(crate::Alpha::Straight) => stored[3],
                    _ => 1.,
                };
                for (n, part) in color.iter_mut().enumerate() {
                    let weight = if n < 3 { alpha } else { 1. };
                    *part += stored[n] * weight * across * down;
                }
            }
        }
        color
    }
}

impl Mark {
    /// How strong its ink is.
    fn at(&self, look: Look) -> f64 {
        match &self.tone {
            // As if the artwork were solid. How it is bent is the painter's.
            Tone::Bent(_) => share(self.footprint.holds(look.edges)),
            Tone::Scattered {
                artwork,
                copies,
                overlap,
            } => copies.iter().fold(0., |tone, place| {
                let copy = Look::from(look.edges).stand(place);
                let copy = copy.map_or(0., |look| artwork.coverage(look.edges));
                overlap.combine(tone, copy)
            }) as f64,
        }
    }
}

impl Mesh {
    /// The last triangle that holds a point, and how far along its first and
    /// its second side the point is.
    fn triangle(&self, at: Point) -> Option<([usize; 3], Point)> {
        let triangles = self.grid().triangles().iter().rev();
        triangles
            .filter_map(|corners| Some((*corners, self.along(corners, at)?)))
            .find(|(_, [u, v])| *u >= 0. && *v >= 0. && u + v <= 1.)
    }

    fn along(&self, corners: &[usize; 3], at: Point) -> Option<Point> {
        let [a, b, c] = corners.map(|corner| self.points()[corner]);
        let [b, c, at] = [b, c, at].map(|point| [point[0] - a[0], point[1] - a[1]]);
        let cross = |a: Point, b: Point| a[0] * b[1] - a[1] * b[0];
        let area = cross(b, c);
        (area != 0.).then(|| [cross(at, c) / area, cross(b, at) / area])
    }
}

impl Bent {
    fn at(&self, look: Look) -> Shade {
        let Some((corners, _)) = self.mesh.triangle(look.edges) else {
            return NOTHING;
        };
        let Some([u, v]) = self.mesh.along(&corners, look.colors) else {
            return NOTHING;
        };
        let [a, b, c] = corners.map(|corner| self.mesh.grid().rest()[corner]);
        let on_image = |axis: usize| a[axis] + (b[axis] - a[axis]) * u + (c[axis] - a[axis]) * v;
        self.image.color([on_image(0), on_image(1)], [1.; 2])
    }
}

fn within(bounds: &Bounds, at: Point) -> bool {
    (0..2).all(|axis| {
        f64::from(bounds.min[axis]) <= at[axis] && at[axis] < f64::from(bounds.max[axis])
    })
}

impl Outline {
    /// Whether a point is inside, in the outline's units.
    pub fn holds(&self, at: [f64; 2]) -> bool {
        match self {
            Self::Ellipse(bounds) => {
                let away = [0, 1].map(|axis| {
                    let [min, max] = [bounds.min, bounds.max].map(|end| f64::from(end[axis]));
                    (at[axis] - (min + max) / 2.) / ((max - min) / 2.)
                });
                away[0] * away[0] + away[1] * away[1] < 1.
            }
            Self::Box { bounds, radii } => within(bounds, at) && !cut_off(bounds, radii, at),
            Self::Trace(trace) => trace.holds(at),
        }
    }
}

/// Whether a point in a box lies outside of its round corners.
fn cut_off(bounds: &Bounds, radii: &[[f32; 2]; 4], at: Point) -> bool {
    let sides = [[false, false], [true, false], [true, true], [false, true]];
    sides.into_iter().zip(radii).any(|(far, radius)| {
        // How far the point is from where the corner starts to turn, in radii.
        let past = [0, 1].map(|axis| {
            let radius = f64::from(radius[axis]);
            let from_edge = if far[axis] {
                f64::from(bounds.max[axis]) - at[axis]
            } else {
                at[axis] - f64::from(bounds.min[axis])
            };
            (radius - from_edge) / radius
        });
        past.iter().all(|&past| past > 0.) && past[0] * past[0] + past[1] * past[1] > 1.
    })
}

impl Trace {
    fn holds(&self, at: Point) -> bool {
        let mut points = self.points().iter().map(|point| point.map(f64::from));
        let mut weights = self.weights().iter().map(|&weight| f64::from(weight));
        let mut next = || points.next().unwrap_or_default();
        let ([mut start, mut here], mut turns) = ([[0.; 2]; 2], 0);
        for verb in self.verbs() {
            // Points of a curve, each with its weight.
            let curve: &[[f64; 3]] = match verb {
                Verb::Move => {
                    turns += crossings(&[plain(here), plain(start)], at);
                    start = next();
                    here = start;
                    continue;
                }
                Verb::Close => &[plain(here), plain(start)],
                Verb::Line => &[plain(here), plain(next())],
                Verb::Quad => &[plain(here), plain(next()), plain(next())],
                Verb::Conic => {
                    let ([x, y], weight) = (next(), weights.next().unwrap_or(1.));
                    &[plain(here), [x * weight, y * weight, weight], plain(next())]
                }
                Verb::Cubic => &[plain(here), plain(next()), plain(next()), plain(next())],
            };
            turns += crossings(curve, at);
            if let Some([x, y, _]) = curve.last() {
                here = [*x, *y];
            }
        }
        turns += crossings(&[plain(here), plain(start)], at);
        match self.rule() {
            Rule::NonZero => turns != 0,
            Rule::EvenOdd => turns % 2 != 0,
        }
    }
}

fn plain([x, y]: Point) -> [f64; 3] {
    [x, y, 1.]
}

/// How often a curve crosses the level line to the right of a point: down
/// minus up. All weights are above zero, so the curve stays between its
/// points.
fn crossings(curve: &[[f64; 3]], at: Point) -> i32 {
    // So deep only a hair is left.
    const DEEPEST: u32 = 48;
    let mut total = 0;
    let mut parts = vec![(curve.to_vec(), 0)];
    while let Some((curve, depth)) = parts.pop() {
        let place = |[x, y, weight]: &[f64; 3]| [x / weight, y / weight];
        let all = |test: &dyn Fn(Point) -> bool| curve.iter().map(place).all(test);
        let (first, last) = (place(&curve[0]), place(&curve[curve.len() - 1]));
        if all(&|[_, y]| y <= at[1]) || all(&|[_, y]| y > at[1]) || all(&|[x, _]| x <= at[0]) {
            continue;
        }
        // Everything lies to the right, so only the ends count.
        let ends = i32::from(first[1] <= at[1]) - i32::from(last[1] <= at[1]);
        if all(&|[x, _]| x > at[0]) || depth == DEEPEST {
            total += ends;
            continue;
        }
        if curve.len() == 2 {
            let share = (at[1] - first[1]) / (last[1] - first[1]);
            if first[0] + (last[0] - first[0]) * share > at[0] {
                total += ends;
            }
            continue;
        }
        let (left, right) = halves(curve);
        parts.push((left, depth + 1));
        parts.push((right, depth + 1));
    }
    total
}

/// Split a curve in the middle.
fn halves(mut curve: Vec<[f64; 3]>) -> (Vec<[f64; 3]>, Vec<[f64; 3]>) {
    let mut left = vec![curve[0]];
    let mut right = vec![curve[curve.len() - 1]];
    while curve.len() > 1 {
        curve = (curve.windows(2))
            .map(|pair| [0, 1, 2].map(|n| (pair[0][n] + pair[1][n]) / 2.))
            .collect();
        left.push(curve[0]);
        right.push(curve[curve.len() - 1]);
    }
    right.reverse();
    (left, right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Alpha, Clip, Color, Drawing, Format, Grid, Items, Shared, Stop};
    use std::sync::Arc;

    fn color(red: f32, green: f32, blue: f32, alpha: f32) -> Color {
        Color {
            red,
            green,
            blue,
            alpha,
        }
    }

    fn bounds(min: f32, max: f32) -> Bounds {
        Bounds {
            min: [min; 2],
            max: [max; 2],
        }
    }

    fn boxed(min: f32, max: f32, inks: Vec<Ink>) -> Kind {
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
    fn round_outlines_are_exact() {
        // The same circle as an ellipse, as a box with round corners and as
        // four arcs.
        let ellipse = Outline::Ellipse(bounds(-10., 10.));
        let round = Outline::Box {
            bounds: bounds(-10., 10.),
            radii: [[10.; 2]; 4],
        };
        let half = std::f32::consts::FRAC_1_SQRT_2;
        let trace = Trace::new(
            [vec![Verb::Move], vec![Verb::Conic; 4], vec![Verb::Close]].concat(),
            vec![
                [10., 0.],
                [10., 10.],
                [0., 10.],
                [-10., 10.],
                [-10., 0.],
                [-10., -10.],
                [0., -10.],
                [10., -10.],
                [10., 0.],
            ],
            vec![half; 4],
            Rule::NonZero,
        );
        let trace = Outline::Trace(trace.unwrap());
        for step in 0..360 {
            let (sine, cosine) = f64::from(step).to_radians().sin_cos();
            for (radius, inside) in [(9.9999, true), (10.0001, false), (3., true)] {
                let at = [cosine * radius, sine * radius];
                for outline in [&ellipse, &round, &trace] {
                    assert_eq!(outline.holds(at), inside, "{at:?} {outline:?}");
                }
            }
        }
    }

    #[test]
    fn the_rule_says_what_is_inside_a_star() {
        let star = |rule| {
            let corner = |n: usize| {
                let angle = n as f32 * 0.8 * std::f32::consts::PI;
                [angle.sin() * 10., -angle.cos() * 10.]
            };
            let verbs = [vec![Verb::Move], vec![Verb::Line; 4], vec![Verb::Close]].concat();
            Trace::new(verbs, (0..5).map(corner).collect(), Vec::new(), rule).unwrap()
        };
        let [full, hollow] = [Rule::NonZero, Rule::EvenOdd].map(star);
        assert!(full.holds([0., 0.]) && !hollow.holds([0., 0.]));
        assert!(full.holds([0., -9.]) && hollow.holds([0., -9.]));
        assert!(!full.holds([0., 9.]) && !hollow.holds([0., 9.]));
    }

    #[test]
    fn a_cubic_can_cross_a_line_three_times() {
        let verbs = vec![Verb::Move, Verb::Cubic, Verb::Line, Verb::Line];
        let points = vec![
            [0., 0.],
            [1., 30.],
            [2., -20.],
            [3., 10.],
            [9., 10.],
            [9., 0.],
        ];
        let trace = Trace::new(verbs, points, Vec::new(), Rule::EvenOdd).unwrap();
        // The curve's height over its x, worked out apart.
        let height = |x: f64| {
            let t = x / 3.;
            90. * t * (1. - t) * (1. - t) - 60. * t * t * (1. - t) + 10. * t * t * t
        };
        for x in 1..60 {
            let x = f64::from(x) / 20.;
            for y in -100..200 {
                let y = f64::from(y) / 20. + 0.013;
                let between = (0. ..height(x)).contains(&y) || (height(x)..0.).contains(&y);
                assert_eq!(trace.holds([x, y]), between, "{x} {y}");
            }
        }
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
                image: half.clone().unwrap(),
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
        let gradient = Gradient {
            ramp: Ramp::Linear {
                from: [0.; 2],
                to: [10., 0.],
            },
            stops: vec![stop(0., 0.), stop(0.5, 1.), stop(0.5, 0.), stop(1., 0.5)],
        };
        let fill = Fill::Gradient(gradient);
        let mut items = Items::default();
        let blend = Blend::Normal;
        items.push(Place::HERE, boxed(0., 10., vec![Ink { fill, blend }]));
        let picture = Picture::of([10; 2], items);
        let red = |edges: f64, colors: f64| {
            let look = Look {
                colors: [colors, 5.],
                ..Look::from([edges, 5.])
            };
            picture.at(look)[0]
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
        let gray = |scale: f32, at: f64| {
            let mut items = Items::default();
            let place = Place {
                across: [scale, 0., 0.],
                down: [0., scale, 0.],
            };
            items.push(place, Kind::Footage(frame.clone().unwrap()));
            let look = Look {
                pixel: [[1., 0.], [0., 1.]],
                ..Look::from([at, 0.])
            };
            (Picture::of([8, 1], items).at(look)[0] * 255.).round()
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
}
