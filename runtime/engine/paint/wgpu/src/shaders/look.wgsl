// Asks an author's function for the color of each pixel.
//
// It is asked for several points of a pixel, so that an edge which it draws
// comes out smooth. What it gets and what it gives is light, but the points are
// averaged as they are stored, like everything else that a picture shows. So
// what it leaves as it is stays the same.

struct Look {
    blocks: Blocks,
    // From pixels of the block to the units of the points, and from a way in
    // those units to pixels.
    units: mat3x2f,
    pixels: mat2x2f,
    // The box that is painted, in those units. For a camera, that is the frame.
    low: vec2f,
    high: vec2f,
    // The pixel of the fine image that the first one shows.
    first: vec2i,
    // Where its numbers start: four rows about the input, and one for each
    // control.
    rows: u32,
    // So many points of a pixel are asked for at most. The way from one pair of
    // them to the next has so many parts of that. If the first few show almost
    // the same, they are enough.
    points: u32,
    step: vec2u,
    few: u32,
    stores: u32,
    // Whether the edge of the input goes on past it.
    @size(8) goes_on: u32,
}

@group(0) @binding(0) var<storage, read> looks: array<Look>;
// The sizes of the fine image and of the coarse one, if there is one.
//
// From pixels of the fine one to those of the coarse one: a scale and an offset.
//
// For the left, the upper, the right and the lower side of the fine one,
// whether the input goes on there and only the coarse one has that.
//
// The box around the input, in the units of the points: its left and its upper
// edge, how wide it is and how high.
@group(0) @binding(1) var<storage, read> numbers: array<vec4f>;
// For each work, the first pixel without a color, see `give_up`.
@group(3) @binding(0) var<storage, read_write> unfinished: array<atomic<u32>>;

var<private> about: Look;
// The pixel on the fine image, and how much of it lies in the box.
var<private> spot: vec2i;
var<private> part: f32;
// The point that the function is asked for. It lies so far from the middle of
// the pixel.
var<private> point: vec2f;
var<private> off: vec2f;

// How much the pixel can still take. Every function of the author's counts that
// down, see `stop.rs`.
var<private> left: u32;

// How often the function has read the input for this point, and where it did
// that for the middle of the pixel. That lies so far from there.
var<private> reads: u32;
var<private> middles: array<vec2f, 64>;

// Numbers are rounded, so what should be the middle of a pixel can lie so far
// beside it. Beside a bright pixel, a dark one would show even that.
const NEAR: f32 = 1.0 / 256.0;

// What a block of an image shows at a place, also between the middles of its
// pixels. Past its edges there is nothing, or its outermost colors go on.
fn shown(image: texture_2d<f32>, block: vec2i, size: vec2f, at: vec2f) -> vec4f {
    let before = floor(at - 0.5);
    let past = (at - 0.5 - before - NEAR) / (1.0 - 2.0 * NEAR);
    let place = before + saturate(past) + 0.5;
    // Other blocks lie beside this one. So this never goes past the middle of an
    // outermost pixel.
    let nearest = vec2f(block) + clamp(place, vec2f(0.5), size - 0.5);
    let all = vec2f(textureDimensions(image));
    let color = textureSampleLevel(image, evenly, nearest / all, 0.0);
    if about.goes_on != 0u {
        return color;
    }
    // It shows less and less of that pixel.
    let share = saturate(min(place, size - place) + 0.5);
    return color * share.x * share.y;
}

// Where the fine image ends before the input does, it turns into the coarse one
// over so many pixels. Two more are there to read between.
const FADE: f32 = 8.0;

// How much the fine image counts at a place on it.
fn fineness(at: vec2f) -> f32 {
    let room = vec4f(at, numbers[about.rows].xy - at);
    let shares = clamp((room - 2.0) / FADE, vec4f(), vec4f(1.0));
    let ends = numbers[about.rows + 2u] != vec4f();
    let counts = select(vec4f(1.0), shares, ends);
    return min(min(counts.x, counts.y), min(counts.z, counts.w));
}

// The input so far from the middle of the pixel.
fn input(by: vec2f) -> vec4f {
    let at = vec2f(spot) + 0.5 + by;
    let share = fineness(at);
    var fine = vec4f();
    if share > 0.0 {
        fine = shown(source, about.blocks.first, numbers[about.rows].xy, at);
    }
    if share == 1.0 {
        return fine;
    }
    // Each of the three places that `beside` reads is one more now.
    left -= min(left, READ / 3u);
    let way = numbers[about.rows + 1u];
    let size = numbers[about.rows].zw;
    let coarse = shown(second, about.blocks.second, size, at * way.xy + way.zw);
    return mix(coarse, fine, share);
}

fn squared(number: vec4f) -> vec4f {
    let above = max(number, vec4f());
    return above * above;
}

// How much of a pixel lies in the box, if its middle is at this point.
fn inside(at: vec2f) -> f32 {
    // So far lies the middle past the edges of the box, along each axis of the
    // units. Two sides of the pixel go along that axis for `one`, and two for
    // `other`.
    let by = vec4f(at - about.low, at - about.high);
    let one = abs(about.units[0]).xyxy;
    let other = abs(about.units[1]).xyxy;
    let long = max(one, other);
    let short = min(one, other);
    let outer = (long + short) / 2.0;
    let inner = (long - short) / 2.0;
    let to = min(by, outer);
    let sum = squared(to + outer) - squared(to + inner) - squared(to - inner);
    let turned = select(sum / (2.0 * long * short), vec4f(1.0), by >= outer);
    // If one of them goes nowhere, the other cuts the pixel straight.
    let straight = saturate(by / long + 0.5);
    let past = select(turned, straight, short < long / 1024.0);
    return (past.x - past.z) * (past.y - past.w);
}

// The same as `input`. Where the box cuts pixels into parts, each has the color
// of the part inside all over, because what is painted there is cut again.
fn uncut(by: vec2f) -> vec4f {
    let color = input(by);
    if part == 1.0 {
        return color;
    }
    let at = about.units * vec3f(vec2f(spot - about.first) + 0.5 + by, 1.0);
    return color / max(max(inside(at), part), color.a);
}

// The smaller one of two changes, or none if they go different ways.
fn smaller(one: vec4f, other: vec4f) -> vec4f {
    let less = select(other, one, abs(one) < abs(other));
    return select(vec4f(), less, one * other > vec4f());
}

// The color at the end of a way that starts at a place.
//
// The same way to the other side it changes by as much, as it is stored. So the
// average of both is the color of that place. And neither goes past what the
// input shows there. Along the edge of something dark that would be a color
// which is nowhere in it, and a function that looks for bright ones would draw a
// line.
fn beside(by: vec2f, way: vec2f) -> vec4f {
    let light = uncut(by);
    if all(way == vec2f()) {
        return light;
    }
    let there = uncut(by + way);
    let across = uncut(by - way);
    if all((there == light) & (across == light)) {
        return light;
    }
    let stored = to_stored(light);
    let change = smaller(to_stored(there) - stored, stored - to_stored(across));
    // Both are colors, so none is brighter than its alpha.
    let rest = max(stored.a - stored.rgb, vec3f());
    let low = max(-stored.rgb, change.a - rest);
    let high = min(stored.rgb, change.a + rest);
    return to_light(stored + vec4f(clamp(change.rgb, low, high), change.a));
}

// What an author's `source` stands for: the color of the input at a point.
//
// The average over a pixel should be what lies at its middle, and not a blur of
// it. So this looks where the same call has looked for the middle, and goes on
// from there the way that is left. If that is longer than the way to the point,
// the input gets smaller. Then the points of a pixel have to see different parts
// of it, and only so much is left as they lie apart.
fn nearby(q: vec2f) -> vec4f {
    left -= min(left, READ);
    if left == 0u || any(is_unknown(vec4f(q, q))) {
        return vec4f();
    }
    var to = q;
    if about.goes_on != 0u {
        to = clamp(q, about.low, about.high);
    }
    // It can be endlessly far away. Nothing is there, but such numbers can't be
    // multiplied, and one that isn't whole has no pixel.
    let away = clamp(to - point, vec2f(-1e18), vec2f(1e18));
    let by = clamp(off + about.pixels * away, vec2f(-2e7), vec2f(2e7));
    var way = off;
    if reads < 64u {
        if all(off == vec2f()) {
            middles[reads] = by;
        }
        way = by - middles[reads];
    }
    reads++;
    // Numbers round, so a bit more is still the same.
    let apart = length(off);
    let far = length(way);
    if far > apart * 1.03125 {
        way *= apart / far;
    }
    return beside(by - way, way);
}

// What an author's `bounds` stands for: the box around the input.
fn around() -> vec4f {
    return numbers[about.rows + 3u];
}

// Which of them aren't numbers. A device can take for granted that all are, so
// this looks at how they are written.
fn is_unknown(some: vec4f) -> vec4<bool> {
    return (bitcast<vec4u>(some) & vec4u(0x7fffffffu)) > vec4u(0x7f800000u);
}

// A color, whatever the function gives.
fn valid(color: vec4f) -> vec4f {
    let known = select(color, vec4f(), is_unknown(color));
    let alpha = clamp(known.a, 0.0, 1.0);
    return vec4f(clamp(known.rgb, vec3f(), vec3f(alpha)), alpha);
}

// Where the points of a pixel lie: the middle first, and then two at a time that
// lie on opposite sides of it. No two share a row or a column.
fn spread(number: u32) -> vec2f {
    let pair = vec2f(about.step * ((number + 1u) / 2u));
    let way = fract(pair / f32(about.points) + 0.5) - 0.5;
    return select(-way, way, number % 2u == 1u);
}

// The corners of a pixel, or almost.
const CORNERS = array(vec2f(0.49), vec2f(-0.49), vec2f(0.49, -0.49), vec2f(-0.49, 0.49));

// Nobody sees an edge between two colors that are so close to each other.
const SAME: f32 = 1.0 / 32.0;

// The point of the function there. In a pixel that the box cuts into parts, all
// of them lie in the part inside.
fn point_at(by: vec2f) -> vec2f {
    let middle = about.units * vec3f(vec2f(spot - about.first) + 0.5, 1.0);
    let at = middle + mat2x2f(about.units[0], about.units[1]) * by;
    let half = (abs(about.units[0]) + abs(about.units[1])) / 2.0;
    let low = clamp(middle - half, about.low, about.high);
    let high = clamp(middle + half, about.low, about.high);
    let squeezed = low + (high - low) * ((at - middle) / (2.0 * half) + 0.5);
    let is_whole = (middle - half >= about.low) & (middle + half <= about.high);
    return select(squeezed, at, is_whole);
}

// Write down that the function took too long for all of a pixel. The first pixel
// that says so gives the largest number, and zero stands for none.
fn give_up(work: Work) {
    let at = vec2u(pixel(work, about.blocks));
    atomicMax(&unfinished[work.number], ~((at.y << 16u) | at.x));
}

// The average of all points, as it is stored.
fn average(work: Work) -> vec4f {
    var sum = vec4f();
    var low = vec4f(1.0);
    var high = vec4f();
    var count = 0u;
    var corners = 0u;
    while count < about.points {
        // No straight edge goes through a pixel without cutting off a corner. So
        // if the corners show the same as the first few points, that is all.
        let is_even = count == about.few && all(high - low <= vec4f(SAME));
        if is_even && corners == 4u {
            break;
        }
        if is_even {
            off = CORNERS[corners];
            corners++;
        } else {
            off = spread(count);
        }
        point = point_at(off);
        reads = 0u;
        begin();
        let color = to_stored(valid(asked(point, beside(vec2f(), off))));
        // What isn't finished doesn't count.
        if left == 0u {
            break;
        }
        low = min(low, color);
        high = max(high, color);
        if !is_even {
            sum += color;
            count++;
        }
    }
    if count == 0u {
        give_up(work);
    }
    return sum / f32(max(count, 1u));
}

@fragment
fn look(work: Work) -> @location(0) vec4f {
    about = looks[work.number];
    if !is_due(work, about.blocks) {
        discard;
        return vec4f();
    }
    spot = pixel(work, about.blocks) + about.first;
    part = 1.0;
    if about.goes_on == 0u {
        let at = about.units * vec3f(middle(work, about.blocks), 1.0);
        // What is there has been rounded, so it can be a bit more.
        part = max(inside(at), input(vec2f()).a);
        if part <= 0.0 {
            return vec4f();
        }
    }
    let color = average(work) * part;
    if about.stores != 0u {
        return color;
    }
    return to_light(color);
}

// The author's variables get their first values. See `link.rs`, which also has
// what else this file names and doesn't have: `asked` hands a point and its
// color to the author's `effect`, with the controls, and `READ` is what one read
// of the input takes. `source` is a texture here, see `works.wgsl`. The author's
// is `nearby`.
fn begin() {}
