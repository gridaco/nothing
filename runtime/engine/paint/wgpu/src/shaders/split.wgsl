// Draws lines over the middle of every pixel that they run through.

// The same as in `fill.wgsl`.
const SIDE = 8192.0;

// A box around a line. Seen along the line or across it, the corners of a pixel
// are farther away from its middle than the edges, if the line is slanted.
@vertex
fn along(
    @location(0) start: vec2f,
    @location(1) end: vec2f,
    @location(2) reach: f32,
    @builtin(vertex_index) number: u32,
) -> @builtin(position) vec4f {
    let way = end - start;
    let far = length(way);
    var along = vec2f(1.0, 0.0);
    if far > 0.0 {
        along = way / far;
    }
    let across = vec2f(-along.y, along.x);
    let farther = reach * (abs(along.x) + abs(along.y));
    let side = vec2f(vec2u(number >> 1u, number & 1u)) * 2.0 - 1.0;
    let at = select(start, end, side.x > 0.0) + (along * side.x + across * side.y) * farther;
    let on_target = at * 2.0 / SIDE - 1.0;
    return vec4f(on_target.x, -on_target.y, 0.0, 1.0);
}

@fragment
fn split() -> @location(0) vec4f {
    return vec4f(1.0);
}
