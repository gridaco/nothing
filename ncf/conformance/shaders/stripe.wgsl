// Paints a stripe between two distances from the left. The rest stays as it is.
fn effect(p: vec2f, color: vec4f, left: f32, right: f32, ink: vec4f) -> vec4f {
    if p.x >= left && p.x < right {
        return ink;
    }
    return color;
}
