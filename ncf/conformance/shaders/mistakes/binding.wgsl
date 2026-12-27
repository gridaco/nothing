@group(0) @binding(0) var other: texture_2d<f32>;

fn effect(p: vec2f, color: vec4f) -> vec4f {
    return textureLoad(other, vec2u(p), 0);
}
