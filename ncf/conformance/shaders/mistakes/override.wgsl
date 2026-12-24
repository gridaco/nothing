override amount: f32 = 0.5;

fn effect(p: vec2f, color: vec4f) -> vec4f {
    return color * amount;
}
