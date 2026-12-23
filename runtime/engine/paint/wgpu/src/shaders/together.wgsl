// Average the pixels of an image that lie under a box, each by how much of it
// does. The outermost ones go on without an end.
fn together(image: texture_2d<f32>, at: vec2f, size: vec2f, all: vec2i) -> vec4f {
    let low = at - size / 2.0;
    let high = at + size / 2.0;
    let first = vec2i(floor(low));
    let last = vec2i(ceil(high)) - 1;
    var sum = vec4f();
    for (var y = first.y; y <= last.y; y++) {
        let down = min(high.y, f32(y + 1)) - max(low.y, f32(y));
        for (var x = first.x; x <= last.x; x++) {
            let across = min(high.x, f32(x + 1)) - max(low.x, f32(x));
            let there = clamp(vec2i(x, y), vec2i(), all - 1);
            sum += textureLoad(image, there, 0) * across * down;
        }
    }
    return sum / (size.x * size.y);
}
