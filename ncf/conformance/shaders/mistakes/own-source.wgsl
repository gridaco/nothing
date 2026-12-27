fn source(q: vec2f) -> vec4f {
    return vec4f(q, 0.0, 1.0);
}

fn effect(p: vec2f, color: vec4f) -> vec4f {
    return source(p);
}
