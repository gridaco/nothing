//! Sample a backdrop in its paint scope, retaining vector lowering for ordinary draws.
use super::filters;
use base64::{Engine, engine::general_purpose::STANDARD};
use kurbo::{Affine, Point, Rect, Vec2};
use resvg::{tiny_skia, usvg};
use roxmltree::Node;

type Pixel = [f32; 4];

pub(super) fn operation<'a, 'i>(node: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
    node.children()
        .find(|n| n.has_tag_name("backdrop-filter"))?
        .children()
        .find(|n| n.has_tag_name("blur"))
}

pub(super) fn affine(value: &str) -> Result<Affine, String> {
    let matrix = value
        .parse::<svgtypes::Transform>()
        .map_err(|error| error.to_string())?;
    Ok(Affine::new([
        matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f,
    ]))
}

pub(super) fn transformed(map: Affine, body: &str) -> String {
    let [a, b, c, d, e, f] = map.as_coeffs();
    format!(r#"<g transform="matrix({a} {b} {c} {d} {e} {f})">{body}</g>"#)
}

#[derive(Clone, Copy)]
pub(super) enum Blend {
    Normal,
    Multiply,
    Screen,
}

impl Blend {
    fn over(self, src: Pixel, dst: Pixel) -> Pixel {
        let mut out = src;
        for c in 0..3 {
            let shared = match self {
                Blend::Normal => src[c] * dst[3],
                Blend::Multiply => src[c] * dst[c],
                Blend::Screen => src[c] * dst[3] + dst[c] * src[3] - src[c] * dst[c],
            };
            out[c] = src[c] * (1.0 - dst[3]) + dst[c] * (1.0 - src[3]) + shared;
        }
        out[3] = src[3] + dst[3] * (1.0 - src[3]);
        out
    }
}

pub(super) struct Frame {
    pub viewport: (f64, f64),
    pub parent: Affine,
    pub local: Affine,
    pub sigma: f64,
    pub opacity: f64,
    pub blend: Blend,
    pub pass_through: bool,
    /// Keep the preceding paint that lies outside the read viewport. Only an enclosing source
    /// filter or an embedding document can bring it into view (a planar camera is already in
    /// `parent`); without one it is never seen, and carrying it makes every later backdrop
    /// re-read all of it.
    pub keep_outside: bool,
}

impl Frame {
    pub fn coverage_plane(&self) -> String {
        let (w, h) = self.viewport;
        transformed(
            (self.parent * self.local).inverse(),
            &format!(r#"<rect width="{w}" height="{h}" fill="white"/>"#),
        )
    }

    pub fn replace(
        &self,
        picture: &mut String,
        body: &str,
        geometry: Option<&str>,
        mask: Option<&str>,
        ordinary: &str,
        clip_id: &str,
    ) -> Result<(), String> {
        let backdrop = self.raster(picture, self.parent)?;
        let owner = self.parent * self.local;
        let source = self.raster(body, owner)?;
        let geometry = geometry.map(|g| self.raster(g, owner)).transpose()?;
        let mask = mask.map(|m| self.raster(m, owner)).transpose()?;

        let (w, h) = self.viewport;
        let (wp, hp) = (backdrop.width(), backdrop.height());
        let grid = Affine::scale_non_uniform(f64::from(wp) / w, f64::from(hp) / h);
        let map = grid * owner;
        let [a, b, c, d, _, _] = map.as_coeffs();
        let blur_samples = if self.sigma > 0.0 {
            let original = Raster {
                pixels: backdrop.pixels().iter().copied().map(linear).collect(),
                width: wp as usize,
                height: hp as usize,
            };
            let blurred =
                original.blur(Vec2::new(a, b) * self.sigma, Vec2::new(c, d) * self.sigma)?;
            Some((original, blurred))
        } else {
            None
        };
        let mut pixmap = backdrop;
        for (i, pixel) in pixmap.pixels_mut().iter_mut().enumerate() {
            let geometry_coverage = coverage(geometry.as_ref(), i);
            let weight = coverage(mask.as_ref(), i) * self.opacity as f32;
            let src = channels(source.pixels()[i]);
            if weight == 0.0 {
                continue;
            }
            let dst = channels(*pixel);
            let adjusted = match &blur_samples {
                Some((original, blurred)) if geometry_coverage > 0.0 => encode_linear(mix(
                    original.pixels[i],
                    blurred.pixels[i],
                    geometry_coverage,
                )),
                _ => dst,
            };
            let composed = if self.pass_through {
                src
            } else {
                self.blend.over(src, adjusted)
            };
            let [r, g, b, a] = mix(dst, composed, weight).map(|c| (c * 255.0).round() as u8);
            *pixel = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, a)
                .expect("composited sample is premultiplied");
        }
        let png = pixmap.encode_png().map_err(|error| error.to_string())?;
        let href = STANDARD.encode(png);

        // Keep preceding vector paint outside the finite read viewport. An
        // enclosing source filter can still bring that paint into view.
        picture.push_str(ordinary);
        if !self.keep_outside {
            *picture = transformed(
                self.parent.inverse(),
                &format!(
                    r#"<image width="{w}" height="{h}" preserveAspectRatio="none" href="data:image/png;base64,{href}"/>"#
                ),
            );
            return Ok(());
        }
        let viewport = Rect::new(0.0, 0.0, w, h);
        let bounds = filters::source_bounds(picture)?
            .map(|bounds| viewport.union(self.parent.transform_rect_bbox(bounds)))
            .unwrap_or(viewport);
        let [left, top, right, bottom] = [bounds.x0, bounds.y0, bounds.x1, bounds.y1];
        let border = format!("M{left} {top}H{right}V{bottom}H{left}Z M0 0H{w}V{h}H0Z");
        let outside = transformed(self.parent, picture);
        *picture = transformed(
            self.parent.inverse(),
            &format!(
                r#"<defs><clipPath id="{clip_id}"><path clip-rule="evenodd" d="{border}"/></clipPath></defs><g clip-path="url(#{clip_id})">{outside}</g><image width="{w}" height="{h}" preserveAspectRatio="none" href="data:image/png;base64,{href}"/>"#
            ),
        );
        Ok(())
    }

    fn raster(&self, fragment: &str, transform: Affine) -> Result<tiny_skia::Pixmap, String> {
        let (w, h) = self.viewport;
        if w.ceil() > f64::from(i32::MAX) || h.ceil() > f64::from(i32::MAX) {
            return Err("backdrop viewport exceeds preview precision".into());
        }
        let (wp, hp) = (w.ceil() as u32, h.ceil() as u32);
        let body = transformed(transform, fragment);
        let svg = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{wp}" height="{hp}" viewBox="0 0 {w} {h}" preserveAspectRatio="none">{body}</svg>"#
        );
        let tree = usvg::Tree::from_str(&svg, &usvg::Options::default())
            .map_err(|error| format!("backdrop raster: {error}"))?;
        let mut image = tiny_skia::Pixmap::new(wp, hp).ok_or("invalid backdrop viewport")?;
        resvg::render(&tree, tiny_skia::Transform::identity(), &mut image.as_mut());
        Ok(image)
    }
}

fn coverage(image: Option<&tiny_skia::Pixmap>, pixel: usize) -> f32 {
    image.map_or(1.0, |image| {
        f32::from(image.pixels()[pixel].alpha()) / 255.0
    })
}

fn mix(a: Pixel, b: Pixel, weight: f32) -> Pixel {
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * weight)
}

fn channels(pixel: tiny_skia::PremultipliedColorU8) -> Pixel {
    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()].map(|c| f32::from(c) / 255.0)
}

fn linear(pixel: tiny_skia::PremultipliedColorU8) -> Pixel {
    let [r, g, b, a] = channels(pixel);
    if a == 0.0 {
        return [0.0; 4];
    }
    let [r, g, b] = [r, g, b].map(|c| {
        let c = c / a;
        (if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }) * a
    });
    [r, g, b, a]
}

fn encode_linear([r, g, b, a]: Pixel) -> Pixel {
    if a <= 0.0 {
        return [0.0; 4];
    }
    let [r, g, b] = [r, g, b].map(|c| {
        let c = (c / a).clamp(0.0, 1.0);
        let encoded = if c <= 0.0031308 {
            12.92 * c
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        encoded * a
    });
    [r, g, b, a]
}

struct Raster {
    pixels: Vec<Pixel>,
    width: usize,
    height: usize,
}

impl Raster {
    fn blur(&self, x: Vec2, y: Vec2) -> Result<Self, String> {
        let first = Kernel::new(x)?;
        let second = Kernel::new(y)?;
        let (pad_x, pad_y) = second.padding();
        let width = self.width + 2 * pad_x;
        let height = self.height + 2 * pad_y;
        // Only the original samples clamp. The intermediate halo can extend
        // past the viewport when the second kernel axis is oblique.
        let mut intermediate = Self {
            width,
            height,
            pixels: Vec::new(),
        };
        intermediate
            .pixels
            .try_reserve_exact(
                width
                    .checked_mul(height)
                    .ok_or("backdrop halo exceeds preview precision")?,
            )
            .map_err(|error| error.to_string())?;
        for y in 0..height {
            for x in 0..width {
                intermediate.pixels.push(first.sample(
                    self,
                    Point::new(x as f64 - pad_x as f64, y as f64 - pad_y as f64),
                ));
            }
        }
        let mut pixels = Vec::with_capacity(self.pixels.len());
        for y in 0..self.height {
            for x in 0..self.width {
                pixels.push(second.sample(
                    &intermediate,
                    Point::new((x + pad_x) as f64, (y + pad_y) as f64),
                ));
            }
        }
        Ok(Self {
            pixels,
            width: self.width,
            height: self.height,
        })
    }

    fn sample(&self, point: Point) -> Pixel {
        let x = point.x.clamp(0.0, (self.width - 1) as f64);
        let y = point.y.clamp(0.0, (self.height - 1) as f64);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(self.width - 1), (y0 + 1).min(self.height - 1));
        let at = |x, y| self.pixels[y * self.width + x];
        let tx = x.fract() as f32;
        mix(
            mix(at(x0, y0), at(x1, y0), tx),
            mix(at(x0, y1), at(x1, y1), tx),
            y.fract() as f32,
        )
    }
}

struct Kernel(Vec<(Vec2, f32)>);

impl Kernel {
    fn new(axis: Vec2) -> Result<Self, String> {
        let sigma = axis.hypot();
        if sigma == 0.0 {
            return Ok(Self(vec![(Vec2::ZERO, 1.0)]));
        }
        let radius = (sigma * 4.0).ceil();
        if !radius.is_finite() || radius > f64::from(i32::MAX / 2) {
            return Err("blur radius exceeds preview precision".into());
        }
        let mut offsets = Vec::new();
        let radius = radius as i32;
        offsets
            .try_reserve_exact((radius as usize) * 2 + 1)
            .map_err(|error| error.to_string())?;
        for step in -radius..=radius {
            let d = f64::from(step) / sigma;
            offsets.push((axis * d, (-0.5 * d * d).exp() as f32));
        }
        let sum: f32 = offsets.iter().map(|&(_, weight)| weight).sum();
        for (_, weight) in &mut offsets {
            *weight /= sum;
        }
        Ok(Self(offsets))
    }

    fn padding(&self) -> (usize, usize) {
        let (extent, _) = self.0.last().expect("kernel includes the center");
        (
            extent.x.abs().ceil() as usize,
            extent.y.abs().ceil() as usize,
        )
    }

    fn sample(&self, image: &Raster, point: Point) -> Pixel {
        let mut result = [0.0; 4];
        for &(offset, weight) in &self.0 {
            for (dst, source) in result.iter_mut().zip(image.sample(point + offset)) {
                *dst += source * weight;
            }
        }
        result
    }
}
