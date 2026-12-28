// Triangles and the coats on them.

struct Coat {
    // From pixels of the tile to the units of a ramp or an image.
    across: vec3f,
    // What to do, see the constants.
    how: u32,
    down: vec3f,
    shift: u32,
    // Premultiplied color or coat opacity. A two-circle ramp keeps
    // the change of center in xy.
    @align(16) color: vec4f,
    // Where the tile's corner is in the texture, or a range of stops.
    from_corner: vec2i,
    // Where it is in the texture of the tone or the weight.
    tone_corner: vec2i,
}

const RAMP = 67u;
const TWO_CIRCLE = 64u;
const LIGHT = 128u;
const REFLECT = 32u;
const LINEAR = 0u;
const RADIAL = 1u;
const SWEEP = 2u;
const INVERTED = 4u;
const BRIGHTNESS = 8u;
const NEAREST = 1u;
const BICUBIC = 2u;
const REPEAT = 16u;
const TRANSPARENT = 32u;

struct Stop {
    color: vec4f,
    at: f32,
    // Coefficients of the two-circle ramp, stored with the first stop.
    start_radius: f32,
    change: f32,
    quadratic: f32,
}

@group(0) @binding(1) var<storage, read> coats: array<Coat>;
@group(0) @binding(2) var<storage, read> stops: array<Stop>;
@group(1) @binding(0) var pixels: texture_2d<f32>;
@group(1) @binding(1) var evenly: sampler;
@group(1) @binding(0) var sheet: texture_multisampled_2d<f32>;
@group(2) @binding(0) var tones: texture_2d<f32>;
@group(2) @binding(0) var weights: texture_multisampled_2d<f32>;

// Some ways to mix take two steps. This says which one is drawn, or none.
override step = 0u;

// The second step has to be nearer than the first one.
const NEARER = 1.0 / 8388608.0;

// Every sheet counts as this large when corners are placed on it, whatever size
// it has. So they land on exactly the same points every time.
const SIDE = 8192.0;

struct Corner {
    @builtin(position) at: vec4f,
    @location(0) @interpolate(flat) coat: u32,
    @location(1) @interpolate(flat) tile: u32,
}

// Some devices have no storage for this stage, so it can't read coats.
@vertex
fn cover(
    @location(0) at: vec2f,
    @location(1) coat: u32,
    @location(2) depth: f32,
    @builtin(instance_index) tile: u32,
) -> Corner {
    let on_sheet = at + vec2f(corner(turn.here, tile)) + turn.shifts[tile].xy;
    let nearer = max(depth - select(0.0, NEARER, step == 2u), 0.0);
    var out: Corner;
    let across = on_sheet * 2.0 / SIDE - 1.0;
    out.at = vec4f(across.x, -across.y, nearer, 1.0);
    out.coat = coat;
    out.tile = tile;
    return out;
}

// The pixel of the tile that is painted, before the shift is taken back.
fn painted(in: Corner) -> vec2f {
    return floor(in.at.xy) - vec2f(corner(turn.here, in.tile));
}

fn laid(color: vec4f) -> vec4f {
    if step == 1u {
        return vec4f(1.0 - color.a + color.rgb, color.a);
    }
    return color;
}

fn tone(coat: Coat, pixel: vec2f) -> f32 {
    let tone = textureLoad(tones, vec2i(pixel) + coat.tone_corner, 0).r;
    return select(tone, 1.0 - tone, (coat.how & INVERTED) != 0u);
}

fn coordinates(coat: Coat, pixel: vec2f) -> vec3f {
    let shift = vec2i(extractBits(i32(coat.shift), 0u, 16u), extractBits(i32(coat.shift), 16u, 16u));
    return vec3f(pixel - vec2f(shift) + 0.5, 1.0);
}

fn gradient(coat: Coat, pixel: vec2f) -> vec4f {
    let at = coordinates(coat, pixel);
    let q = vec2f(dot(coat.across, at), dot(coat.down, at));
    var t: f32;
    switch coat.how & RAMP {
        case LINEAR: { t = q.x; }
        case TWO_CIRCLE: {
            let d = coat.color.xy;
            let circles = stops[u32(coat.from_corner.x)];
            let r = circles.start_radius;
            let dr = circles.change;
            let a = circles.quadratic;
            let b = dot(q,d) + r * dr;
            let c = dot(q,q) - r * r;
            if a == 0.0 {
                if b == 0.0 {
                    t = select(1.0, 0.0, c <= 0.0);
                } else {
                    t = c / (2.0 * b);
                }
            } else {
                let disc = b * b - a * c;
                if disc < 0.0 && a > 0.0 { return vec4f(0.0); }
                let root = sign(a) * sqrt(max(0.0, disc));
                // Use the product of the roots to avoid cancellation near
                // the inside circle.
                t = select((b + root) / a, c / (b - root), b * root < 0.0);
                if r + dr * t < -1e-6 {
                    t = (b - root) / a;
                }
            }
            if r + dr * t < -1e-6 { return vec4f(0.0); }
            if abs(t - round(t)) < 1e-6 { t = round(t); }
        }
        case RADIAL: { t = length(q); }
        case SWEEP: {
            if q.y == 0.0 {
                t = select(0.0, 0.5, q.x < 0.0);
            } else {
                t = fract(atan2(q.y, q.x) / 6.283185307179586);
            }
        }
        default: { t = abs(q.x) + abs(q.y); }
    }
    if (coat.how & REPEAT) != 0u {
        t = fract(t);
    } else if (coat.how & REFLECT) != 0u {
        t = 1.0 - abs(fract(0.5 * t) * 2.0 - 1.0);
    }
    let first = u32(coat.from_corner.x);
    let count = u32(coat.from_corner.y);
    // The first stop that is farther along.
    var next = 0u;
    var end = count;
    for (var halving = 0u; halving < 32u && next < end; halving += 1u) {
        let middle = (next + end) / 2u;
        if stops[first + middle].at <= t {
            next = middle + 1u;
        } else {
            end = middle;
        }
    }
    let after = stops[first + min(next, count - 1u)];
    var color = after.color;
    if next > 0u && next < count {
        let last = stops[first + next - 1u];
        let weight = (t - last.at) / (after.at - last.at);
        color = mix(last.color, color, weight);
        if (coat.how & LIGHT) != 0u {
            let a = to_light(vec4f(last.color.rgb, 1.0));
            let b = to_light(vec4f(after.color.rgb, 1.0));
            color = vec4f(to_stored(mix(a, b, weight)).rgb, color.a);
        }
    }
    return vec4f(color.rgb * color.a, color.a) * coat.color.a;
}

// Address taps separately, including those straddling a tile boundary.
fn tap(how: u32, xy: vec2i, size: vec2i) -> vec4f {
    if (how & REPEAT) != 0u {
        return textureLoad(pixels, ((xy % size) + size) % size, 0);
    }
    let inside = clamp(xy, vec2i(0), size - 1);
    if (how & TRANSPARENT) != 0u && any(xy != inside) {
        return vec4f(0.0);
    }
    return textureLoad(pixels, inside, 0);
}

fn cubic(t: f32) -> vec4f {
    let v = vec2f(1.0 - t, t);
    let outer = v * v * (7.0 * v - 6.0);
    let inner = 1.0 + v * (9.0 + v * (27.0 - 21.0 * v));
    return vec4f(outer.x, inner, outer.y) / 18.0;
}

fn reconstructed(q: vec2f, how: u32) -> vec4f {
    let size = vec2i(textureDimensions(pixels));
    if (how & NEAREST) != 0u {
        return tap(how, vec2i(floor(q)), size);
    }
    if (how & (REPEAT | TRANSPARENT | BICUBIC)) == 0u {
        return textureSampleLevel(pixels, evenly, q / vec2f(size), 0.0);
    }
    let p = vec2i(floor(q - 0.5));
    let f = fract(q - 0.5);
    if (how & BICUBIC) == 0u {
        let a = mix(tap(how, p, size), tap(how, p + vec2i(1, 0), size), f.x);
        let b = mix(tap(how, p + vec2i(0, 1), size), tap(how, p + 1, size), f.x);
        return mix(a, b, f.y);
    }
    let wx = cubic(f.x);
    let wy = cubic(f.y);
    var sum = vec4f(0.0);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            sum += tap(how, p + vec2i(x, y) - 1, size) * (wx[x] * wy[y]);
        }
    }
    return clamp(sum, vec4f(0.0), vec4f(1.0));
}

fn image(coat: Coat, pixel: vec2f) -> vec4f {
    let at = coordinates(coat, pixel);
    let q = vec2f(dot(coat.across, at), dot(coat.down, at));
    return reconstructed(q, coat.how) * coat.color.a;
}

fn still(coat: Coat, pixel: vec2f) -> vec4f {
    return textureLoad(pixels, vec2i(pixel) + coat.from_corner, 0) * coat.color.a;
}

// The same sample of the same pass on another sheet.
fn there(tiles: Tiles, in: Corner, from_corner: vec2i) -> vec2i {
    return vec2i(corner(tiles, in.tile)) + vec2i(painted(in)) + from_corner;
}

// How much of a group shows, by the image that says so.
fn weight(coat: Coat, color: vec4f) -> f32 {
    var weight = color.a;
    if (coat.how & BRIGHTNESS) != 0u {
        var rgb = color.rgb;
        if (coat.how & LIGHT) != 0u {
            rgb = to_light(color).rgb;
        }
        weight = dot(rgb, vec3f(0.2126, 0.7152, 0.0722));
    }
    if (coat.how & INVERTED) != 0u {
        weight = 1.0 - weight;
    }
    return weight * coat.color.a;
}

@fragment
fn nothing() {}

// All samples of a pixel that no line splits look the same, so only the first
// one of the first pass is painted. The samples here count for this pixel or for
// those before it. The corner between them is read, where all four show.
@fragment
fn spare(in: Corner) -> @builtin(sample_mask) u32 {
    let at = painted(in) + vec2f(coats[in.coat].from_corner);
    let split = textureSampleLevel(pixels, evenly, at / vec2f(textureDimensions(pixels)), 0.0).r;
    if split > 0.0 {
        discard;
    }
    return select(0xfu, 0xeu, turn.first == 1u && in.tile == 0u);
}

@fragment
fn plain(in: Corner) -> @location(0) vec4f {
    return laid(coats[in.coat].color);
}

@fragment
fn plain_toned(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let pixel = painted(in) + before(in.tile, sample);
    let coat = coats[in.coat];
    return laid(coat.color * tone(coat, pixel));
}

@fragment
fn with_gradient(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let pixel = painted(in) + before(in.tile, sample);
    return laid(gradient(coats[in.coat], pixel));
}

@fragment
fn with_gradient_toned(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let pixel = painted(in) + before(in.tile, sample);
    let coat = coats[in.coat];
    return laid(gradient(coat, pixel) * tone(coat, pixel));
}

@fragment
fn with_pixels(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let pixel = painted(in) + before(in.tile, sample);
    return laid(image(coats[in.coat], pixel));
}

@fragment
fn with_pixels_toned(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let pixel = painted(in) + before(in.tile, sample);
    let coat = coats[in.coat];
    return laid(image(coat, pixel) * tone(coat, pixel));
}

@fragment
fn with_still(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let pixel = painted(in) + before(in.tile, sample);
    return laid(still(coats[in.coat], pixel));
}

@fragment
fn with_still_toned(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let pixel = painted(in) + before(in.tile, sample);
    let coat = coats[in.coat];
    return laid(still(coat, pixel) * tone(coat, pixel));
}

@fragment
fn with_image(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let coat = coats[in.coat];
    let color = textureLoad(sheet, there(turn.shown, in, coat.from_corner), sample);
    return laid(color * coat.color.a);
}

@fragment
fn with_blend(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let coat = coats[in.coat];
    let src = textureLoad(sheet, there(turn.shown, in, coat.from_corner), sample);
    let dst = textureLoad(weights, there(turn.below, in, coat.tone_corner), sample);
    return blend_colors(coat.how, src * coat.color.a, dst, false, true);
}

@fragment
fn with_weight(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let coat = coats[in.coat];
    let color = textureLoad(weights, there(turn.shown, in, coat.tone_corner), sample);
    return vec4f(0.0, 0.0, 0.0, weight(coat, color));
}

// What is below this image, sample by sample.
fn below(in: Corner, sample: u32) -> vec4f {
    return textureLoad(sheet, there(turn.below, in, coats[in.coat].from_corner), sample);
}

@fragment
fn with_below(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    return below(in, sample);
}

// What a weight leaves of what is below. Then a pixel that is the same on both
// stays exactly what it is.
fn rest(below: vec4f, weight: f32) -> vec4f {
    // A little less, because half a step of alpha would be rounded up twice.
    let rest = (1.0 - weight) * (1.0 - 1.0 / 4096.0);
    if step == 1u {
        return vec4f(below.rgb * rest, rest);
    }
    return vec4f(0.0, 0.0, 0.0, rest * (1.0 - below.a));
}

@fragment
fn with_rest(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    return rest(below(in, sample), coats[in.coat].color.a);
}

@fragment
fn with_rest_weighed(in: Corner, @builtin(sample_index) sample: u32) -> @location(0) vec4f {
    let coat = coats[in.coat];
    let color = textureLoad(weights, there(turn.shown, in, coat.tone_corner), sample);
    return rest(below(in, sample), weight(coat, color));
}
