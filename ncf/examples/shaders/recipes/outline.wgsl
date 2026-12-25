// Draws one line around everything in a group.
fn effect(p: vec2f, color: vec4f, width: f32, ink: vec4f) -> vec4f {
    // Is anything within that distance? Look around on two rings, so that a
    // small thing doesn't hide between them.
    var near = color.a;
    for (var k = 0; k < 24; k++) {
        let angle = 6.283185 * f32(k) / 24.0;
        let way = width * vec2f(cos(angle), sin(angle));
        near = max(near, max(source(p + way).a, source(p + 0.5 * way).a));
    }
    return color + ink * near * (1.0 - color.a);
}

// The line lies outside of the picture. It takes every control of `effect`, also
// those that it doesn't need.
fn reach(width: f32, ink: vec4f) -> f32 {
    return width + 1.0;
}
