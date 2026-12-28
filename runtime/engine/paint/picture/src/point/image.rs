//! A pick needs only the texels under the pointer, even when it goes through
//! another sampled picture. Share repeated taps for the life of this query.
use super::{NOTHING, Point, Query, Sample, Shade};
use crate::{
    Alpha, Artwork, Bounds, Content, Curve, Edge, Fill, Format, ImageSource, Kind, Mask, Outline,
    Picture, Place, Sampling, Shape,
    filter::{Input, Operation},
};
mod cache;
use cache::{Cache, Store};

pub(super) struct Samples {
    stored: Cache,
}

impl Samples {
    pub(super) fn new(bytes: usize) -> Self {
        Self {
            stored: Cache::new(bytes),
        }
    }

    pub(super) fn exceeded(&self) -> bool {
        self.stored.exceeded()
    }

    pub(super) fn color(
        &mut self,
        source: &ImageSource,
        point: Point,
        size: Point,
        sampling: Sampling,
        edge: Edge,
    ) -> Shade {
        if let ImageSource::Pixels(pixels) = source
            && sampling == Sampling::Bilinear
            && edge == Edge::Clamp
        {
            return pixels.color(point, size);
        }
        let size = source.size().map(|n| n as i32);
        if size.iter().any(|&n| n <= 0) {
            return NOTHING;
        }
        let mut read = |mut at: [i32; 2]| {
            for (x, n) in at.iter_mut().zip(size) {
                *x = match edge {
                    Edge::Clamp => (*x).clamp(0, n - 1),
                    Edge::Repeat => x.rem_euclid(n),
                    Edge::Transparent if !(0..n).contains(x) => return NOTHING,
                    Edge::Transparent => *x,
                };
            }
            match source {
                ImageSource::Artwork(art) => self.texel(art, at),
                ImageSource::Pixels(pixels) => {
                    let raw = pixels.stored(at.map(|n| n as usize)).unwrap_or_default();
                    let mut rgba = raw.map(|c| f64::from(c) / 255.);
                    if pixels.format() == Format::Color(Alpha::Straight) {
                        let alpha = rgba[3];
                        rgba[..3].iter_mut().for_each(|c| *c *= alpha);
                    }
                    rgba
                }
            }
        };
        if sampling == Sampling::Nearest {
            // Choose the same side of a seam as the shader. With a scaled
            // tile, the inverse in f64 can fall just short of the integer
            // that the device's f32 coordinates represent exactly.
            return read(point.map(|v| (v as f32).floor() as i32));
        }
        let base = point.map(|v| (v - 0.5).floor());
        let [xs, ys] = [0, 1].map(|i| {
            let t = point[i] - 0.5 - base[i];
            if sampling == Sampling::Bicubic {
                cubic(t)
            } else {
                [0., 1. - t, t, 0.]
            }
        });
        let [x, y] = base.map(|v| v as i32);
        let mut total = NOTHING;
        for (j, v) in (-1..=2).zip(ys) {
            for (i, u) in (-1..=2).zip(xs) {
                if u * v != 0. {
                    let tap = read([x.saturating_add(i), y.saturating_add(j)]);
                    for (out, c) in total.iter_mut().zip(tap) {
                        *out += c * u * v;
                    }
                }
            }
        }
        total.map(|part| part.clamp(0., 1.))
    }

    fn texel(&mut self, art: &Artwork, at: [i32; 2]) -> Shade {
        let id = std::ptr::from_ref(art).addr();
        let graph = &art.filters;
        let output = graph.output();
        if !graph.region(output, art.picture.size).contains(at) {
            return NOTHING;
        }
        // Walk backward only as far as this query reaches. A missing tap
        // schedules that result before the caller retries. A displacement
        // can discover a new address once its map is available.
        let mut todo = vec![(output, at)];
        while let Some(&(index, p)) = todo.last() {
            if self.exceeded() {
                return NOTHING;
            }
            let key = (id, index, p);
            if self.stored.get(key).is_some() {
                todo.pop();
                continue;
            }
            let mut store = Store::Pixel;
            let color = if let Some(step) = graph.step(index) {
                if index != output && step.operation.keeps_fraction() {
                    store = Store::Fraction;
                }
                if let Operation::Image(image) = &step.operation {
                    self.texel(image, [0, 1].map(|i| p[i] - step.region.min[i]))
                } else {
                    let count = todo.len();
                    let result = super::filtered::sample(step, p, |input, q| {
                        if !graph.region(input, art.picture.size).contains(q) {
                            return Some(NOTHING);
                        }
                        let value = self.stored.get((id, input, q));
                        if value.is_none() {
                            todo.push((input, q));
                        }
                        value
                    });
                    if count != todo.len() {
                        continue;
                    }
                    // A pointwise step sees the same value throughout a
                    // solid input block. At a crop the other side is clear.
                    match step.operation {
                        Operation::Flood(_) => store = Store::Solid,
                        Operation::Alpha(src)
                        | Operation::Convert(src, _)
                        | Operation::Matrix(src, _)
                        | Operation::Transfer(src, _) => {
                            let first = cache::origin(p);
                            let last = first.map(|x| x + (cache::SIDE - 1));
                            let region = graph.region(src, art.picture.size);
                            if region.contains(first)
                                && region.contains(last)
                                && self.stored.solid((id, src, p))
                            {
                                store = Store::Solid;
                            }
                        }
                        _ => {}
                    }
                    result
                }
            } else {
                // A solid drawing can supply many adjacent taps at once.
                // Gradients and images still need each center separately.
                let solid = output != Input::SOURCE
                    && self.stored.fresh(key)
                    && uniform_coverage(&art.picture, cache::origin(p), cache::SIDE);
                if solid {
                    store = Store::Solid;
                    self.center(art, p)
                } else {
                    self.source(art, p)
                }
            };
            self.stored.insert(key, color, store);
            if self.exceeded() {
                return NOTHING;
            }
            todo.pop();
        }
        self.stored.get((id, output, at)).expect("finished sample")
    }

    fn center(&mut self, art: &Artwork, at: [i32; 2]) -> Shade {
        let center = at.map(|n| f64::from(n) + 0.5);
        art.picture.query(
            Sample {
                edges: center,
                colors: center,
                pixel: [[1., 0.], [0., 1.]],
            },
            self,
            Query::Uniform,
        )
    }

    fn source(&mut self, art: &Artwork, at: [i32; 2]) -> Shade {
        if uniform_coverage(&art.picture, at, 1) {
            return self.center(art, at);
        }
        if let Some(color) = single_ink(&art.picture, at) {
            return color;
        }
        let mut sum = NOTHING;
        for sample in Sample::finished(at) {
            if self.exceeded() {
                return NOTHING;
            }
            for (out, c) in sum
                .iter_mut()
                .zip(art.picture.query(sample, self, Query::Coverage))
            {
                *out += c;
            }
        }
        sum.map(|v| v / 64.)
    }
}

/// A single solid ink on transparency contributes the same shade at
/// every covered sample. Keep the original order of additions up to the
/// final rounding to bytes.
fn single_ink(picture: &Picture, at: [i32; 2]) -> Option<Shade> {
    let (place, outline, Fill::Color(color)) = picture.single_coat()? else {
        return None;
    };
    let n = outline.covered_count(place, at)?;
    let shade = super::color::weighed(color);
    let mut sum = NOTHING;
    for _ in 0..n {
        for (out, c) in sum.iter_mut().zip(shade) {
            *out += c;
        }
    }
    Some(sum.map(|v| v / 64.))
}

impl Sample {
    /// The 64 coverage points of one finished texel. Each column and
    /// each row is represented once. Thin masks can fall entirely between
    /// columns of a regular grid. All inks are still read at the center.
    pub fn finished(at: [i32; 2]) -> impl Iterator<Item = Self> {
        // Row in each column, in order from the left. The painter checks
        // independently that its shifted samples cover these same points.
        const ROWS: [u8; 64] = [
            46, 7, 60, 21, 31, 3, 48, 56, 10, 17, 34, 25, 43, 52, 61, 6, 14, 39, 28, 5, 47, 19, 32,
            40, 58, 1, 50, 9, 27, 36, 13, 22, 62, 55, 44, 37, 15, 51, 0, 8, 26, 33, 18, 41, 59, 4,
            45, 54, 30, 23, 12, 53, 63, 35, 16, 24, 42, 49, 2, 57, 11, 20, 29, 38,
        ];
        let [x, y] = at.map(f64::from);
        ROWS.into_iter().enumerate().map(move |(i, j)| Self {
            edges: [x + (i as f64 + 0.5) / 64., y + (f64::from(j) + 0.5) / 64.],
            colors: [x + 0.5, y + 0.5],
            pixel: [[1., 0.], [0., 1.]],
        })
    }
}

/// A large filter footprint can reach many interior pixels. For a flat
/// drawing, all samples agree when no edge can enter the pixel. Checking
/// the control hull includes implicit closing lines and all painted masks.
fn uniform_coverage(picture: &Picture, at: [i32; 2], side: i32) -> bool {
    let scene = &picture.scene;
    let Content::Flat { view, items } = &scene.content else {
        return false;
    };
    if picture.scale != [1.; 2]
        || *view != Place::HERE
        || scene.extent != picture.size.map(f64::from)
        || !scene.effects.is_empty()
    {
        return false;
    }
    let area = Bounds::of([f64::from(side); 2]).moved(at.map(f64::from));
    let clear = |outline: &Outline, place: &Place| {
        !outline.any_curve(|curve| reaches(curve, place, area, None))
    };
    items.iter().deep().all(|item| match &item.kind {
        Kind::Drawing(drawing) => {
            if side > 1
                && drawing
                    .inks
                    .iter()
                    .any(|ink| !matches!(ink.fill, Fill::Color(_)))
            {
                return false;
            }
            match &drawing.shape {
                Shape::Crisp(_) if side == 1 => true,
                Shape::Outline(outline) | Shape::Crisp(outline) => clear(outline, &item.place),
                Shape::Mark(_) => false,
            }
        }
        Kind::Group(group)
            if item.place == Place::HERE
                && group.clip.is_none()
                && group.merged.as_ref().is_none_or(|m| m.effects.is_empty()) =>
        {
            match &group.mask {
                Some(Mask::Outline { place, outline }) => clear(outline, place),
                Some(Mask::Silhouette(_)) => false,
                Some(Mask::Painted { .. }) | None => true,
            }
        }
        _ => false,
    })
}

/// A quarter circle's control box covers the entire quadrant. Test the
/// halves when the box overlaps so a blur can share solid interior blocks.
/// Only discard a part if all its controls lie on the same side. At the
/// last chord take all coverage samples as usual.
fn reaches(curve: &Curve, place: &Place, area: Bounds, steps: Option<usize>) -> bool {
    let mut outside = [true; 4];
    for p in curve.frame() {
        let [x, y] = place.at(p);
        outside[0] &= x <= area.min[0];
        outside[1] &= x >= area.max[0];
        outside[2] &= y <= area.min[1];
        outside[3] &= y >= area.max[1];
    }
    if outside.contains(&true) {
        return false;
    }
    // Split only at vertices. Otherwise a short chord can enter the
    // block even when the curve itself stays just outside.
    let steps = steps.unwrap_or_else(|| {
        if curve.is_line() {
            // Any point on a diagonal is safe to split at.
            256
        } else {
            curve.steps(Curve::tolerance(place))
        }
    });
    steps <= 1
        || curve
            .split_steps(steps)
            .iter()
            .any(|(part, n)| reaches(part, place, area, Some(*n)))
}

fn cubic(t: f64) -> [f64; 4] {
    let far = |v: f64| v * v * (7. * v - 6.) / 18.;
    let near = |v: f64| (1. + v * (9. + v * (27. - 21. * v))) / 18.;
    [far(1. - t), near(1. - t), near(t), far(t)]
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::{
        Blend, Color, Drawing, Ink, Items, Pen, Rule,
        filter::{Graph, Region},
    };

    #[test]
    fn a_solid_input_only_fills_its_own_region() {
        let size = [8; 2];
        let mut filters = Graph::default();
        let crop = Region {
            min: [2, 1],
            max: [6, 6],
        };
        let inside = filters.push(crop, Operation::Flood([1.; 4])).unwrap();
        filters
            .push(Region::grid(size), Operation::Alpha(inside))
            .unwrap();
        let art = Artwork {
            picture: Picture::of(size, Items::default()),
            filters,
        };
        for first in [[3, 3], [0, 0]] {
            let mut samples = Samples::new(4096);
            samples.texel(&art, first);
            for y in 0..8 {
                for x in 0..8 {
                    let p = [x, y];
                    let want = if crop.contains(p) {
                        [0., 0., 0., 1.]
                    } else {
                        NOTHING
                    };
                    assert_eq!(samples.texel(&art, p), want);
                }
            }
            assert!(!samples.exceeded());
        }
    }

    #[test]
    fn counting_a_single_ink_matches_all_coverage_queries() {
        let mut pen = Pen::default();
        pen.start([0., 0.]);
        pen.cubic([1.5, 18.], [8., -10.], [7., 8.]);
        pen.conic([9., -1.], [0., 3.], 0.75);
        pen.close();
        pen.polygon([[2., 2.], [5., 6.], [6., 2.]]);
        let place = Place {
            across: [0.9, 0.11, 0.125],
            down: [-0.04, 0.82, 0.4],
        };
        for rule in [Rule::EvenOdd, Rule::NonZero] {
            let mut items = Items::default();
            items.push(
                place,
                Kind::Drawing(Drawing {
                    shape: Shape::Outline(Outline::Trace(pen.clone().finish(rule)).into()),
                    inks: vec![Ink {
                        blend: Blend::Normal,
                        fill: Fill::Color(Color {
                            red: 0.72,
                            green: 0.43,
                            blue: 0.31,
                            alpha: 0.61,
                        }),
                    }],
                }),
            );
            let picture = Picture::of([8; 2], items);
            let mut samples = Samples::new(4096);
            for y in 0..8 {
                for x in 0..8 {
                    let at = [x, y];
                    let mut expected = NOTHING;
                    for sample in Sample::finished(at) {
                        let color = picture.query(sample, &mut samples, Query::Coverage);
                        for (out, c) in expected.iter_mut().zip(color) {
                            *out += c;
                        }
                    }
                    assert_eq!(
                        single_ink(&picture, at).unwrap(),
                        expected.map(|v| v / 64.),
                        "{rule:?} at {at:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_quarter_circle_only_splits_blocks_near_its_edge() {
        let arc = Curve::conic([1., 0.], [1., 1.], [0., 1.], 0.5_f64.sqrt());
        let grid = Place::scaled([150.; 2]).moved([250.; 2]);
        let block = |corner| Bounds::of([8.; 2]).moved(corner);
        // Both are in the control box of the arc, one on each side.
        assert!(!reaches(&arc, &grid, block([256.; 2]), None));
        assert!(!reaches(&arc, &grid, block([384.; 2]), None));
        assert!(reaches(&arc, &grid, block([352.; 2]), None));
        // A curve that doubles back can enter the block without an end
        // or a control point in it.
        let turn = Curve::quad([0., 0.], [2., 1.], [0., 0.]);
        assert!(reaches(&turn, &grid, block([392., 320.]), None));
    }
}
