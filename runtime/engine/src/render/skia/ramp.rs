//! Gradients. The ramp owns the stop interpolation. A diamond changes only
//! the coordinates.
use super::outline::color;
use anyhow::{Context, Result, anyhow, ensure};
use nothing_picture::{Gradient, Ramp};
use skia_safe::{Color4f, Data, RuntimeEffect, Shader, TileMode, gradient};
use std::cell::OnceCell;

pub(super) fn shader(gradient: &Gradient, graphite: bool) -> Result<Shader> {
    let colors: Vec<_> = gradient.stops.iter().map(|s| color(&s.color)).collect();
    let offsets: Vec<_> = gradient.stops.iter().map(|stop| stop.at).collect();
    let (colors, offsets) = (colors.as_slice(), offsets.as_slice());
    // SkGradientBaseShader adds implicit end stops before Graphite chooses
    // between eight inline stops and storage-buffer evaluation. The latter
    // passes storage pointers to functions, unsupported by wgpu 30's Naga.
    debug_assert!(colors.len() >= 2);
    let padded =
        offsets.len() + usize::from(offsets[0] > 0.) + usize::from(offsets[offsets.len() - 1] < 1.);
    if graphite && padded > 8 {
        return table(&gradient.ramp, colors, offsets);
    }
    let stops = gradient::Colors::new(colors, Some(offsets), TileMode::Clamp, None);
    let ramp = gradient::Gradient::new(stops, gradient::Interpolation::default());
    match gradient.ramp {
        Ramp::Linear {
            from: [ax, ay],
            to: [bx, by],
        } => gradient::shaders::linear_gradient(((ax, ay), (bx, by)), &ramp, None),
        Ramp::Radial {
            center: [x, y],
            radius,
        } => gradient::shaders::radial_gradient(((x, y), radius), &ramp, None),
        Ramp::Sweep { center: [x, y] } => {
            gradient::shaders::sweep_gradient((x, y), (0., 360.), &ramp, None)
        }
        Ramp::Diamond {
            center: [x, y],
            radii: [rx, ry],
        } => {
            let child = gradient::shaders::linear_gradient(((0., 0.), (1., 0.)), &ramp, None)
                .context("create diamond color ramp")?;
            return effect(&DIAMOND, DIAMOND_SOURCE, &[x, y, rx, ry], child);
        }
    }
    .context("create gradient")
}

const DIAMOND_SOURCE: &str = r#"
    uniform shader ramp;
    uniform float4 box;
    half4 main(float2 p) {
        float2 d = abs(p - box.xy) / box.zw;
        return ramp.eval(float2(d.x + d.y, 0));
    }
"#;

type Program = OnceCell<Result<RuntimeEffect, String>>;
thread_local! {
    static DIAMOND: Program = const { OnceCell::new() };
    static TABLE: Program = const { OnceCell::new() };
}

fn effect(
    cache: &'static std::thread::LocalKey<Program>,
    source: &str,
    params: &[f32],
    child: Shader,
) -> Result<Shader> {
    cache.with(|cache| {
        let program = cache
            .get_or_init(|| RuntimeEffect::make_for_shader(source, None))
            .as_ref()
            .map_err(|e| anyhow!("compile gradient: {e}"))?;
        let data = params
            .iter()
            .flat_map(|v| v.to_ne_bytes())
            .collect::<Vec<_>>();
        program
            .make_shader(Data::new_with_owner(data), &[child.into()], None)
            .context("create gradient shader")
    })
}

// Search the authored offsets, not a uniformly resampled color strip.
// The interval ends at the first stop strictly past t, so coincident
// stops retain their two distinct limiting colors.
const TABLE_SOURCE: &str = r#"
    uniform shader stops;
    uniform float4 shape;
    uniform float4 info;

    float2 at(float i) {
        float row = floor(i / info.y);
        return float2(5 * (i - row * info.y), row) + 0.5;
    }

    float readValue(float2 uv) {
        float4 bytes = floor(float4(stops.eval(uv)) * 255 + 0.5);
        return dot(bytes.rgb, float3(65536, 256, 1)) / 8388608 * exp2(bytes.a - 127);
    }

    float4 readColor(float2 uv) {
        return float4(readValue(uv + float2(1, 0)), readValue(uv + float2(2, 0)),
                      readValue(uv + float2(3, 0)), readValue(uv + float2(4, 0)));
    }

    half4 main(float2 p) {
        float2 q = p - shape.xy;
        float t;
        if (info.z == 0) {
            t = dot(q, shape.zw) / dot(shape.zw, shape.zw);
        } else if (info.z == 1) {
            t = length(q) / shape.z;
        } else if (info.z == 2) {
            t = q.y == 0 ? (q.x < 0 ? 0.5 : 0.0) : fract(atan(q.y, q.x) / 6.28318530718);
        } else {
            float2 d = abs(q) / shape.zw;
            t = d.x + d.y;
        }
        float lo = 0, hi = info.x;
        // Up to 1024 stops per row, at most 8192 rows. One extra
        // comparison distinguishes the two sides of the last interval.
        for (int i = 0; i < 24; ++i) {
            if (lo < hi) {
                float mid = floor(lo + (hi - lo) * 0.5);
                if (readValue(at(mid)) <= t) lo = mid + 1;
                else hi = mid;
            }
        }
        float2 left = at(max(lo - 1, 0.0));
        float2 right = at(min(lo, info.x - 1));
        float a = readValue(left), b = readValue(right);
        float f = a < b ? (t - a) / (b - a) : 0;
        float4 color = mix(readColor(left), readColor(right), f);
        return half4(color.rgb * color.a, color.a);
    }
"#;

fn table(ramp: &Ramp, colors: &[Color4f], offsets: &[f32]) -> Result<Shader> {
    use skia_safe::{AlphaType, ColorType, FilterMode, ImageInfo, images};
    let ([x, y], [u, v], kind) = match *ramp {
        Ramp::Linear { from, to } => (from, [to[0] - from[0], to[1] - from[1]], 0.),
        Ramp::Radial { center, radius } => (center, [radius; 2], 1.),
        Ramp::Sweep { center } => (center, [0.; 2], 2.),
        Ramp::Diamond { center, radii } => (center, radii, 3.),
    };
    let count = offsets.len();
    // Five texels per stop fit in the native 8192-wide surface limit.
    // The power-of-two stride keeps the shader's row arithmetic exact.
    let stride = count.min(1024);
    let rows = count.div_ceil(stride);
    ensure!(
        rows <= crate::MAX_SURFACE_DIMENSION as usize,
        "gradient stop table exceeds native surface dimensions"
    );
    let info = ImageInfo::new(
        ((stride * 5) as i32, rows as i32),
        ColorType::RGBA8888,
        AlphaType::Unpremul,
        None,
    );
    let size = info.min_row_bytes() * rows;
    let mut data = Vec::new();
    data.try_reserve_exact(size)
        .context("allocate gradient stop table")?;
    for (&t, c) in offsets.iter().zip(colors) {
        // Raw RGBA8 is available without Float32Filterable. Carry each
        // nonnegative f32 as a 24-bit significand and biased exponent.
        for v in [t, c.r, c.g, c.b, c.a] {
            let exponent = (v.to_bits() >> 23) as u8;
            let significand = (v.to_bits() & 0x7fffff) | (u32::from(exponent != 0) << 23);
            data.extend_from_slice(&significand.to_be_bytes()[1..]);
            data.push(exponent.max(1));
        }
    }
    data.resize(size, 0);
    let image = images::raster_from_data(&info, Data::new_with_owner(data), info.min_row_bytes())
        .context("create stop table")?;
    let child = image
        .to_raw_shader(
            (TileMode::Clamp, TileMode::Clamp),
            FilterMode::Nearest,
            None,
        )
        .context("read stop table")?;
    effect(
        &TABLE,
        TABLE_SOURCE,
        &[x, y, u, v, count as f32, stride as f32, kind, 0.],
        child,
    )
}
