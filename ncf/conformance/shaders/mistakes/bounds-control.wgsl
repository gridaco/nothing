fn effect(p: vec2f, color: vec4f, bounds: vec4f) -> vec4f {
    return bounds * color.a;
}
