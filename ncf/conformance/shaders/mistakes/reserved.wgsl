struct Look {
    ink: vec4f,
    nothing_edge: f32,
}

fn effect(p: vec2f, color: vec4f) -> vec4f {
    let look = Look(color, 0.0);
    return look.ink;
}
