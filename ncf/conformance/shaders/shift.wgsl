// The same picture, moved to the right and down.
fn effect(p: vec2f, color: vec4f, x: f32, y: f32) -> vec4f {
    return source(p - vec2f(x, y));
}
