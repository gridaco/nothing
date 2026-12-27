// Shows the four numbers of `bounds()` in four rows, from the top: left, top,
// width and height. A row is green if its number is the expected one, and red if
// it isn't.
fn is_near(bounds: vec4f, wanted: vec4f) -> vec4<bool> {
    return abs(bounds - wanted) < vec4f(0.001);
}

fn effect(p: vec2f, color: vec4f, left: f32, top: f32, width: f32, height: f32, past: f32) -> vec4f {
    let bounds = bounds();
    let as_expected = is_near(bounds, vec4f(left, top, width, height));
    let row = clamp(i32(floor(4.0 * (p.y - top) / height)), 0, 3);
    return select(vec4f(1.0, 0.0, 0.0, 1.0), vec4f(0.0, 1.0, 0.0, 1.0), as_expected[row]);
}

// It paints this much farther. The numbers stay the same.
fn reach(left: f32, top: f32, width: f32, height: f32, past: f32) -> f32 {
    return past;
}
