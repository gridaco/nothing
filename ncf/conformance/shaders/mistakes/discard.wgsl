fn effect(p: vec2f, color: vec4f) -> vec4f {
    if p.x < 4.0 {
        discard;
    }
    return color;
}
