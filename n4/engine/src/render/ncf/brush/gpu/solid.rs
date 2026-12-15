//! A single flat source through a device mask. Keep the two RGBA8
//! roundings of the paint layer and DstIn before normal composition.
use super::super::ToneMap;
use super::{BrushBatch, Coverage, ToneMark, TonePass, covers_layer, mask_transform};
use skia_safe::{
    AlphaType, BlendMode, Canvas, Color4f, ColorType, Data, FilterMode, IRect, Image, ImageInfo,
    Matrix, Paint, Rect, RoundOut, RuntimeEffect, Shader, TileMode,
};
use std::cell::OnceCell;

// The mask has one UNORM byte per texel. Recover it before multiplying.
// Both factors are integers in [0, 255]. Products are exact in float,
// and division by 255 never lands exactly halfway between two bytes.
const SOLID: &str = r#"
    uniform shader coverage;
    uniform float4 pixel;
    half4 main(float2 p) {
        float value = floor(coverage.eval(p).a * 255.0 + 0.5);
        return half4(floor(pixel * value / 255.0 + 0.5) / 255.0);
    }
"#;

thread_local! {
    static EFFECT: OnceCell<Option<RuntimeEffect>> = const { OnceCell::new() };
}

/// At a half-byte boundary an interpolated float can round differently
/// on the drawing device. Only accept exact eight-bit components.
fn premul(c: Color4f) -> Option<[u32; 4]> {
    let src = [c.r, c.g, c.b, c.a];
    let bytes = src.map(|v| (v * 255.).round() as u8);
    if bytes.map(|v| f32::from(v) / 255.) != src {
        return None;
    }
    let [r, g, b, a] = bytes.map(u32::from);
    Some([r, g, b, 255].map(|v| (v * a + 127) / 255))
}

fn rgba_layer(info: &ImageInfo) -> bool {
    info.color_type() == ColorType::RGBA8888
        && info.alpha_type() == AlphaType::Premul
        && info.color_space().is_some_and(|cs| cs.is_srgb())
}

/// The first paint in a fresh, isolated raster layer has a transparent
/// destination. A flat fill can write it without reading every pixel.
fn fill_layer(canvas: &Canvas, mut paint: Paint) -> Paint {
    if cfg!(all(target_os = "macos", target_arch = "aarch64"))
        && canvas.is_clip_rect()
        && premul(paint.color4f()).is_some()
        && canvas
            .access_top_layer_pixels()
            .is_some_and(|layer| rgba_layer(&layer.info))
    {
        paint.set_blend_mode(BlendMode::Src);
    }
    paint
}

fn palette(pixel: [u32; 4]) -> [[u8; 4]; 256] {
    std::array::from_fn(|a| pixel.map(|v| ((v * a as u32 + 127) / 255) as u8))
}

/// Apply the same two byte roundings as the isolated fill and DstIn.
/// Only a complete Alpha8 image can replace both operations. Row padding
/// on the readback and on the layer need not match.
fn colorize(canvas: &Canvas, mask: &Image, color: Color4f) -> Option<()> {
    let pixel = premul(color)?;
    let map = mask.peek_pixels()?;
    let bytes = map.bytes()?;
    let layer = canvas.access_top_layer_pixels()?;
    if map.color_type() != ColorType::Alpha8
        || map.dimensions() != layer.info.dimensions()
        || !rgba_layer(&layer.info)
    {
        return None;
    }
    let palette = palette(pixel);
    let width = map.width() as usize;
    let rows = layer.pixels.chunks_mut(layer.row_bytes);
    for (out, source) in rows.zip(bytes.chunks(map.row_bytes())) {
        let (pixels, _) = out[..4 * width].as_chunks_mut::<4>();
        for (dst, &alpha) in pixels.iter_mut().zip(&source[..width]) {
            *dst = palette[usize::from(alpha)];
        }
    }
    Some(())
}

impl BrushBatch<'_> {
    pub(in crate::render::ncf::brush) fn paint_plane_mask(
        &self,
        canvas: &Canvas,
        mask: &Image,
        bottom: &Paint,
    ) -> bool {
        self.recorder.is_none() && colorize(canvas, mask, bottom.color4f()).is_some()
    }

    pub(in crate::render::ncf) fn first_solid(&self, canvas: &Canvas, paint: Paint) -> Paint {
        if self.recorder.is_none() {
            fill_layer(canvas, paint)
        } else {
            paint
        }
    }
}

fn shader(mask: &Image, pixel: [u32; 4]) -> Option<Shader> {
    EFFECT.with(|cell| {
        let effect = cell
            .get_or_init(|| RuntimeEffect::make_for_shader(SOLID, None).ok())
            .as_ref()?;
        let child = mask.to_raw_shader(
            (TileMode::Clamp, TileMode::Clamp),
            FilterMode::Nearest,
            None,
        )?;
        let pixel = pixel.map(|v| v as f32);
        effect.make_shader(
            Data::new_copy(bytemuck::cast_slice(&pixel)),
            &[child.into()],
            None,
        )
    })
}

impl ToneMark<'_> {
    /// Keep small marks on the CPU. The isolated layer starts clear,
    /// so it can hold the gray coverage itself. As in tone_alpha, the
    /// first channel already contains the antialiased luminance byte.
    pub(in crate::render::ncf::brush) fn paint_small_plane(
        &self,
        canvas: &Canvas,
        passes: &[TonePass],
        bottom: &Paint,
        area: IRect,
        matrix: &Matrix,
    ) -> bool {
        // Only first_solid selects Src on a byte-exact sRGB raster layer.
        // It also overwrites the whole layer if pixel access fails below.
        if bottom.as_blend_mode() != Some(BlendMode::Src)
            || !covers_layer(self, &mask_transform(area, matrix).to_m33(), area)
        {
            return false;
        }
        let Some(pixel) = premul(bottom.color4f()) else {
            return false;
        };
        self.cover(canvas, passes, &Paint::default());
        let Some(layer) = canvas.access_top_layer_pixels() else {
            return false;
        };
        let palette = palette(pixel);
        for row in layer.pixels.chunks_mut(layer.row_bytes) {
            let (pixels, _) = row[..area.width() as usize * 4].as_chunks_mut::<4>();
            for pixel in pixels {
                *pixel = palette[usize::from(pixel[0])];
            }
        }
        true
    }

    /// The caller has sampled exactly one solid, normal paint outside
    /// any filter. Draw only the same mask rectangle as the raster path.
    pub(in crate::render::ncf) fn draw_solid(
        &self,
        canvas: &Canvas,
        brushes: &mut Option<&BrushBatch<'_>>,
        paint: &Paint,
    ) -> bool {
        let Some(batch) = *brushes else { return false };
        #[cfg(test)]
        if batch.layered_solids.get() {
            return false;
        }
        let ToneMap::Stretch(passes) = &self.map else {
            return false;
        };
        if batch.recorder.is_none()
            || canvas.recorder().is_none()
            || passes.is_empty()
            || !canvas.is_clip_rect()
        {
            return false;
        }
        let Some(pixel) = premul(paint.color4f()) else {
            return false;
        };
        if !rgba_layer(&canvas.image_info()) {
            return false;
        }
        let matrix = canvas.local_to_device_as_3x3();
        if !matrix.is_finite() || matrix.has_perspective() {
            return false;
        }
        let bounds = matrix.map_rect(self.bounds).0;
        let full: IRect = bounds.round_out();
        if full != bounds.with_inset((0.001, 0.001)).round_out() {
            return false;
        }
        let Some(clip) = canvas.device_clip_bounds() else {
            return false;
        };
        let Some(area) = IRect::intersect(&full, &clip) else {
            return false;
        };
        // Do not reserve scratch again if device coverage or the
        // shader is unavailable. The normal CPU mask remains exact.
        *brushes = None;
        let mask = match batch.resolve(self, passes, area, &matrix) {
            // No body or fringe triangle can contribute to this SrcOver.
            Some(Coverage::Empty) => return true,
            Some(Coverage::Mask(mask)) => mask,
            None => return false,
        };
        let Some(shader) = shader(&mask, pixel) else {
            return false;
        };
        #[cfg(test)]
        super::super::STRETCH_MASKS.set(super::super::STRETCH_MASKS.get() + 1);
        let mut source = Paint::default();
        source.set_shader(shader);
        let state = canvas.save();
        canvas.reset_matrix();
        canvas.translate((area.left as f32, area.top as f32));
        canvas.draw_rect(
            Rect::from_wh(area.width() as f32, area.height() as f32),
            &source,
        );
        canvas.restore_to_count(state);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_unambiguous_paint_components_take_the_shortcut() {
        for a in 0..=255 {
            for r in 0..=255 {
                let c = Color4f::new(r as f32 / 255., 0., 1., a as f32 / 255.);
                let product = (f64::from(a * r) / 255.).round() as u32;
                assert_eq!(premul(c), Some([product, 0, a, a]));
            }
        }
        assert_eq!(premul(Color4f::new(128.5 / 255., 0., 0., 1.)), None);
        assert_eq!(premul(Color4f::new(1., 1., 1., 0.5)), None);
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn isolated_raster_fill_matches_source_over_transparent() {
        use skia_safe::{ColorSpace, canvas::SaveLayerRec, surfaces};
        let info = ImageInfo::new(
            (8, 256),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        let mut surface = surfaces::raster(&info, None, None).unwrap();
        let canvas = surface.canvas();
        canvas.clear(skia_safe::Color::from_argb(183, 47, 131, 99));
        for y in 0..=255 {
            let a = y as f32 / 255.;
            let mut paint = Paint::default();
            paint
                .set_anti_alias(true)
                .set_color4f(Color4f::new(119. / 255., a, 1., a), None);
            for x in [0., 4.] {
                let bounds = Rect::from_xywh(x, y as f32, 4., 1.);
                let state = canvas.save_layer(&SaveLayerRec::default().bounds(&bounds));
                if x == 0. {
                    canvas.draw_paint(&paint);
                } else {
                    let src = fill_layer(canvas, paint.clone());
                    assert_eq!(src.as_blend_mode(), Some(BlendMode::Src));
                    canvas.draw_paint(&src);
                }
                canvas.restore_to_count(state);
            }
        }
        let mut fractional = Paint::default();
        fractional.set_alpha_f(0.5);
        assert_eq!(
            fill_layer(canvas, fractional).as_blend_mode(),
            Some(BlendMode::SrcOver)
        );
        let map = surface.peek_pixels().unwrap();
        for row in map.bytes().unwrap().chunks(map.row_bytes()) {
            assert_eq!(&row[..16], &row[16..32]);
        }
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn raster_palette_matches_a_padded_mask_and_each_paint_alpha() {
        use skia_safe::{ColorSpace, images, surfaces};
        const WIDTH: i32 = 257;
        const ROW: usize = 512;
        let info = ImageInfo::new(
            (WIDTH, 2),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        let mut paint = Paint::default();
        let mut inside = Paint::default();
        inside.set_blend_mode(BlendMode::DstIn);
        let mut reference = surfaces::raster(&info, None, None).unwrap();
        let mut actual = surfaces::raster(&info, Some(1056), None).unwrap();
        let info = ImageInfo::new((WIDTH, 2), ColorType::Alpha8, AlphaType::Premul, None);
        let mut bytes = [73; 2 * ROW];
        for a in 0..=255 {
            bytes[a] = a as u8;
            bytes[ROW + a] = 255 - a as u8;
        }
        let mask = images::raster_from_data(&info, Data::new_copy(&bytes), ROW).unwrap();
        for a in 0..=255 {
            let y = a as f32 / 255.;
            let color = Color4f::new(y, 91. / 255., 1., y);
            let canvas = reference.canvas();
            canvas.clear(skia_safe::Color::TRANSPARENT);
            canvas.draw_paint(paint.set_anti_alias(true).set_color4f(color, None));
            canvas.draw_image(&mask, (0., 0.), Some(&inside));
            colorize(actual.canvas(), &mask, color).unwrap();
            let expected = reference.peek_pixels().unwrap();
            let map = actual.peek_pixels().unwrap();
            let rows = map.bytes().unwrap().chunks(map.row_bytes());
            for (row, want) in rows.zip(expected.bytes().unwrap().chunks(expected.row_bytes())) {
                assert_eq!(&row[..WIDTH as usize * 4], want, "alpha {a}");
            }
        }
        let half = Color4f::new(1., 1., 1., 0.5);
        assert!(colorize(actual.canvas(), &mask, half).is_none());
        let wrong =
            images::raster_from_data(&info.with_dimensions((22, 2)), Data::new_copy(&bytes), ROW)
                .unwrap();
        assert!(colorize(actual.canvas(), &wrong, Color4f::new(0., 0., 0., 1.)).is_none());
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn shader_matches_both_byte_roundings_through_an_alpha_ramp() -> anyhow::Result<()> {
        use crate::{RenderBackend, RenderPainter};
        use skia_safe::{BlendMode, ImageInfo, canvas::SaveLayerRec, images};
        let mut gpu =
            crate::render::gpu::Gpu::new_for_backend(RenderBackend::Metal, RenderPainter::Gpu)?;
        let ramp: Vec<u8> = (0..=255).collect();
        let info = ImageInfo::new((256, 1), ColorType::Alpha8, AlphaType::Premul, None);
        let mask = images::raster_from_data(&info, Data::new_copy(&ramp), 256).unwrap();
        let (texture, _) = gpu
            .skia_for_test()
            .paint_srgb([512, 256], [0; 2], |canvas, _| {
                for &value in &ramp {
                    let y = f32::from(value);
                    let color = Color4f::new(y / 255., 141. / 255., 1., y / 255.);
                    let mut src = Paint::default();
                    src.set_anti_alias(true).set_color4f(color, None);
                    let mut inside = Paint::default();
                    inside.set_blend_mode(BlendMode::DstIn);
                    let bounds = Rect::from_xywh(0., y, 256., 1.);
                    let state = canvas.save_layer(&SaveLayerRec::default().bounds(&bounds));
                    canvas.draw_paint(&src);
                    canvas.draw_image(&mask, (0., y), Some(&inside));
                    canvas.restore_to_count(state);

                    let state = canvas.save();
                    canvas.translate((256., y));
                    let mut paint = Paint::default();
                    paint.set_shader(shader(&mask, premul(color).unwrap()).unwrap());
                    canvas.draw_rect(Rect::from_wh(256., 1.), &paint);
                    canvas.restore_to_count(state);
                }
                Ok(())
            })?;
        let rgba = gpu.read_texture(&texture)?;
        for (y, row) in rgba.chunks_exact(512 * 4).enumerate() {
            let (layer, actual) = row.split_at(256 * 4);
            assert_eq!(actual, layer, "mask ramp for paint alpha {y}");
            for (x, pixel) in actual.chunks_exact(4).enumerate() {
                assert_eq!(usize::from(pixel[3]), (y * x + 127) / 255);
            }
        }
        Ok(())
    }
}
