// Turns what is there into light of one color. After a blur, that is a glow.
// No color can be brighter than its alpha, so on a light ground this would lie
// like paint. On a layer of its own with blend-mode="screen" it adds light.
fn effect(p: vec2f, color: vec4f, strength: f32, light: vec4f) -> vec4f {
    return light * min(strength * color.a, 1.0);
}
