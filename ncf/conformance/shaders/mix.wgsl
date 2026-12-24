// Mixes the picture with a color, evenly in light.
fn effect(p: vec2f, color: vec4f, ink: vec4f, amount: f32) -> vec4f {
    return mix(color, ink, amount);
}
