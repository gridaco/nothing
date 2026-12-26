@group(0) @binding(0) var texels: texture_2d<f32>;
@group(0) @binding(1) var<uniform> layer: Layer;

struct Layer {
    // Rows that lead from the picture back into the layer.
    inverse_x: vec2<f32>,
    inverse_y: vec2<f32>,
    // Where the layer's upper left corner stands in the picture.
    origin: vec2<f32>,
    // Texels to each pixel of the layer.
    scale: vec2<f32>,
    color: u32,
    // Whether the outermost texels go on around it.
    clamp_edges: u32,
    // Whether each texel is one pixel, and stands where it is.
    exact: u32,
    _padding: u32,
}

fn decode_srgb(encoded: vec3<f32>) -> vec3<f32> {
    return select(pow((encoded + 0.055) / 1.055, vec3(2.4)), encoded / 12.92, encoded <= vec3(0.04045));
}

// The painter multiplies sRGB values by alpha. Blending takes linear ones.
fn linear_premultiplied(color: vec4<f32>) -> vec4<f32> {
    if color.a == 0.0 { return vec4(0.0); }
    let encoded = clamp(color.rgb / color.a, vec3(0.0), vec3(1.0));
    return vec4(decode_srgb(encoded) * color.a, color.a);
}

// The numbers are those of TexelColor in layer.rs.
fn blendable(color: vec4<f32>) -> vec4<f32> {
    switch layer.color {
        case 1u: { return linear_premultiplied(color); }
        case 2u: { return vec4(color.rgb * color.a, color.a); }
        default: { return color; }
    }
}

// A texel, or nothing outside of the texture. Some cards would answer with
// the nearest texel there.
fn tap(texel: vec2<i32>) -> vec4<f32> {
    let nearest = clamp(texel, vec2(0), vec2<i32>(textureDimensions(texels)) - 1);
    if layer.clamp_edges == 0u && any(texel != nearest) { return vec4(0.0); }
    return blendable(textureLoad(texels, nearest, 0));
}

@fragment
fn fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    if layer.exact != 0u {
        return blendable(textureLoad(texels, vec2<i32>(pixel.xy), 0));
    }
    let p = pixel.xy - layer.origin;
    let q = vec2(dot(p, layer.inverse_x), dot(p, layer.inverse_y)) * layer.scale - 0.5;
    let base = vec2<i32>(floor(q));
    let part = fract(q);
    let above = mix(tap(base), tap(base + vec2(1, 0)), part.x);
    let below = mix(tap(base + vec2(0, 1)), tap(base + vec2(1, 1)), part.x);
    return mix(above, below, part.y);
}
