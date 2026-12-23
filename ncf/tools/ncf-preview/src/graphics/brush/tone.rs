//! PNG artwork supplies coverage. Stretch keeps the strongest tone at each
//! subpixel. Scatter combines distinct copies by the selected overlap rule.
//! The assembled paint uses one mask in the shape's coordinates.
use super::{Budget, CHORD, Fit, Kind, Piece, Point, Reading, STEP, Trace, Vec2, corners};
use crate::Context;
use base64::{Engine, engine::general_purpose::STANDARD};
use kurbo::{Affine, Rect};
use std::io::Cursor;

/// Limit both the decoded artwork and the mask before allocating either.
const PIXELS: usize = 16_777_216;
/// Number of device-pixel visits, counting coincident scatter tips separately.
const VISITS: f64 = 67_108_864.;
const TOO_LARGE: &str = "a tonal brush needs too many pixels for the preview";

/// Combine the alpha of distinct copies before applying the stroke paint.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Overlap {
    Accumulate,
    Max,
}

impl Overlap {
    pub(super) fn parse(value: Option<&str>) -> Option<Self> {
        match value {
            None | Some("accumulate") => Some(Self::Accumulate),
            Some("max") => Some(Self::Max),
            _ => None,
        }
    }

    /// Both inputs are coverages in [0, 1]. Keep fractional values until
    /// the complete mask has been sampled, including very faint tips.
    fn combine(self, a: f32, b: f32) -> f32 {
        match self {
            Self::Accumulate => a + (1. - a) * b,
            Self::Max => a.max(b),
        }
    }
}

pub(super) struct Image {
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

impl Image {
    pub(super) fn size(&self) -> [f64; 2] {
        [self.width as f64, self.height as f64]
    }

    pub(super) fn decode(bytes: &[u8]) -> Reading<Self> {
        let mut decoder = png::Decoder::new(Cursor::new(bytes));
        decoder.ignore_checksums(false);
        // Expand palette and tRNS before extracting alpha. The first IDAT
        // image is the static image even when the file also carries frames.
        decoder.set_transformations(png::Transformations::EXPAND);
        let invalid = |e: png::DecodingError| e.to_string();
        let mut reader = decoder.read_info().map_err(invalid)?;
        let width = reader.info().width as usize;
        let height = reader.info().height as usize;
        if width.saturating_mul(height) > PIXELS {
            return Err(TOO_LARGE.into());
        }
        let mut pixels = vec![0; reader.output_buffer_size().ok_or(TOO_LARGE)?];
        let frame = reader.next_frame(&mut pixels).map_err(invalid)?;
        reader.finish().map_err(invalid)?;
        if (frame.width as usize, frame.height as usize) != (width, height) {
            return Err("missing full-size static image".into());
        }
        let alpha = match frame.color_type {
            png::ColorType::GrayscaleAlpha | png::ColorType::Rgba => {
                let channels = frame.color_type.samples();
                if frame.bit_depth == png::BitDepth::Sixteen {
                    pixels
                        .chunks_exact(channels * 2)
                        .map(|p| {
                            let n = p.len();
                            let a = u16::from_be_bytes([p[n - 2], p[n - 1]]);
                            ((u32::from(a) + 128) / 257) as u8
                        })
                        .collect()
                } else {
                    pixels
                        .chunks_exact(channels)
                        .map(|p| p[channels - 1])
                        .collect()
                }
            }
            _ => vec![255; width * height],
        };
        Ok(Self {
            width,
            height,
            alpha,
        })
    }

    /// Pixel centers are half a pixel from the box edge. The edge pixel
    /// supplies the half pixel on its side, but nothing outside the band.
    fn sample(&self, x: f64, y: f64) -> u8 {
        let axis = |value: f64, count: usize| {
            let at = (value - 0.5).clamp(0., (count - 1) as f64);
            let i = at as usize;
            (i, (i + 1).min(count - 1), at - i as f64)
        };
        let (x0, x1, u) = axis(x, self.width);
        let (y0, y1, v) = axis(y, self.height);
        let row = |j| {
            let offset = j * self.width;
            let left = f64::from(self.alpha[offset + x0]);
            let right = f64::from(self.alpha[offset + x1]);
            left + (right - left) * u
        };
        (row(y0) * (1. - v) + row(y1) * v).round() as u8
    }

    /// Sample the PNG's alpha for a scattered tip, in artwork coordinates. The
    /// outer half pixels repeat the edge samples, and the area beyond the box
    /// is transparent.
    fn sample_tip(&self, x: f64, y: f64) -> f32 {
        let (width, height) = (self.width, self.height);
        if !(0.0..width as f64).contains(&x) || !(0.0..height as f64).contains(&y) {
            return 0.;
        }
        let axis = |v: f64, n: usize| {
            let pos = (v - 0.5).clamp(0., (n - 1) as f64);
            let i = pos as usize;
            (i, (i + 1).min(n - 1), (pos - i as f64) as f32)
        };
        let (left, right, u) = axis(x, width);
        let (top, bottom, v) = axis(y, height);
        let row = |j: usize| {
            let a = f32::from(self.alpha[j * width + left]);
            let b = f32::from(self.alpha[j * width + right]);
            a + (b - a) * u
        };
        let first = row(top);
        (first + (row(bottom) - first) * v) / 255.
    }

    /// At fixed y the tone is linear between pixel centers. The maximum
    /// over a collapsed middle is at an endpoint or an intervening center.
    fn maximum(&self, [from, to]: [f64; 2], y: f64) -> u8 {
        let mut tone = self.sample(from, y).max(self.sample(to, y));
        let first = (from - 0.5).ceil() as usize;
        let end = (to - 0.5).ceil() as usize;
        for i in first..end {
            if tone == 255 {
                break;
            }
            tone = tone.max(self.sample(i as f64 + 0.5, y));
        }
        tone
    }

    pub(super) fn draw(
        &self,
        kind: &Kind,
        pieces: &[Piece],
        width: f64,
        window: [f64; 2],
        ctx: &mut Context,
        attrs: &str,
    ) -> Reading<String> {
        let scale = ctx.mask_scale();
        if width == 0. || scale == 0. {
            return Ok(String::new());
        }
        let mut budget = Budget::default();
        let (bounds, png) = match kind {
            Kind::Stretch { profile, ends } => {
                let mut bands = Vec::new();
                // A single trim can have just one advancing end, even
                // if other selected runs end at an earlier pen lift.
                let mut front = None;
                Fit::each(
                    pieces,
                    window,
                    self.size(),
                    width,
                    profile,
                    *ends,
                    |trace, fit| {
                        if ends[1] > 0. && fit.range[1] < trace.length {
                            front = fit.reveal.map(|reveal| (bands.len(), reveal));
                        }
                        sweep(&mut bands, trace, fit, scale, &mut budget)
                    },
                )?;
                let Some(mut mask) = Mask::<u8>::new(bands.iter().map(Band::bounds))? else {
                    return Ok(String::new());
                };
                let last = if let Some((first, reveal)) = front {
                    let art = Self {
                        width: self.width,
                        height: self.height,
                        alpha: reveal.limit_alpha(&self.alpha, [self.width, self.height]),
                    };
                    for band in &bands[first..] {
                        mask.apply(band, &art, &mut budget)?;
                    }
                    first
                } else {
                    bands.len()
                };
                for band in &bands[..last] {
                    mask.apply(band, self, &mut budget)?;
                }
                (
                    mask.bounds,
                    mask.encode(|samples| {
                        let sum = samples.into_iter().map(u16::from).sum::<u16>();
                        ((sum + 2) / 4) as u8
                    }),
                )
            }
            Kind::Scatter(settings) => {
                let [w, h] = self.size();
                let art = Rect::new(0., 0., w, h);
                let mut visits = 0.;
                let mut stamps = Vec::new();
                settings.place(pieces, window, [w, h], width, |row| {
                    budget.spend(4. * row.len() as f64, 0.)?;
                    for placed in row {
                        let map = Affine::scale(scale) * placed;
                        let area = map.transform_rect_bbox(art).expand();
                        let inverse = map.inverse();
                        if !inverse.is_finite() || !area.is_finite() || area.area() > PIXELS as f64
                        {
                            return Err(TOO_LARGE.into());
                        }
                        // Reject excessive sampling before allocating the mask.
                        visits += area.area();
                        if visits > VISITS {
                            return Err("scattered artwork needs too many samples".into());
                        }
                        stamps.push((area, inverse));
                    }
                    Ok(())
                })?;
                // Keep fractional alpha until every copy has contributed.
                // Rounding per copy can prevent faint tips from building up.
                let Some(mut mask) = Mask::<f32>::new(stamps.iter().map(|(area, _)| *area))? else {
                    return Ok(String::new());
                };
                for (area, inverse) in stamps {
                    mask.stamp(area, inverse, self, settings.overlap);
                }
                (
                    mask.bounds,
                    mask.encode(|samples| {
                        (samples.into_iter().sum::<f32>() * (255. / 4.)).round() as u8
                    }),
                )
            }
        };
        let data = STANDARD.encode(png.map_err(|error| error.to_string())?);
        let id = ctx.id();
        let area = format!(
            r#"x="{}" y="{}" width="{}" height="{}""#,
            bounds.x0 / scale,
            bounds.y0 / scale,
            bounds.width() / scale,
            bounds.height() / scale
        );
        Ok(format!(
            r#"<defs><mask id="{id}" {area} maskUnits="userSpaceOnUse" maskContentUnits="userSpaceOnUse" mask-type="alpha"><image {area} preserveAspectRatio="none" xmlns:xlink="http://www.w3.org/1999/xlink" xlink:href="data:image/png;base64,{data}"/></mask></defs><rect {area} mask="url(#{id})" {attrs}/>"#
        ))
    }
}

/// The endpoints of this column are center ± half. Its artwork x stays
/// constant from one end to the other.
#[derive(Clone, Copy)]
struct Column {
    center: Point,
    half: Vec2,
    x: f64,
}

impl Column {
    fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            center: self.center.lerp(other.center, t),
            half: self.half + (other.half - self.half) * t,
            x: self.x + (other.x - self.x) * t,
        }
    }

    fn new((center, tangent): (Point, Vec2), (x, width): (f64, f64), scale: f64) -> Self {
        Self {
            center: (center.to_vec2() * scale).to_point(),
            half: Vec2::new(-tangent.y, tangent.x) * (width * scale / 2.),
            x,
        }
    }
}

/// Only a turn at two touching slices sweeps an entire range of artwork x.
struct Band(Column, Column, Option<[f64; 2]>);

/// A band spans two consecutive columns. Subdivide a curve until the
/// midpoint on either edge is near the chord, with a cut at each leg,
/// profile stop and slice. A discontinuity starts a fresh column.
fn sweep(
    out: &mut Vec<Band>,
    trace: &Trace,
    fit: &Fit<'_>,
    scale: f64,
    budget: &mut Budget,
) -> Reading<()> {
    if !trace.length.is_finite() || !fit.widest().is_finite() || !scale.is_finite() {
        return Err("brushed stroke exceeds preview precision".into());
    }
    // Reject paths beyond the section budget before trying to subdivide
    // them. A single projected column must also fit inside the mask.
    let [lo, hi] = fit.range;
    budget.afford((hi - lo) * scale / STEP)?;
    if fit.widest() * scale > PIXELS as f64 {
        return Err(TOO_LARGE.into());
    }
    let mut stations = fit.knots();
    stations.extend(trace.legs.iter().map(|leg| leg.offset));
    stations.push(trace.length);
    stations.sort_by(f64::total_cmp);
    stations.dedup();
    budget.spend(stations.len() as f64, 0.)?;
    for pair in stations.windows(2) {
        let (start, end) = (pair[0], pair[1]);
        if start >= hi || end <= lo {
            continue;
        }
        let a = Column::new(trace.at(start, true), fit.columns(start)[1], scale);
        let b = Column::new(trace.at(end, false), fit.columns(end)[0], scale);
        // This band's endpoints are contained in the final mask. Check its
        // bounds before allocating columns for a very long, wide curve.
        let bounds = Band(a, b, None).bounds().expand();
        if !bounds.is_finite() || bounds.area() > PIXELS as f64 {
            return Err(TOO_LARGE.into());
        }
        let mut pending = vec![(start, end, a, b)];
        while let Some((from, to, left, right)) = pending.pop() {
            if from >= hi || to <= lo {
                continue;
            }
            let middle = from + (to - from) / 2.;
            let mid = Column::new(trace.at(middle, true), fit.columns(middle)[0], scale);
            let error = (mid.center - left.center.midpoint(right.center)).hypot()
                + (mid.half - (left.half + right.half) * 0.5).hypot();
            // The midpoint of an S may lie exactly on its chord.
            if (error > CHORD || (to - from) * scale > 8.) && from < middle && middle < to {
                pending.push((middle, to, mid, right));
                pending.push((from, middle, left, mid));
            } else {
                budget.spend(4., 0.)?;
                // Subdivide against fixed stations, then cut the band.
                // Rebuilding the curve approximation from a moving trim
                // would change earlier samples on the same leg.
                let at = |s| left.lerp(right, (s - from) / (to - from));
                let a = if lo > from { at(lo) } else { left };
                let b = if hi < to { at(hi) } else { right };
                out.push(Band(a, b, None));
            }
        }
    }
    for corner in corners(trace, fit) {
        if !corner.sweep {
            continue;
        }
        let [(first, _), (last, width)] = fit.columns(corner.at);
        let middle = (first < last).then_some([first, last]);
        let sample = (last, width);
        let reach = width * scale / 2.;
        let steps = (corner.turn.abs() / (8. * CHORD / reach).sqrt())
            .ceil()
            .max(1.);
        budget.spend(4. * steps, 0.)?;
        let mut left = Column::new((corner.vertex, corner.before), sample, scale);
        for i in 1..=steps as usize {
            let (sin, cos) = (corner.turn * i as f64 / steps).sin_cos();
            let v = corner.before;
            let tangent = Vec2::new(cos * v.x - sin * v.y, sin * v.x + cos * v.y);
            let right = Column::new((corner.vertex, tangent), sample, scale);
            out.push(Band(left, right, middle));
            left = right;
        }
    }
    Ok(())
}

impl Band {
    fn points(&self) -> [Point; 4] {
        [
            self.0.center - self.0.half,
            self.0.center + self.0.half,
            self.1.center - self.1.half,
            self.1.center + self.1.half,
        ]
    }

    fn bounds(&self) -> Rect {
        let [a, b, c, d] = self.points();
        Rect::from_points(a, b).union(Rect::from_points(c, d))
    }

    /// Invert the linear sweep rather than triangulating the band. At a
    /// matching fraction t, the vector from the interpolated center to the
    /// sample is parallel to the interpolated half-column. Their cross
    /// product is quadratic in t. A fold can give two valid roots.
    fn tone(&self, p: Point, art: &Image) -> u8 {
        let r = p - self.0.center;
        let dc = self.1.center - self.0.center;
        let dh = self.1.half - self.0.half;
        let a = -dc.cross(dh);
        let b = r.cross(dh) - dc.cross(self.0.half);
        let c = r.cross(self.0.half);
        let sample = |t: f64| {
            if !(0.0..=1.0).contains(&t) {
                return 0;
            }
            let half = self.0.half + dh * t;
            let side = (r - dc * t).dot(half) / half.hypot2();
            if !(-1.0..=1.0).contains(&side) {
                return 0;
            }
            let y = (side + 1.) * 0.5 * art.height as f64;
            match self.2 {
                Some(middle) => art.maximum(middle, y),
                None => art.sample(self.0.x + (self.1.x - self.0.x) * t, y),
            }
        };
        if a == 0. {
            return sample(-c / b);
        }
        let discriminant = b * b - 4. * a * c;
        if discriminant < 0. {
            return 0;
        }
        let q = -0.5 * (b + discriminant.sqrt().copysign(b));
        sample(q / a).max(sample(c / q))
    }
}

struct Mask<T> {
    bounds: Rect,
    stride: usize,
    samples: Vec<T>,
}

impl<T: Copy + Default> Mask<T> {
    fn new(bounds: impl Iterator<Item = Rect>) -> Reading<Option<Self>> {
        let Some(area) = bounds.reduce(|a, b| a.union(b)) else {
            return Ok(None);
        };
        let bounds = area.expand();
        if !bounds.is_finite() || !bounds.area().is_finite() || bounds.area() > PIXELS as f64 {
            return Err(TOO_LARGE.into());
        }
        let (w, h) = (bounds.width() as usize, bounds.height() as usize);
        if w == 0 || h == 0 {
            return Ok(None);
        }
        Ok(Some(Self {
            bounds,
            stride: 2 * w,
            samples: vec![T::default(); 4 * w * h],
        }))
    }

    /// Average the four subpixels only after all the pieces have contributed.
    /// White plus alpha also keeps the meaning in luminance-mask viewers.
    fn encode(self, average: impl Fn([T; 4]) -> u8) -> Result<Vec<u8>, png::EncodingError> {
        let (w, h) = (self.stride / 2, self.samples.len() / (2 * self.stride));
        let mut pixels = Vec::with_capacity(w * h * 2);
        for pair in self.samples.chunks_exact(self.stride * 2) {
            for i in (0..self.stride).step_by(2) {
                let samples = [i, i + 1, i + self.stride, i + self.stride + 1].map(|k| pair[k]);
                pixels.extend([255, average(samples)]);
            }
        }
        let mut data = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut data, w as u32, h as u32);
            encoder.set_color(png::ColorType::GrayscaleAlpha);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header()?;
            writer.write_image_data(&pixels)?;
            writer.finish()?;
        }
        Ok(data)
    }
}

impl Mask<u8> {
    fn apply(&mut self, band: &Band, art: &Image, budget: &mut Budget) -> Reading<()> {
        let bounds = band.bounds();
        let points = band.points();
        let probes = band.2.map_or(1., |[from, to]| 2. + (to - from).ceil());
        let first = ((bounds.y0 - self.bounds.y0) * 2.).floor() as usize;
        let last = (((bounds.y1 - self.bounds.y0) * 2.).ceil() as usize)
            .min(self.samples.len() / self.stride);
        // A band may be long and oblique. Bound each scanline by the
        // convex hull of its four vertices, including a folded band.
        budget.spend(0., (last - first) as f64)?;
        for j in first..last {
            let y = self.bounds.y0 + (j as f64 + 0.5) / 2.;
            let (mut low, mut high) = (bounds.x1, bounds.x0);
            for (i, a) in points.iter().enumerate() {
                for b in &points[..i] {
                    if (a.y > y) != (b.y > y) {
                        let x = a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y));
                        low = low.min(x);
                        high = high.max(x);
                    }
                }
            }
            if low >= high {
                continue;
            }
            let left = (((low - self.bounds.x0) * 2.).floor() as usize).min(self.stride);
            let right = (((high - self.bounds.x0) * 2.).ceil() as usize).min(self.stride);
            budget.spend(0., (right - left) as f64 * probes)?;
            let row = j * self.stride;
            for i in left..right {
                let x = self.bounds.x0 + (i as f64 + 0.5) / 2.;
                let value = &mut self.samples[row + i];
                *value = (*value).max(band.tone(Point::new(x, y), art));
            }
        }
        Ok(())
    }
}

impl Mask<f32> {
    /// Each rigid copy is sampled exactly once per subpixel. The inverse
    /// map decides which side owns an edge after a tip has turned.
    fn stamp(&mut self, area: Rect, inverse: Affine, art: &Image, overlap: Overlap) {
        let left = ((area.x0 - self.bounds.x0) * 2.) as usize;
        let right = ((area.x1 - self.bounds.x0) * 2.) as usize;
        let top = ((area.y0 - self.bounds.y0) * 2.) as usize;
        let bottom = ((area.y1 - self.bounds.y0) * 2.) as usize;
        for j in top..bottom {
            let y = self.bounds.y0 + (j as f64 + 0.5) / 2.;
            let row = j * self.stride;
            for i in left..right {
                let x = self.bounds.x0 + (i as f64 + 0.5) / 2.;
                let q = inverse * Point::new(x, y);
                let a = &mut self.samples[row + i];
                *a = overlap.combine(*a, art.sample_tip(q.x, q.y));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Profile, path};
    use super::*;

    #[test]
    fn each_tip_contributes_once_before_the_paint() {
        let over = Overlap::parse(None).unwrap();
        assert_eq!(over, Overlap::Accumulate);
        assert_eq!(Overlap::parse(Some("accumulate")), Some(over));
        assert_eq!(Overlap::parse(Some("max")), Some(Overlap::Max));
        assert_eq!(Overlap::parse(Some("")), None);
        for (rule, expected) in [(over, 0.875), (Overlap::Max, 0.5)] {
            assert_eq!(rule.combine(rule.combine(0.5, 0.5), 0.5), expected);
            assert_eq!(rule.combine(0.5, 0.), 0.5);
            assert_eq!(rule.combine(1., 0.5), 1.);
        }
        let faint = (0..512).fold(0., |a, _| over.combine(a, 1. / 255.));
        assert!((faint - (1. - (254.0_f64 / 255.).powi(512)) as f32).abs() < 1e-6);
    }

    #[test]
    fn the_tips_box_contains_the_outer_half_pixels() {
        let art = |side, alpha: &[u8]| Image {
            width: side,
            height: side,
            alpha: alpha.to_vec(),
        };
        let at = |x, y| art(2, &[255, 0, 0, 0]).sample_tip(x, y);
        assert_eq!(at(0.1, 0.1), 1.);
        assert_eq!(at(1., 1.), 0.25);
        assert_eq!(at(-0.01, 0.1), 0.);
        assert_eq!(at(0.1, 2.), 0.);
        assert_eq!(art(1, &[128]).sample_tip(0.9, 0.9), 128. / 255.);
    }

    #[test]
    fn cutting_at_a_turn_where_slices_touch_keeps_only_the_selected_column() {
        let pieces = [Piece {
            run: path::curve("M0 0H10V10").unwrap(),
            lap: false,
        }];
        let mut art = Image {
            width: 100,
            height: 1,
            alpha: vec![0; 100],
        };
        art.alpha[19..21].fill(50);
        art.alpha[49..51].fill(230);
        art.alpha[79..81].fill(130);
        let tone = |bounds, point| {
            let mut bands = Vec::new();
            Fit::each(
                &pieces,
                bounds,
                art.size(),
                20.,
                &Profile::default(),
                [20.; 2],
                |trace, fit| sweep(&mut bands, trace, fit, 1., &mut Budget::default()),
            )
            .unwrap();
            bands
                .iter()
                .map(|band| band.tone(point, &art))
                .max()
                .unwrap()
        };
        assert_eq!(tone([0., 0.5], Point::new(9.9, -4.)), 50);
        assert_eq!(tone([0.5, 1.], Point::new(14., 0.1)), 130);
        let sector = Point::new(14., -4.);
        assert_eq!(tone([0., 0.5], sector), 0);
        assert_eq!(tone([0.5, 1.], sector), 0);
        assert_eq!(tone([0., 1.], sector), 230);
    }

    #[test]
    fn progressive_trim_cuts_bands_before_overlapping_tones_merge() {
        let pieces = [Piece {
            run: path::curve("M0 0L100 100H0L100 0").unwrap(),
            lap: false,
        }];
        let mut art = Image {
            width: 1,
            height: 20,
            alpha: vec![0; 20],
        };
        art.alpha[14..18].fill(180);
        let tone = |end| {
            let mut bands = Vec::new();
            Fit::each(
                &pieces,
                [0., end],
                art.size(),
                20.,
                &Profile::default(),
                [0.; 2],
                |trace, fit| sweep(&mut bands, trace, fit, 1., &mut Budget::default()),
            )
            .unwrap();
            // At the crossing this point hits the first pass's dry
            // center, but the last pass's inked right edge.
            bands
                .iter()
                .map(|band| band.tone(Point::new(54., 54.), &art))
                .max()
                .unwrap()
        };
        assert_eq!(tone(0.3), 0);
        assert_eq!(tone(1.), 180);
    }
}
