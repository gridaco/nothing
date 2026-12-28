//! A pick needs only the texels under the pointer, even when it goes through
//! another sampled picture. Share repeated taps for the life of this query.
use super::{NOTHING, Point, Sample, Shade};
use crate::{
    Alpha, Artwork, Content, Edge, Fill, Format, ImageSource, Kind, Mask, Outline, Picture, Place,
    Sampling, Shape,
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
            return read(point.map(|v| v.floor() as i32));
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
                            return NOTHING;
                        }
                        self.stored.get((id, input, q)).unwrap_or_else(|| {
                            todo.push((input, q));
                            NOTHING
                        })
                    });
                    if count != todo.len() {
                        continue;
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
        )
    }

    fn source(&mut self, art: &Artwork, at: [i32; 2]) -> Shade {
        if uniform_coverage(&art.picture, at, 1) {
            return self.center(art, at);
        }
        let mut sum = NOTHING;
        for sample in Sample::finished(at) {
            if self.exceeded() {
                return NOTHING;
            }
            for (out, c) in sum.iter_mut().zip(art.picture.query(sample, self)) {
                *out += c;
            }
        }
        sum.map(|v| v / 64.)
    }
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
    let [x, y] = at.map(f64::from);
    let length = f64::from(side);
    let clear = |outline: &Outline, place: &Place| {
        !outline.any_curve(|curve| {
            let mut side = [true; 4];
            for p in curve.frame() {
                let [u, v] = place.at(p);
                side[0] &= u <= x;
                side[1] &= u >= x + length;
                side[2] &= v <= y;
                side[3] &= v >= y + length;
            }
            !side.contains(&true)
        })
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

fn cubic(t: f64) -> [f64; 4] {
    let far = |v: f64| v * v * (7. * v - 6.) / 18.;
    let near = |v: f64| (1. + v * (9. + v * (27. - 21. * v))) / 18.;
    [far(1. - t), near(1. - t), near(t), far(t)]
}
