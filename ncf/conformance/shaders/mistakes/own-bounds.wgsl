const bounds = vec4f(0.0, 0.0, 16.0, 16.0);

fn effect(p: vec2f, color: vec4f) -> vec4f {
    return color * p.x / bounds.z;
}
