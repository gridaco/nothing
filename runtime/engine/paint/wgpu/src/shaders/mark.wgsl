// The artwork of brushes, laid along strokes.

@group(0) @binding(0) var artwork: texture_2d<f32>;
@group(0) @binding(1) var evenly: sampler;

override far = 0.0;

struct Laid {
    @builtin(position) at: vec4f,
    @location(0) artwork: vec2f,
    // A part of a step that is added to a density before it is rounded down.
    // One copy after another has another part, spread evenly from 0 to 1. So
    // what one of them loses, others gain.
    @location(1) @interpolate(flat) more: f32,
}

@vertex
fn lay(
    @builtin(vertex_index) corner: u32,
    @location(0) at: vec2f,
    @location(1) artwork: vec2f,
) -> Laid {
    // Two triangles are a copy. The other number is the golden ratio.
    let more = f32((corner / 6u * 40503u) & 0xffffu) / 65536.0;
    return Laid(vec4f(at, far, 1.0), artwork, more);
}

// One point of the artwork. It isn't averaged where it shrinks, or its grain
// would go soft.
fn read(in: Laid) -> f32 {
    let all = vec2f(textureDimensions(artwork));
    return textureSampleLevel(artwork, evenly, in.artwork / all, 0.0).r;
}

@fragment
fn tone(in: Laid) -> @location(0) vec4f {
    return vec4f(read(in));
}

// Densities are added up as numbers with eleven bits, and devices round these
// in their own ways. Whole steps of this size add up exactly until a fiftieth
// of the light is left, however many copies there are and however faint.
const STEP: f32 = 1.0 / 512.0;

@fragment
fn density(in: Laid) -> @location(0) vec4f {
    return vec4f(floor(density_of(read(in)) / STEP + in.more) * STEP);
}
