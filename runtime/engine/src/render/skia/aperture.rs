//! Resolve one plane's aperture on the same Graphite canvas as the enclosing picture.
use anyhow::{Context, Result, anyhow, ensure};
use nothing_format::ncf::perspective::{Camera, PlanePose, pupil, rotation_axes};
use skia_safe::{Canvas, Data, FilterMode, Image, Paint, Rect, RuntimeEffect, Shader, TileMode};
use std::cell::OnceCell;

const SOURCE: &str = r#"
    const int taps = APERTURE_TAPS;
    uniform shader artwork;
    uniform float4 background;
    uniform float4 viewport;
    uniform float4 clip;
    uniform float4 axisU;
    uniform float4 axisV;
    uniform float4 axisZ;
    uniform float4 origins[taps];
    uniform float4 directions[taps];

    float linearChannel(float srgb) {
        return srgb <= 0.04045 ? srgb / 12.92 : pow((srgb + 0.055) / 1.055, 2.4);
    }

    float4 linearPremul(float4 color) {
        if (color.a <= 0.0) {
            return float4(0);
        }
        float3 straight = clamp(color.rgb / color.a, 0.0, 1.0);
        return float4(linearChannel(straight.r), linearChannel(straight.g),
                      linearChannel(straight.b), 1.0) * color.a;
    }

    half4 main(float2 xy) {
        float2 q = (xy - viewport.xy) * viewport.z;
        float3 directionFromCenter = float3(dot(axisU.xy, q), dot(axisV.xy, q), dot(axisZ.xy, q));
        float4 base = linearPremul(background);
        float4 sum = base * float(taps);
        for (int i = 0; i < taps; ++i) {
            float3 direction = directionFromCenter + directions[i].xyz;
            float3 origin = origins[i].xyz;
            float depth = 0.0;
            if (direction.z != 0.0) {
                depth = -origin.z / direction.z;
            }
            if (depth >= clip.x && depth <= clip.y) {
                float4 front = artwork.eval(origin.xy + depth * direction.xy);
                if (front.a > 0.0) {
                    float4 ray = front + background * (1.0 - front.a);
                    sum += linearPremul(ray) - base;
                }
            }
        }
        if (sum.a <= 0.0) {
            return half4(0);
        }
        float alpha = sum.a / float(taps);
        return half4(fromLinearSrgb(half3(sum.rgb / sum.a)) * alpha, alpha);
    }
"#;

thread_local! {
    static PINHOLE: OnceCell<std::result::Result<RuntimeEffect, String>> = const { OnceCell::new() };
    static APERTURE: OnceCell<std::result::Result<RuntimeEffect, String>> = const { OnceCell::new() };
}

pub(super) struct PlaneImage<'a> {
    pub(super) pose: PlanePose,
    pub(super) origin: [f64; 2],
    pub(super) pixels_per_unit: f64,
    pub(super) image: &'a Image,
}

pub(super) fn draw_image(
    canvas: &Canvas,
    camera: &Camera,
    viewport: [f64; 2],
    plane: PlaneImage<'_>,
    bg: [u8; 4],
) -> Result<bool> {
    if canvas.recorder().is_none() {
        return Ok(false);
    }
    let Some(shader) = aperture_shader(camera, viewport, plane, bg)? else {
        return Ok(false);
    };
    let mut paint = Paint::default();
    paint.set_shader(shader);
    canvas.draw_rect(
        Rect::from_wh(viewport[0] as f32, viewport[1] as f32),
        &paint,
    );
    Ok(true)
}

fn aperture_shader(
    camera: &Camera,
    viewport: [f64; 2],
    plane: PlaneImage<'_>,
    bg: [u8; 4],
) -> Result<Option<Shader>> {
    let projection_scale = viewport[0] * (camera.focal_length_mm / camera.sensor_width_mm);
    let reciprocal = projection_scale.recip();
    if !(reciprocal as f32).is_finite()
        || reciprocal as f32 <= 0.
        || camera.clip_near as f32 <= 0.
        || camera.clip_near as f32 >= camera.clip_far as f32
    {
        return Ok(None);
    }
    let Some(child) =
        plane
            .image
            .to_raw_shader((TileMode::Decal, TileMode::Decal), FilterMode::Linear, None)
    else {
        return Ok(None);
    };
    let samples = pupil(camera.aperture_radius());
    let cache = if samples.len() == 1 {
        &PINHOLE
    } else {
        &APERTURE
    };
    cache.with(|cache| {
        let effect = cache
            .get_or_init(|| {
                let code = SOURCE.replace("APERTURE_TAPS", &samples.len().to_string());
                RuntimeEffect::make_for_shader(code, None)
            })
            .as_ref()
            .map_err(|message| anyhow!("compile perspective aperture shader: {message}"))?;
        let (origins, directions, axes) = rays(camera, &plane, &samples);
        let viewport_uniform = [viewport[0] * 0.5, viewport[1] * 0.5, reciprocal, 0.];
        let clip_uniform = [camera.clip_near, camera.clip_far, 0., 0.];
        let background = bg.map(|byte| f64::from(byte) / 255.);
        let mut data = vec![0; effect.uniform_size()];
        for (name, values) in [
            ("background", &background[..]),
            ("viewport", &viewport_uniform),
            ("clip", &clip_uniform),
            ("axisU", &axes[0]),
            ("axisV", &axes[1]),
            ("axisZ", &axes[2]),
            ("origins", origins.as_flattened()),
            ("directions", directions.as_flattened()),
        ] {
            if !values.iter().all(|&value| (value as f32).is_finite()) {
                return Ok(None);
            }
            let uniform = effect
                .find_uniform(name)
                .with_context(|| format!("missing {name} uniform"))?;
            ensure!(
                uniform.count() as usize * 4 == values.len(),
                "invalid {name} uniform size"
            );
            let offset = uniform.offset();
            for (index, &value) in values.iter().enumerate() {
                let start = offset + index * 4;
                data[start..start + 4].copy_from_slice(&(value as f32).to_ne_bytes());
            }
        }
        Ok(effect.make_shader(Data::new_copy(&data), &[child.into()], None))
    })
}

type RayUniform = [f64; 4];

fn rays(
    camera: &Camera,
    plane: &PlaneImage<'_>,
    samples: &[[f64; 2]],
) -> (Vec<RayUniform>, Vec<RayUniform>, [RayUniform; 3]) {
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let camera_axes = rotation_axes(camera.rotation);
    let to_view = |v| camera_axes.map(|axis| dot(axis, v));
    let axes = rotation_axes(plane.pose.rotation).map(to_view);
    let center = to_view(std::array::from_fn(|i| {
        plane.pose.translation[i] - camera.position[i]
    }));
    let density = plane.pixels_per_unit;
    let mut origins = Vec::with_capacity(samples.len());
    let mut directions = Vec::with_capacity(samples.len());
    // Express the ray's first two axes in texture pixels. Depth stays in scene units.
    for &[x, y] in samples {
        let relative = [x - center[0], y - center[1], -center[2]];
        let [u, v, z] = axes.map(|axis| dot(axis, relative));
        let [du, dv, dz] = axes.map(|axis| {
            dot(
                axis,
                [-x / camera.focus_distance, -y / camera.focus_distance, -1.],
            )
        });
        origins.push([
            (u - plane.origin[0]) * density,
            (v - plane.origin[1]) * density,
            z,
            0.,
        ]);
        directions.push([du * density, dv * density, dz, 0.]);
    }
    let [u, v, z] = axes;
    (
        origins,
        directions,
        [
            [u[0] * density, u[1] * density, 0., 0.],
            [v[0] * density, v[1] * density, 0., 0.],
            [z[0], z[1], 0., 0.],
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_format::ncf::perspective::{Plane, Texture, render};
    use skia_safe::{AlphaType, Color, ColorSpace, ColorType, ImageInfo, gpu, gpu::graphite};

    #[test]
    fn shader_matches_cpu_reference_at_clip_and_defocus_edges() -> Result<()> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))?;
        let mut gpu = graphite::wgpu::context_factory::make_wgpu(&device, &queue, None)
            .context("test Graphite context")?;
        let mut recorder = gpu.make_recorder(None).context("test Graphite recorder")?;
        let size = [16, 16];
        let viewport = size.map(|n| n as f64);
        let plane = Plane {
            pose: PlanePose {
                translation: [0., 0., -8.],
                rotation: [0., 30., 0.],
            },
            texture: Texture {
                origin: [-2., -2.],
                pixels_per_unit: 2.,
                width: 8,
                height: 8,
                rgba: [128, 0, 0, 128].repeat(64),
            },
        };
        let info = ImageInfo::new(
            (8, 8),
            ColorType::RGBA8888,
            AlphaType::Premul,
            ColorSpace::new_srgb(),
        );
        let mut artwork =
            graphite::surfaces::render_target(&mut recorder, &info, gpu::Mipmapped::No, None, None)
                .context("test Graphite artwork")?;
        artwork.canvas().clear(Color::from_argb(128, 255, 0, 0));
        let image = graphite::surfaces::as_image(&artwork).context("test plane image")?;
        drop(artwork);
        let background = [0, 0, 96, 128];
        for f_stop in [0., 4.] {
            let camera = Camera {
                position: [0.; 3],
                rotation: [0.; 3],
                focal_length_mm: 36.,
                sensor_width_mm: 36.,
                f_stop,
                focus_distance: 12.,
                meters_per_unit: 0.001,
                clip_near: 8.06,
                clip_far: 20.,
            };
            let plane_image = |image| PlaneImage {
                pose: plane.pose,
                origin: plane.texture.origin,
                pixels_per_unit: plane.texture.pixels_per_unit,
                image,
            };
            let info = ImageInfo::new(
                (size[0] as i32, size[1] as i32),
                ColorType::RGBA8888,
                AlphaType::Premul,
                ColorSpace::new_srgb(),
            );
            let mut actual = vec![0; 16 * 16 * 4];
            let expected = render(
                &camera,
                viewport,
                size,
                std::slice::from_ref(&plane),
                background,
            )
            .map_err(|error| anyhow!(error))?;
            let mut surface = graphite::surfaces::render_target(
                &mut recorder,
                &info,
                gpu::Mipmapped::No,
                None,
                None,
            )
            .context("test Graphite surface")?;
            surface.canvas().clear(skia_safe::Color::TRANSPARENT);
            assert!(draw_image(
                surface.canvas(),
                &camera,
                viewport,
                plane_image(&image),
                background
            )?);
            let mut recording = recorder.snap().context("snap test Graphite surface")?;
            assert_eq!(
                gpu.insert_recording(&graphite::InsertRecordingInfo::new(&mut recording)),
                graphite::InsertStatus::Success
            );
            assert!(gpu.read_pixels(
                &mut surface,
                &info,
                &mut actual,
                info.min_row_bytes(),
                (0, 0)
            ));
            compare(f_stop, &actual, &expected);
        }
        Ok(())
    }

    fn compare(f_stop: f64, actual: &[u8], expected: &[u8]) {
        for (index, (&actual, &expected)) in actual.iter().zip(expected).enumerate() {
            assert!(
                actual.abs_diff(expected) <= 2,
                "f/{f_stop}, channel {index}: {actual} vs {expected}"
            );
        }
    }
}
