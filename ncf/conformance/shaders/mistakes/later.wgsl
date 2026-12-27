// A later version could have this function. This one doesn't.
fn effect(p: vec2f, color: vec4f) -> vec4f {
    return color * nothing_depth(p);
}
