// Works on finished pixels. A work paints one block of its texture and reads
// blocks on others.

// What every work has in common. The numbers after that mean something else to
// each tool.
struct Blocks {
    // Corners: of the block that is painted, and of those that are read.
    here: vec2i,
    first: vec2i,
    second: vec2i,
    // In how many turns it is painted.
    @size(8) turns: u32,
}

@group(1) @binding(0) var source: texture_2d<f32>;
@group(1) @binding(1) var evenly: sampler;
@group(2) @binding(0) var second: texture_2d<f32>;

struct Work {
    @builtin(position) at: vec4f,
    @location(0) @interpolate(flat) number: u32,
    @location(1) @interpolate(flat) turn: u32,
}

// Each turn is a triangle.
@vertex
fn everywhere(
    @builtin(vertex_index) index: u32,
    @builtin(instance_index) number: u32,
) -> Work {
    let corner = index % 3u;
    let at = vec2f(vec2u(corner & 1u, corner >> 1u)) * 4.0 - 1.0;
    return Work(vec4f(at, 0.0, 1.0), number, index / 3u);
}

// The pixel of the block that is painted.
fn pixel(work: Work, blocks: Blocks) -> vec2i {
    return vec2i(work.at.xy) - blocks.here;
}

// Whether it is painted in this turn. Each one paints boxes of pixels all over
// the block, so that no part of the device has to wait for another.
fn is_due(work: Work, blocks: Blocks) -> bool {
    let place = vec2u(pixel(work, blocks)) / 8u;
    return (place.x + place.y * 4u) % blocks.turns == work.turn;
}

// The middle of that pixel.
fn middle(work: Work, blocks: Blocks) -> vec2f {
    return vec2f(pixel(work, blocks)) + 0.5;
}

struct Tap {
    at: vec2f,
    share: f32,
}

struct Gather {
    blocks: Blocks,
    // From the middle of a pixel to where it is on the block that is read.
    scale: vec2f,
    offset: vec2f,
    // The middles of the outermost pixels that can be read.
    low: vec2f,
    high: vec2f,
    first: u32,
    @size(60) count: u32,
}

@group(0) @binding(0) var<storage, read> gathers: array<Gather>;
@group(0) @binding(1) var<storage, read> taps: array<Tap>;

// Read the source between its pixels.
fn between(blocks: Blocks, at: vec2f, low: vec2f, high: vec2f) -> vec4f {
    let there = clamp(at, low, high) + vec2f(blocks.first);
    return textureSampleLevel(source, evenly, there / vec2f(textureDimensions(source)), 0.0);
}

@fragment
fn gather(work: Work) -> @location(0) vec4f {
    let about = gathers[work.number];
    let at = middle(work, about.blocks) * about.scale + about.offset;
    var sum = vec4f();
    for (var number = 0u; number < about.count; number++) {
        let tap = taps[about.first + number];
        sum += between(about.blocks, at + tap.at, about.low, about.high) * tap.share;
    }
    return sum;
}
