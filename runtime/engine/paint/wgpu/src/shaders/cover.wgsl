// What copies of a brush cover together.

struct Cover {
    blocks: Blocks,
    // So many points in a row were looked at for each pixel.
    @size(96) points: i32,
}

@group(0) @binding(0) var<storage, read> covers: array<Cover>;

// At each point the copies are taken together first. Then the points of a pixel
// are averaged.
@fragment
fn cover(work: Work) -> @location(0) vec4f {
    let about = covers[work.number];
    let first = about.blocks.first + pixel(work, about.blocks) * about.points;
    var sum = 0.0;
    for (var y = 0; y < about.points; y++) {
        for (var x = 0; x < about.points; x++) {
            sum += cover_of(textureLoad(source, first + vec2i(x, y), 0).r);
        }
    }
    return vec4f(sum / f32(about.points * about.points));
}
