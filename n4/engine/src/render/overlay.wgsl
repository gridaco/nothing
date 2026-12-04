@group(0) @binding(0) var artwork: texture_2d<f32>;
@group(0) @binding(1) var<uniform> layer: Layer;
@group(0) @binding(2) var coverage: texture_2d<f32>;
var<private> n4_artwork_sample_offset: vec2<f32>;

struct Layer {
    origin: vec2<i32>,
    artwork_origin: vec2<i32>,
    mask_origin: vec2<i32>,
    opacity: f32,
    amount: f32,
    source_color: u32,
    masked: u32,
    transformed: u32,
    wipe_right_local: i32,
    inverse_x: vec2<f32>,
    inverse_y: vec2<f32>,
    destination_origin: vec2<f32>,
    destination_art: u32,
    clamp_edges: u32,
    snapshot_origin: vec2<i32>,
    artwork_scale: vec2<f32>,
    blur_params: vec4<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>, 3>(vec2(-1.0, -1.0), vec2(3.0, -1.0), vec2(-1.0, 3.0));
    return vec4(corners[index], 0.0, 1.0);
}

fn n4_source(dst: vec2<i32>, texel: vec2<i32>) -> vec4<f32> {
    var color = n4_source_color(textureLoad(artwork, texel, 0), layer.source_color);
    color = n4_grade(n4_blur_mix(dst - layer.origin, texel, color));
    var opacity = layer.opacity;
    if layer.masked != 0u {
        opacity *= textureLoad(coverage, dst - layer.mask_origin, 0).a;
    }
    return effect(dst - layer.origin, color, layer.amount) * opacity;
}

// Each tap sees drawable-local effects before resampling. Transparency beyond
// the artwork and mask must be explicit on backends that clamp texture loads.
fn n4_tap(local: vec2<i32>, screen: vec2<i32>) -> vec4<f32> {
    let texel = select(local + layer.origin, screen, layer.destination_art != 0u) - layer.artwork_origin;
    if layer.clamp_edges != 0u {
        return n4_source(local + layer.origin, clamp(texel, vec2(0), vec2<i32>(textureDimensions(artwork)) - 1));
    }
    if local.x >= layer.wipe_right_local || any(texel < vec2(0)) ||
        any(texel >= vec2<i32>(textureDimensions(artwork))) { return vec4(0.0); }
    if layer.masked != 0u {
        let mask = local - (layer.mask_origin - layer.origin);
        if any(mask < vec2(0)) || any(mask >= vec2<i32>(textureDimensions(coverage))) {
            return vec4(0.0);
        }
    }
    return n4_source(local + layer.origin, texel);
}

// Directly painted artwork can have more or fewer texels than its authored
// bounds. Coverage and point effects continue to take authored coordinates.
fn n4_raster_tap(texel: vec2<i32>) -> vec4<f32> {
    if any(texel < vec2(0)) || any(texel >= vec2<i32>(textureDimensions(artwork))) {
        return vec4(0.0);
    }
    let sample = vec2<f32>(texel) + 0.5;
    let local = floor(sample / layer.artwork_scale);
    let dst = layer.artwork_origin + vec2<i32>(local);
    n4_artwork_sample_offset = sample - (local + 0.5) * layer.artwork_scale;
    if dst.x - layer.origin.x >= layer.wipe_right_local { return vec4(0.0); }
    if layer.masked != 0u {
        let mask = dst - layer.mask_origin;
        if any(mask < vec2(0)) || any(mask >= vec2<i32>(textureDimensions(coverage))) {
            return vec4(0.0);
        }
    }
    return n4_source(dst, texel);
}

fn n4_pixel(pixel: vec4<f32>) -> vec4<f32> {
    if any(layer.artwork_scale != vec2(1.0)) {
        let p = pixel.xy - layer.destination_origin;
        let local = vec2(dot(p, layer.inverse_x), dot(p, layer.inverse_y));
        let q = (local + vec2<f32>(layer.origin - layer.artwork_origin)) * layer.artwork_scale - 0.5;
        let base = vec2<i32>(floor(q));
        let f = fract(q);
        let row0 = mix(n4_raster_tap(base), n4_raster_tap(base + vec2(1, 0)), f.x);
        let row1 = mix(n4_raster_tap(base + vec2(0, 1)), n4_raster_tap(base + vec2(1, 1)), f.x);
        return mix(row0, row1, f.y);
    }
    let dst = vec2<i32>(pixel.xy);
    if layer.transformed == 0u {
        // The integer translation fast path uses a single source texel.
        return n4_source(dst, dst - layer.artwork_origin);
    }
    let p = pixel.xy - layer.destination_origin;
    let q = vec2(dot(p, layer.inverse_x), dot(p, layer.inverse_y)) - vec2(0.5);
    let base = vec2<i32>(floor(q));
    let f = fract(q);
    let row0 = mix(n4_tap(base, dst), n4_tap(base + vec2(1, 0), dst), f.x);
    let row1 = mix(n4_tap(base + vec2(0, 1), dst), n4_tap(base + vec2(1, 1), dst), f.x);
    return mix(row0, row1, f.y);
}
