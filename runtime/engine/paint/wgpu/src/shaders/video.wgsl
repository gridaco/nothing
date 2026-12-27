// Turns the colors of a movie into stored sRGB, as `video_color` of the picture
// crate does. That says what the numbers mean. Whole numbers are exact on every
// device, so both leave the same bytes.

// How bright each pixel is, one byte each, and after them for each two by two
// how blue they are, and then how red.
@group(0) @binding(0) var<storage, read> bytes: array<u32>;
@group(0) @binding(1) var<uniform> size: vec2u;
@group(0) @binding(2) var<storage, read> tones: array<i32>;

const BELOW_BLACK = 2048;

// One triangle over everything.
@vertex
fn everywhere(@builtin(vertex_index) number: u32) -> @builtin(position) vec4f {
    let at = vec2u(number << 1u, number) & vec2u(2u);
    return vec4f(vec2f(at) * 2.0 - 1.0, 0.0, 1.0);
}

fn stored(at: u32) -> i32 {
    return i32((bytes[at / 4u] >> (at % 4u * 8u)) & 255u);
}

fn tone(sum: i32) -> i32 {
    let last = i32(arrayLength(&tones)) - 1;
    return tones[clamp(((sum + 64) >> 7u) + BELOW_BLACK, 0, last)];
}

fn short(sum: i32) -> i32 {
    return (sum + 65536) >> 17u;
}

@fragment
fn color(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let pixel = vec2u(at.xy);
    let four = pixel / 2u;
    let all = size.x * size.y;
    let blue = all + four.y * (size.x / 2u) + four.x;
    let u = stored(blue) - 128;
    let v = stored(blue + all / 4u) - 128;
    let y = (stored(pixel.y * size.x + pixel.x) - 16) * 16758;
    let r = tone(y + v * 25802);
    let g = tone(y - u * 3069 - v * 7670);
    let b = tone(y + u * 30402);
    // On the way a movie holds it, in twelve bits.
    let gray = clamp(short(r * 3980 + g * 13389 + b * 1352), 0, 4095) * 8192;
    let cb = clamp(short(b * 9360 - r * 2145 - g * 7215), -2048, 2047);
    let cr = clamp(short(r * 9360 - g * 8502 - b * 858), -2048, 2047);
    let color = vec3i(
        short(gray + cr * 12901),
        short(gray - cb * 1534 - cr * 3835),
        short(gray + cb * 15201),
    );
    return vec4f(vec3f(clamp(color, vec3i(0), vec3i(255))) / 255.0, 1.0);
}
