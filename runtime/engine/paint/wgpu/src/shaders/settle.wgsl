// Copies a finished window into the bytes of the picture.

@group(0) @binding(0) var window: texture_2d<f32>;

struct Settled {
    @builtin(position) at: vec4f,
    @location(0) @interpolate(flat, either) corner: vec2i,
}

@vertex
fn everywhere(@builtin(vertex_index) number: u32, @builtin(instance_index) window: u32) -> Settled {
    let at = vec2f(vec2u(number & 1u, number >> 1u)) * 4.0 - 1.0;
    // Where the window begins in the picture, see `settle` in `average.rs`.
    let corner = vec2i(vec2u(window & 0xffffu, window >> 16u));
    return Settled(vec4f(at, 0.0, 1.0), corner);
}

@fragment
fn settle(in: Settled) -> @location(0) vec4f {
    return textureLoad(window, vec2i(in.at.xy) - in.corner, 0);
}
