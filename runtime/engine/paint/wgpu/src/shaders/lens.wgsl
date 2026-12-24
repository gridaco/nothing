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
    @size(8) copies: f32,
}

@group(0) @binding(0) var<storage, read> lenses: array<Lens>;
// For each ray where it crosses the pixel, and where it passes the opening.
//
// For each plane where the lens is in its units and how far ahead its nearest
// point is; which way the picture's right side goes there, and where its first
// part is; the same for the lower side, and how many parts follow that one; and
// the way straight ahead, and how much farther away it counts because it lies
// on others.
//
// For each part of a plane the way from there to the pixels of the album, as
// two rows, with the upper left corner of its image; then the other corner, how
// many pixels a square of the plane has with sides of one unit, and whether its
// pixels lie beside those of the picture (1) or beneath them (0).
//
// For each tile, a box of pixels, where the list of the planes starts and ends
// on which its rays can meet something. Each entry tells which plane it is, and
// how far ahead that starts and ends. The list is sorted by where it starts.
@group(0) @binding(1) var<storage, read> numbers: array<vec4f>;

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

// What a ray meets.
struct Met {
    // As it is stored.
    color: vec4f,
    // 1 if parts of it are dense and the others empty, and 0 if it is as
    // see-through everywhere.
    uneven: f32,
}

// Read a part of a plane where a ray meets it. One ray goes to where edges are
// told apart, and the other one to the middle of the pixel.
fn met(lens: Lens, plane: u32, edge: vec2f, middle: vec2f, through: vec2f, ahead: f32) -> Met {
    // Each part goes on until things look half as large on it, which takes two
    // of them.
    let nearest = numbers[plane].w;
    let first = u32(numbers[plane + 1u].w);
    let last = numbers[plane + 2u].w;
    let part = first + 3u * u32(clamp(floor(2.0 * log2(ahead / nearest)), 0.0, last));
    let across = numbers[part];
    let down = numbers[part + 1u];
    let more = numbers[part + 2u];
    let start = start(plane, through);

    // How many rays it takes to read all that lies beneath a pixel, and all
    // that the opening shows next to that. The nearer a ray passes along the
    // plane, the more of it lies there.
    let pixel = ahead * lens.pixel;
    let blur = lens.opening * (1.0 - ahead * lens.focus);
    let reads = vec2f(pixel * pixel, blur * blur) * ahead * more.z / abs(start.z);

    // One may be enough, but only in the middle.
    let spread = more.w * sqrt(saturate(1.0 - 1.0 / reads.x));
    let way = way(plane, mix(middle, edge, spread));
    let meets = vec3f(start.xy - way.xy * (start.z / way.z), 1.0);
    let at = vec2f(dot(across.xyz, meets), dot(down.xyz, meets));

    // If there are too few rays, each has to read more.
    let level = clamp(log2((reads.x + reads.y) / f32(lens.rays)) / 2.0, 0.0, lens.copies);
    let around = exp2(level);
    if any(at < vec2f(across.w, down.w) - around) || any(at > more.xy + around) {
        return Met();
    }
    let place = at / vec2f(textureDimensions(source));
    if lens.light == 0u {
        return Met(textureSampleLevel(source, evenly, place, level), 0.0);
    }
    // Between the pixels of the image itself stored colors mix. So what is in
    // focus looks as if the lens weren't open.
    let lower = floor(level);
    var color = textureSampleLevel(source, evenly, place, lower);
    if lower == 0.0 {
        color = to_light(color);
    }
    if level > lower {
        color = mix(color, textureSampleLevel(source, evenly, place, lower + 1.0), level - lower);
    }
    let rest = color.a * (1.0 - color.a);
    if rest < 0.0001 {
        return Met(to_stored(color), 0.0);
    }
    let aside = lens.squares / vec2f(textureDimensions(source));
    let squares = textureSampleLevel(source, evenly, place + aside, level).a;
    return Met(to_stored(color), saturate((squares - color.a * color.a) / rest));
}

const ENDLESS: f32 = 3e38;

// How often a ray can glance at a plane, on the average of a pixel. To read one
// takes as long as some glances.
const GLANCES: u32 = 4096u;
const READ: u32 = 8u;

// What a ray shows, and all that it stands for. Planes cover each other in the
// order in which it meets them. For an open lens this is light.
//
// `glances` are those that all rays of the pixel have left. Without any, a ray
// ends before it has met everything.
fn followed(
    lens: Lens,
    list: vec2u,
    edge: vec2f,
    middle: vec2f,
    through: vec2f,
    glances: ptr<function, u32>,
) -> vec4f {
    // Some of what it stands for ends at something dense. The rest goes on, and
    // what that has met so far mixes as it is stored.
    var ended = vec4f();
    var left = 1.0;
    var sum = vec4f();
    var first = list.x;
    var before = 0.0;
    for (var step = list.x; step < list.y; step++) {
        // Look for the next plane after the last one.
        var after = ENDLESS;
        var ahead = 0.0;
        var nearest = 0u;
        var spent = READ;
        let end = min(list.y, first + *glances);
        for (var number = first; number < end; number++) {
            spent++;
            let entry = numbers[number];
            if entry.y >= after {
                // This one is farther away, and so are all that follow.
                break;
            }
            if entry.z <= before {
                first += u32(number == first);
                continue;
            }
            let plane = u32(entry.x);
            let there = -start(plane, through).z / way(plane, edge).z;
            let order = there * (1.0 - numbers[plane + 3u].w);
            let stands = order >= entry.y && order <= entry.z;
            let shows = stands && there >= lens.near && there <= lens.far;
            if shows && order > before && order < after {
                after = order;
                ahead = there;
                nearest = plane;
            }
        }
        *glances -= min(*glances, spent);
        if after == ENDLESS || *glances == 0u {
            break;
        }
        before = after;
        let met = met(lens, nearest, edge, middle, through, ahead);
        let clear = 1.0 - sum.a;
        var next = sum + met.color * clear;
        let ends = met.color.a * met.uneven;
        if ends > 0.0 {
            let dense = vec4f(met.color.rgb / met.color.a, 1.0);
            ended += to_light(sum + dense * clear) * left * ends;
            left *= 1.0 - ends;
            next = mix(next, sum, (met.uneven - ends) / (1.0 - ends));
        }
        sum = next;
        if sum.a > 0.999 || left < 0.001 {
            break;
        }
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
    var glances = lens.rays * GLANCES;
    var sum = vec4f();
    var count = 0u;
    while count < lens.rays {
        let ray = numbers[lens.first_ray + count];
        let edge = lens.aside * vec3f(corner + ray.xy, 1.0);
        let bend = ray.zw * lens.focus;
        let color = followed(lens, list, edge - bend, middle - bend, ray.zw, &glances);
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
