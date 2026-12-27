// What all samples of a pixel leave together.

@group(1) @binding(0) var sheet: texture_multisampled_2d<f32>;
@group(2) @binding(0) var split: texture_2d<f32>;

@vertex
fn everywhere(@builtin(vertex_index) corner: u32) -> @builtin(position) vec4f {
    let at = vec2f(vec2u(corner & 1u, corner >> 1u)) * 4.0 - 1.0;
    return vec4f(at, 0.0, 1.0);
}

// Turns add up in numbers of 16 bits, which hold all multiples of one part of
// this. So nothing gets lost in the sum.
const PARTS = 2048.0;

@fragment
fn average(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let pixel = vec2i(at.xy);
    if textureLoad(split, pixel, 0).r == 0.0 {
        // Only one sample was painted.
        if turn.first == 0u {
            discard;
        }
        let color = textureLoad(sheet, pixel - vec2i(before(0u, 0u)), 0);
        return floor(color * PARTS + 0.5) / PARTS;
    }
    var sum = vec4f();
    for (var tile = 0u; tile < turn.here.count; tile++) {
        let there = vec2i(corner(turn.here, tile)) + pixel;
        for (var sample = 0u; sample < 4u; sample++) {
            sum += textureLoad(sheet, there - vec2i(before(tile, sample)), sample);
        }
    }
    // Turns that round at different points are right together.
    return floor(sum * turn.share * PARTS + turn.through) / PARTS;
}
