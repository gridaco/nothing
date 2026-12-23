// So many pixels of an image are read for one of the picture, across and down.
// If more of them fall together, nobody can tell them apart, and reading all of
// them one by one would take so long that a device gives up.
const READS: i32 = 64;

// The average of all pixels of an image that a box covers, each by how much of
// it lies there, or the nearest ones if it covers none.
fn together(image: texture_2d<f32>, at: vec2f, size: vec2f, all: vec2i) -> vec4f {
    let low = clamp(at - size / 2.0, vec2f(), vec2f(all - 1));
    let high = clamp(at + size / 2.0, vec2f(1.0), vec2f(all));
    let first = vec2i(floor(low));
    let end = vec2i(ceil(high));
    let step = (end - first + READS - 1) / READS;
    var sum = vec4f();
    for (var y = first.y; y < end.y; y += step.y) {
        let down = min(high.y, f32(y + step.y)) - max(low.y, f32(y));
        for (var x = first.x; x < end.x; x += step.x) {
            let across = min(high.x, f32(x + step.x)) - max(low.x, f32(x));
            let there = min(vec2i(x, y) + step / 2, all - 1);
            sum += textureLoad(image, there, 0) * across * down;
        }
    }
    let covered = high - low;
    return sum / (covered.x * covered.y);
}
