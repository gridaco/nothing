// The artwork of brushes, laid along strokes.

@group(0) @binding(0) var artwork: texture_2d<f32>;
@group(0) @binding(1) var evenly: sampler;

override far = 0.0;

struct Laid {
    @builtin(position) at: vec4f,
    @location(0) artwork: vec2f,
}

@vertex
fn lay(@location(0) at: vec2f, @location(1) artwork: vec2f) -> Laid {
    return Laid(vec4f(at, far, 1.0), artwork);
}

// One point of the artwork. It isn't averaged where it shrinks, or its grain
// would go soft.
@fragment
fn tone(in: Laid) -> @location(0) vec4f {
    let all = vec2f(textureDimensions(artwork));
    return textureSampleLevel(artwork, evenly, in.artwork / all, 0.0);
}
