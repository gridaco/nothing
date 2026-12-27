fn effect(p: vec2f, color: vec4f) -> vec4f {
    return vec4f(dpdx(color.r));
}
