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

// Bent artwork. Where it shrinks, all that falls on a pixel is averaged.
@fragment
fn strip(in: Laid) -> @location(0) vec4f {
    let all = textureDimensions(artwork);
    let across = dpdx(in.artwork);
    let down = dpdy(in.artwork);
    let size = clamp(sqrt(across * across + down * down), vec2f(1.0), vec2f(all));
    return together(artwork, in.artwork, size, vec2i(all));
}

// A point of a whole copy.
@fragment
fn copy(in: Laid) -> @location(0) vec4f {
    let all = vec2f(textureDimensions(artwork));
    return textureSampleLevel(artwork, evenly, in.artwork / all, 0.0);
}
