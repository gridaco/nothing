// Frames of a video that shrink.

struct Shrink {
    blocks: Blocks,
    // From pixels of the block to those of the frame.
    back: mat3x2f,
    // How many pixels of the frame fall together, across and down.
    size: vec2f,
    @size(64) frame: vec2i,
}

@group(0) @binding(0) var<storage, read> shrinks: array<Shrink>;

@fragment
fn shrink(work: Work) -> @location(0) vec4f {
    let about = shrinks[work.number];
    let at = about.back * vec3f(middle(work, about.blocks), 1.0);
    return together(source, at, about.size, about.frame);
}
