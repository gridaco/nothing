// Every second stripe takes the ink. Key `shift` to move them: at 1 each one
// stands where the next one of its color was.
fn effect(p: vec2f, color: vec4f, width: f32, shift: f32, ink: vec4f) -> vec4f {
    // Left of zero and above it, points are negative. `fract` counts on evenly
    // there. `%` keeps the sign, so stripes made with it stop at zero.
    let at = fract((p.x + 2.0 * p.y) / (2.0 * width) - shift);
    return select(color, ink * color.a, at < 0.5);
}
