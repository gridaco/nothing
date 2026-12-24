// Planes that stand in space, seen through a lens.

struct Copy {
    blocks: Blocks,
    // The pixel of an image where the first one of the block begins. It can lie
    // beside the image.
    first: vec2i,
    size: vec2i,
    // So many of its pixels become one, across and down.
    @size(80) side: i32,
}

@group(0) @binding(0) var<storage, read> copies: array<Copy>;

// The pixels of an image that become one, up to the last ones.
struct Few {
    first: vec2i,
    end: vec2i,
}

fn few(work: Work, copy: Copy) -> Few {
    let first = copy.first + pixel(work, copy.blocks) * copy.side;
    return Few(max(first, vec2i()), min(first + copy.side, copy.size));
}

// Lay an image beside others.
@fragment
fn lay(work: Work) -> @location(0) vec4f {
    let copy = copies[work.number];
    let at = copy.first + pixel(work, copy.blocks);
    if any(at < vec2i()) || any(at >= copy.size) {
        return vec4f();
    }
    return textureLoad(source, copy.blocks.first + at, 0);
}

// Lay it there with fewer pixels, as light.
@fragment
fn lay_light(work: Work) -> @location(0) vec4f {
    let copy = copies[work.number];
    let few = few(work, copy);
    var sum = vec4f();
    for (var y = few.first.y; y < few.end.y; y++) {
        for (var x = few.first.x; x < few.end.x; x++) {
            sum += to_light(textureLoad(source, copy.blocks.first + vec2i(x, y), 0));
        }
    }
    return sum / f32(copy.side * copy.side);
}

// Lay the squares of its alpha there. Where something dense stands next to
// nothing, their average is larger than the square of the average alpha.
@fragment
fn lay_squares(work: Work) -> @location(0) vec4f {
    let copy = copies[work.number];
    let few = few(work, copy);
    var sum = 0.0;
    for (var y = few.first.y; y < few.end.y; y++) {
        for (var x = few.first.x; x < few.end.x; x++) {
            let alpha = textureLoad(source, copy.blocks.first + vec2i(x, y), 0).a;
            sum += alpha * alpha;
        }
    }
    return vec4f(0.0, 0.0, 0.0, sum / f32(copy.side * copy.side));
}

// Four pixels become one.
@fragment
fn halve(work: Work) -> @location(0) vec4f {
    let first = vec2i(work.at.xy) * 2;
    var sum = vec4f();
    for (var number = 0; number < 4; number++) {
        sum += textureLoad(source, first + vec2i(number & 1, number >> 1u), 0);
    }
    return sum / 4.0;
}

struct Lens {
    blocks: Blocks,
    // From pixels of the block to how far aside a ray through the middle of the
    // lens is, one unit ahead.
    aside: mat3x2f,
    // See `Width` in `part.rs`.
    pixel: f32,
    opening: f32,
    // Of the scene, multiplied by its alpha.
    background: vec4f,
    // One divided by how far ahead all rays of a point meet.
    focus: f32,
    near: f32,
    far: f32,
    // Whether the rays are averaged as light, and the smaller copies hold it.
    light: u32,
    // Where the numbers of the rays start, and how many of them there are.
    first_ray: u32,
    rays: u32,
    // Where those of the tiles start, and how many are next to each other.
    first_tile: u32,
    tiles: u32,
    // How far from each image the squares of its alpha are. Only light needs
    // them.
    squares: vec2f,
    // How many smaller copies there are.
    copies: f32,
    // From the middle of the opening to its edge.
    radius: f32,
}

@group(0) @binding(0) var<storage, read> lenses: array<Lens>;
// For each ray where it crosses the pixel, and where it passes the opening.
//
// For each plane where the lens is in its units and how far ahead its nearest
// point is; which way the picture's right side goes there, and where its first
// part is; the same for the lower side, and how many parts follow that one; and
// the way straight ahead.
//
// For each part of a plane the way from there to the pixels of the album, as
// two rows, with the upper left corner of its image; then the other corner, how
// many pixels a square of the plane has with sides of one unit, and whether its
// pixels lie beside those of the picture (1) or beneath them (0).
//
// For each tile, a box of pixels, where the list of the planes starts and ends
// on which its rays can meet something. Each entry has two rows: which plane it
// is, how far ahead that starts and ends, and how much farther away it counts
// because it lies on others; and what `how_far` needs to know. The list is sorted
// by where they start.
@group(0) @binding(1) var<storage, read> numbers: array<vec4f>;

struct Ray {
    // Where it passes the opening, from its middle.
    through: vec2f,
    // How far aside it is one unit ahead where it crosses its pixel. There
    // edges are told apart.
    edge: vec2f,
    // The same for the middle of the pixel, and where the ray crosses it from
    // there, in pixels.
    middle: vec2f,
    spot: vec2f,
}

// Where a ray starts, in the units of a plane: along its right and its lower
// side, and away from it.
fn start(plane: u32, through: vec2f) -> vec3f {
    let across = numbers[plane + 1u].xyz;
    let down = numbers[plane + 2u].xyz;
    return numbers[plane].xyz + across * through.x + down * through.y;
}

// Where it goes there with each unit ahead.
fn way(plane: u32, aside: vec2f) -> vec3f {
    let across = numbers[plane + 1u].xyz;
    let down = numbers[plane + 2u].xyz;
    return across * aside.x + down * aside.y + numbers[plane + 3u].xyz;
}

// How far ahead it meets the plane. `away` tells how far from there the lens is,
// and how much farther a ray gets with each unit across, down and ahead.
fn how_far(away: vec4f, ray: Ray) -> f32 {
    let start = away.x + away.y * ray.through.x + away.z * ray.through.y;
    return -start / (away.y * ray.edge.x + away.z * ray.edge.y + away.w);
}

// Where it meets the plane, in pixels of the album around the image of a part.
fn meets(plane: u32, part: u32, start: vec3f, aside: vec2f) -> vec2f {
    let way = way(plane, aside);
    let there = vec3f(start.xy - way.xy * (start.z / way.z), 1.0);
    return vec2f(dot(numbers[part].xyz, there), dot(numbers[part + 1u].xyz, there));
}

// What the image of a part shows at a place of the album. Beside the image
// there is nothing, even where another one lies. `aside` is the way to a copy
// that stands elsewhere.
fn shown(part: u32, at: vec2f, level: f32, aside: vec2f) -> vec4f {
    let min = vec2f(numbers[part].w, numbers[part + 1u].w);
    let max = numbers[part + 2u].xy;
    let around = exp2(level);
    if any(at < min - around) || any(at > max + around) {
        return vec4f();
    }
    let place = (at + aside) / vec2f(textureDimensions(source));
    return textureSampleLevel(source, evenly, place, level);
}

// How far out of focus a plane is where a pixel shows it, at most: 0 if all of
// that is sharp, and 1 if the opening spreads a point by a quarter of a pixel
// to each side or more.
fn unsharp(lens: Lens, plane: u32, start: vec3f, middle: vec2f) -> f32 {
    // One divided by how far ahead the plane is changes evenly from one side of
    // the pixel to the other, and with it how far a point is spread.
    let slope = vec2f(numbers[plane + 1u].z, numbers[plane + 2u].z) * lens.aside;
    let half = (abs(slope.x) + abs(slope.y)) / 2.0;
    let off = abs(way(plane, middle).z + start.z * lens.focus);
    let spread = lens.opening * (off + half) / (lens.pixel * abs(start.z));
    return saturate(2.0 * spread * spread);
}

// What a ray meets.
struct Met {
    // As it is stored.
    color: vec4f,
    // 1 if parts of it are dense and the others empty, and 0 if it is as
    // see-through everywhere.
    uneven: f32,
}

// Read a part of a plane where a ray meets it.
fn met(lens: Lens, plane: u32, ray: Ray, ahead: f32) -> Met {
    // Each part goes on until things look half as large on it, which takes two
    // of them.
    let nearest = numbers[plane].w;
    let first = u32(numbers[plane + 1u].w);
    let last = numbers[plane + 2u].w;
    let part = first + 3u * u32(clamp(floor(2.0 * log2(ahead / nearest)), 0.0, last));
    let more = numbers[part + 2u];
    let start = start(plane, ray.through);

    // How many rays it takes to read all that lies beneath a pixel, and all
    // that the opening shows next to that. The nearer to the plane a ray starts,
    // the more of it lies there. But if the plane goes through the opening, none
    // counts as nearer than the others are on average. It would read so much at
    // once that it took in the nothing beside it.
    let pixel = ahead * lens.pixel;
    let blur = lens.opening * (1.0 - ahead * lens.focus);
    let reach = lens.radius * length(vec2f(numbers[plane + 1u].z, numbers[plane + 2u].z));
    let away = max(abs(start.z), reach / 2.0);
    let reads = vec2f(pixel * pixel, blur * blur) * ahead * more.z / away;

    // One may be enough, but only in the middle.
    let spread = more.w * sqrt(saturate(1.0 - 1.0 / reads.x));
    let at = meets(plane, part, start, mix(ray.middle, ray.edge, spread));

    // If there are too few rays, each has to read more.
    let level = clamp(log2((reads.x + reads.y) / f32(lens.rays)) / 2.0, 0.0, lens.copies);
    let here = vec2f();
    if lens.light == 0u {
        return Met(shown(part, at, level, here), 0.0);
    }
    let blurred = unsharp(lens, plane, start, ray.middle);
    let lower = floor(level);
    var color = shown(part, at, lower, here);
    if lower == 0.0 {
        if spread > 0.0 && blurred < 1.0 {
            // In focus all rays of a point meet the same spot, and what lies next
            // to it belongs to other points of the pixel. Those mix as they are
            // stored. So a ray reads three more of them, each a quarter turn
            // farther, and what is in focus looks as if the lens weren't open.
            let spot = ray.spot * spread;
            let one = lens.aside * vec3f(spot, 0.0);
            let two = lens.aside * vec3f(-spot.y, spot.x, 0.0);
            let four = color
                + shown(part, meets(plane, part, start, ray.middle + two), 0.0, here)
                + shown(part, meets(plane, part, start, ray.middle - one), 0.0, here)
                + shown(part, meets(plane, part, start, ray.middle - two), 0.0, here);
            color = mix(four / 4.0, color, blurred);
        }
        color = to_light(color);
    }
    if level > lower {
        color = mix(color, shown(part, at, lower + 1.0, here), level - lower);
    }
    let rest = color.a * (1.0 - color.a);
    if rest < 0.0001 {
        return Met(to_stored(color), 0.0);
    }
    let squares = shown(part, at, level, lens.squares).a;
    let uneven = saturate((squares - color.a * color.a) / rest);
    return Met(to_stored(color), uneven * blurred);
}

const ENDLESS: f32 = 3e38;

// How often all rays of a pixel together can glance at planes. To read one takes
// as long as some glances.
const GLANCES: u32 = 32768u;
const READ: u32 = 8u;

// The next planes that a ray meets, the nearest first.
struct Next {
    // How far ahead each of them counts to be, `ENDLESS` if there is none.
    ahead: vec4f,
    // Where they stand in the list.
    entries: vec4u,
}

// Look for the four that follow after the last one, or after a distance. A ray
// is through with those in the list that stand before `first`.
fn next(
    lens: Lens,
    ray: Ray,
    first: ptr<function, u32>,
    last: u32,
    before: f32,
    glances: ptr<function, u32>,
) -> Next {
    var next = Next(vec4f(ENDLESS), vec4u());
    let end = min(last, *first + *glances * 2u);
    var spent = 0u;
    for (var number = *first; number < end; number += 2u) {
        spent++;
        let entry = numbers[number];
        if entry.y >= next.ahead.w {
            // This one is farther away, and so are all that follow.
            break;
        }
        if entry.z <= before {
            *first += select(0u, 2u, number == *first);
            continue;
        }
        let there = how_far(numbers[number + 1u], ray);
        let ahead = there * (1.0 - entry.w);
        let stands = ahead >= entry.y && ahead <= entry.z;
        let shows = stands && there >= lens.near && there <= lens.far;
        if shows && ahead > before && ahead < next.ahead.w {
            // All that are farther away move on by one.
            let moves = vec4f(ahead) < next.ahead;
            let follows = vec4<bool>(false, vec3f(ahead) < next.ahead.xyz);
            let distances = select(vec4f(ahead), next.ahead.xxyz, follows);
            let entries = select(vec4u(number), next.entries.xxyz, follows);
            next.ahead = select(next.ahead, distances, moves);
            next.entries = select(next.entries, entries, moves);
        }
    }
    *glances -= min(*glances, spent);
    return next;
}

// What a ray shows, and all that it stands for. Planes cover each other in the
// order in which it meets them. For an open lens this is light.
//
// `glances` are those that all rays of the pixel have left. Without any, a ray
// ends before it has met everything.
fn followed(lens: Lens, list: vec2u, ray: Ray, glances: ptr<function, u32>) -> vec4f {
    // Some of what it stands for ends at something dense. The rest goes on, and
    // what that has met so far mixes as it is stored.
    var ended = vec4f();
    var left = 1.0;
    var sum = vec4f();
    var first = list.x;
    var before = 0.0;
    var is_done = false;
    for (var step = list.x; step < list.y && !is_done; step += 8u) {
        let next = next(lens, ray, &first, list.y, before, glances);
        for (var which = 0; which < 4 && !is_done; which++) {
            if next.ahead[which] == ENDLESS || *glances == 0u {
                is_done = true;
                break;
            }
            *glances -= min(*glances, READ);
            let entry = next.entries[which];
            let ahead = how_far(numbers[entry + 1u], ray);
            let met = met(lens, u32(numbers[entry].x), ray, ahead);
            let clear = 1.0 - sum.a;
            var after = sum + met.color * clear;
            let ends = met.color.a * met.uneven;
            if ends > 0.0 {
                let dense = vec4f(met.color.rgb / met.color.a, 1.0);
                ended += to_light(sum + dense * clear) * left * ends;
                left *= 1.0 - ends;
                after = mix(after, sum, (met.uneven - ends) / (1.0 - ends));
            }
            sum = after;
            is_done = sum.a > 0.999 || left < 0.001;
        }
        before = next.ahead.w;
    }
    sum += lens.background * (1.0 - sum.a);
    if lens.light == 0u {
        return sum;
    }
    return ended + to_light(sum) * left;
}

// The sides of a tile, in pixels.
const TILE: u32 = 64u;

// What all rays of a pixel show together.
fn seen(lens: Lens, pixel: vec2i) -> vec4f {
    let tile = vec2u(pixel) / TILE;
    let list = vec2u(numbers[lens.first_tile + tile.y * lens.tiles + tile.x].xy);
    if list.x == list.y {
        return lens.background;
    }
    let corner = vec2f(pixel);
    let middle = lens.aside * vec3f(corner + 0.5, 1.0);
    var glances = GLANCES;
    var sum = vec4f();
    var count = 0u;
    while count < lens.rays {
        let number = numbers[lens.first_ray + count];
        let edge = lens.aside * vec3f(corner + number.xy, 1.0);
        let through = number.zw;
        let bend = through * lens.focus;
        let ray = Ray(through, edge - bend, middle - bend, number.xy - 0.5);
        let color = followed(lens, list, ray, &glances);
        if glances == 0u && count > 0u {
            // This one didn't come to its end, but others did.
            break;
        }
        sum += color;
        count++;
    }
    sum /= f32(count);
    if lens.light != 0u {
        return to_stored(sum);
    }
    return sum;
}

@fragment
fn follow(work: Work) -> @location(0) vec4f {
    let lens = lenses[work.number];
    var color = vec4f();
    if is_due(work, lens.blocks) {
        color = seen(lens, pixel(work, lens.blocks));
    } else {
        discard;
    }
    return color;
}
