//! A single flat source through a device mask. Keep the two RGBA8
//! roundings of the paint layer and DstIn before normal composition.
use super::super::ToneMap;
use super::{BrushBatch, Coverage, ToneMark};
use skia_safe::{
    AlphaType, Canvas, Color4f, ColorType, Data, FilterMode, IRect, Image, Paint, Rect, RoundOut,
    RuntimeEffect, Shader, TileMode,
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
fn premul(c: Color4f) -> Option<[f32; 4]> {
    let src = [c.r, c.g, c.b, c.a];
    let bytes = src.map(|v| (v * 255.).round() as u8);
    if bytes.map(|v| f32::from(v) / 255.) != src {
        return None;
    }
    let [r, g, b, a] = bytes.map(u32::from);
    Some([r, g, b, 255].map(|v| ((v * a + 127) / 255) as f32))
}

fn shader(mask: &Image, pixel: [f32; 4]) -> Option<Shader> {
    EFFECT.with(|cell| {
        let effect = cell
            .get_or_init(|| RuntimeEffect::make_for_shader(SOLID, None).ok())
            .as_ref()?;
        let child = mask.to_raw_shader(
            (TileMode::Clamp, TileMode::Clamp),
            FilterMode::Nearest,
            None,
        )?;
        effect.make_shader(
            Data::new_copy(bytemuck::cast_slice(&pixel)),
            &[child.into()],
            None,
        )
    })
}

impl ToneMark<'_> {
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
        let info = canvas.image_info();
        if info.color_type() != ColorType::RGBA8888
            || info.alpha_type() != AlphaType::Premul
            || !info.color_space().is_some_and(|cs| cs.is_srgb())
        {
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
                let product = (f64::from(a * r) / 255.).round() as f32;
                assert_eq!(premul(c), Some([product, 0., a as f32, a as f32]));
            }
        }
        assert_eq!(premul(Color4f::new(128.5 / 255., 0., 0., 1.)), None);
        assert_eq!(premul(Color4f::new(1., 1., 1., 0.5)), None);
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
