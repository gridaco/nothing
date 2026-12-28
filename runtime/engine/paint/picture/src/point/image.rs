//! A pick needs only the texels under the pointer, even when it goes through
//! another sampled picture. Share repeated taps for the life of this query.
use super::{NOTHING, Point, Sample, Shade};
use crate::{Alpha, Artwork, Edge, Format, ImageSource, Sampling};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Samples {
    stored: HashMap<(usize, [i32; 2]), Shade>,
}

impl Samples {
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
        let key = (std::ptr::from_ref(art).addr(), at);
        if let Some(&color) = self.stored.get(&key) {
            return color;
        }
        // A regular 4 by 4 grid resolves coverage independently of the
        // painter. Ink coordinates stay at the center of the pixel.
        let [x, y] = at.map(f64::from);
        let mut sum = NOTHING;
        for row in 0..4 {
            for col in 0..4 {
                let sample = Sample {
                    edges: [x + (col as f64 + 0.5) / 4., y + (row as f64 + 0.5) / 4.],
                    colors: [x + 0.5, y + 0.5],
                    pixel: [[1., 0.], [0., 1.]],
                };
                for (out, c) in sum.iter_mut().zip(art.picture.query(sample, self)) {
                    *out += c;
                }
            }
        }
        let color = sum.map(|v| (v * (255. / 16.)).round().clamp(0., 255.) / 255.);
        self.stored.insert(key, color);
        color
    }
}

fn cubic(t: f64) -> [f64; 4] {
    let far = |v: f64| v * v * (7. * v - 6.) / 18.;
    let near = |v: f64| (1. + v * (9. + v * (27. - 21. * v))) / 18.;
    [far(1. - t), near(1. - t), near(t), far(t)]
}
