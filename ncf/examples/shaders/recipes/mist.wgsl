// Mist drifts over a picture. `time` counts seconds. A shader has no clock, so
// the scene keys that control from its first frame to its last.
fn effect(p: vec2f, color: vec4f, size: f32, time: f32, mist: vec4f) -> vec4f {
    let at = p / vec2f(2.0 * size, size) - vec2f(0.3 * time, 0.0);
    let thick = 0.6 * hills(at) + 0.3 * hills(2.0 * at + 7.0) + 0.1 * hills(4.0 * at + 3.0);
    // It lies over the picture, and only where there is one.
    let veil = mist * smoothstep(0.45, 0.75, thick);
    return veil * color.a + color * (1.0 - veil.a);
}

// Noise: soft hills between random numbers from 0 to 1.
fn hills(p: vec2f) -> f32 {
    let cell = floor(p);
    let way = smoothstep(vec2f(0.0), vec2f(1.0), p - cell);
    let above = mix(random(cell), random(cell + vec2f(1.0, 0.0)), way.x);
    let below = mix(random(cell + vec2f(0.0, 1.0)), random(cell + vec2f(1.0, 1.0)), way.x);
    return mix(above, below, way.y);
}

// One number for each cell of a grid. Whole numbers give the same one on every
// graphics card. The usual `fract(sin(..) * 43758.5)` doesn't.
fn random(cell: vec2f) -> f32 {
    let n = vec2u(vec2i(cell)) * vec2u(1597334677u, 3812015801u);
    return f32(((n.x ^ n.y) * 1597334677u) >> 8u) / 16777216.0;
}
