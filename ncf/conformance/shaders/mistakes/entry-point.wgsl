fn effect(p: vec2f, color: vec4f) -> vec4f {
    return color;
}

@fragment
fn paint() -> @location(0) vec4f {
    return vec4f(1.0);
}
