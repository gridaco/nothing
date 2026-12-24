// Planes that stand in space, seen through a lens.

struct Copy {
    blocks: Blocks,
    // The pixel of an image where the first one of the block begins. It can lie
    // beside the image.
    first: vec2i,
    size: vec2i,
    // So many of its pixels become one, across and down.
    side: i32,
    // Where to read it for what lies beneath a pixel of the picture: so far
    // aside from the middle of each pixel, and so far from there to all sides.
    aside: f32,
    @size(72) apart: f32,
}

@group(0) @binding(0) var<storage, read> copies: array<Copy>;

// Lay an image beside others.
@fragment
fn lay(work: Work) -> @location(0) vec4f {
    let copy = copies[work.number];
    let first = copy.first + pixel(work, copy.blocks) * copy.side;
    var sum = vec4f();
    for (var number = 0; number < copy.side * copy.side; number++) {
        let at = first + vec2i(number % copy.side, number / copy.side);
        if all(at >= vec2i()) && all(at < copy.size) {
            sum += textureLoad(source, copy.blocks.first + at, 0);
        }
    }
    return sum / f32(copy.side * copy.side);
}

// What an image shows between its pixels. There is nothing around it.
fn there(copy: Copy, at: vec2f) -> vec4f {
    let low = vec2f(0.5);
    let high = vec2f(copy.size) - 0.5;
    let share = saturate(1.0 - abs(at - clamp(at, low, high)));
    return between(copy.blocks, at, low, high) * share.x * share.y;
}

// What a pixel of the picture shows of it. All that lies beneath that mixes as
// it is stored. `number` counts the pixels of the image that become one. A pixel
// of the picture covers more of them, so it reads between them, for half of them
// on their left or right, and for half of them above or below.
fn beneath(copy: Copy, work: Work, number: i32) -> vec4f {
    let cell = vec2i(number % copy.side, number / copy.side);
    let ways = vec2f(1 - 2 * vec2i(cell.y & 1, 1 - (cell.x & 1)));
    let first = copy.first + pixel(work, copy.blocks) * copy.side;
    let at = vec2f(first + cell) + 0.5 + ways * copy.aside;
    if copy.apart == 0.0 {
        return there(copy, at);
    }
    let one = vec2f(copy.apart);
    let two = vec2f(copy.apart, -copy.apart);
    return (there(copy, at + one)
        + there(copy, at - one)
        + there(copy, at + two)
        + there(copy, at - two)) / 4.0;
}

// Lay an image there with fewer pixels, as light.
@fragment
fn lay_light(work: Work) -> @location(0) vec4f {
    let copy = copies[work.number];
    let count = copy.side * copy.side;
    var sum = vec4f();
    for (var number = 0; number < count; number++) {
        sum += to_light(beneath(copy, work, number));
    }
    return sum / f32(count);
}

// Lay the squares of its alpha there. Where something dense stands next to
// nothing, their average is larger than the square of the average alpha.
@fragment
fn lay_squares(work: Work) -> @location(0) vec4f {
    let copy = copies[work.number];
    let count = copy.side * copy.side;
    var sum = 0.0;
    for (var number = 0; number < count; number++) {
        let alpha = beneath(copy, work, number).a;
        sum += alpha * alpha;
    }
    return vec4f(0.0, 0.0, 0.0, sum / f32(count));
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
// pixels lie beside those of the picture (1) or beneath them (0). An open lens
// asks something else there: whether the image itself is there (1) or only its
// copies (0).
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
    // Which part of all rays comes before it.
    turn: f32,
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
fn how_far(away: vec4f, through: vec2f, aside: vec2f) -> f32 {
    let start = away.x + away.y * through.x + away.z * through.y;
    return -start / (away.y * aside.x + away.z * aside.y + away.w);
}

// Which parts of a plane are so far ahead. On every second one things look half
// as large.
fn parts_at(plane: u32, ahead: vec3f) -> vec3u {
    let nearest = numbers[plane].w;
    let first = u32(numbers[plane + 1u].w);
    let last = numbers[plane + 2u].w;
    let number = clamp(floor(2.0 * log2(ahead / nearest)), vec3f(), vec3f(last));
    return first + 3u * vec3u(number);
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

// Through each point of an open lens a ray looks at four points of its pixel. All
// planes cover each other there before the four mix, as they are stored.
fn four(color: vec4f) -> mat4x4f {
    return mat4x4f(color, color, color, color);
}

fn mixed(colors: mat4x4f) -> vec4f {
    return ((colors[0] + colors[1]) + (colors[2] + colors[3])) / 4.0;
}

// Lay all four over others.
fn over(colors: mat4x4f, others: mat4x4f) -> mat4x4f {
    return mat4x4f(
        colors[0] + others[0] * (1.0 - colors[0].a),
        colors[1] + others[1] * (1.0 - colors[1].a),
        colors[2] + others[2] * (1.0 - colors[2].a),
        colors[3] + others[3] * (1.0 - colors[3].a),
    );
}

// What a ray meets on a plane.
struct Met {
    colors: mat4x4f,
    // If the ray stands for many points of the opening, all four colors are their
    // average. This is the average of the squares of their alpha then. That is
    // more than the square of the average if something dense lies there next to
    // nothing.
    square: f32,
}

// Read a part of a plane where a ray meets it. `entry` is the one of its list.
fn met(lens: Lens, entry: u32, ray: Ray, ahead: f32) -> Met {
    let near = numbers[entry];
    let away_from = numbers[entry + 1u];
    let plane = u32(near.x);
    let part = parts_at(plane, vec3f(ahead)).x;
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
    let loose = select(more.w, 1.0, lens.light != 0u);
    let spread = loose * sqrt(saturate(1.0 - 1.0 / reads.x));
    let at = meets(plane, part, start, mix(ray.middle, ray.edge, spread));

    // If there are too few rays, each has to read more.
    let level = clamp(log2((reads.x + reads.y) / f32(lens.rays)) / 2.0, 0.0, lens.copies);
    let here = vec2f();
    if lens.light == 0u {
        return Met(four(shown(part, at, level, here)), 0.0);
    }

    // Copies hold light. If the first one would be too much, only some of the
    // rays read it.
    if level > ray.turn {
        let copy = max(level, 1.0);
        let color = to_stored(shown(part, at, copy, here));
        // No square of an alpha is larger than that. But a device rounds where it
        // reads, so where an image ends, one can be there and the other not.
        let square = min(shown(part, at, copy, lens.squares).a, color.a);
        return Met(four(color), square);
    }

    // The others stand for one point of the opening each. What that shows lies
    // beneath a single pixel. So the ray looks at three more points of it, each a
    // quarter turn farther. But where the plane ends between them it only looks
    // at its own: others pass there that meet nothing. It does the same where one
    // of them lies on a part of which there are only copies.
    let one = lens.aside * vec3f(ray.spot, 0.0) * spread;
    let two = lens.aside * vec3f(-ray.spot.y, ray.spot.x, 0.0) * spread;
    let ways = array(ray.middle + two, ray.middle - one, ray.middle - two);
    let others = vec3f(
        how_far(away_from, ray.through, ways[0]),
        how_far(away_from, ray.through, ways[1]),
        how_far(away_from, ray.through, ways[2]),
    );
    let stand = others * (1.0 - near.w);
    let stands = all(stand >= vec3f(near.y)) && all(stand <= vec3f(near.z));
    let parts = parts_at(plane, others);
    let last = parts + 2u;
    let there = vec3f(numbers[last.x].w, numbers[last.y].w, numbers[last.z].w);
    var colors = four(shown(part, at, 0.0, here));
    if stands && all(there == vec3f(1.0)) {
        colors[1] = shown(parts.x, meets(plane, parts.x, start, ways[0]), 0.0, here);
        colors[2] = shown(parts.y, meets(plane, parts.y, start, ways[1]), 0.0, here);
        colors[3] = shown(parts.z, meets(plane, parts.z, start, ways[2]), 0.0, here);
    }
    return Met(colors, 0.0);
}

const ENDLESS: f32 = 3e38;

// How often all rays of a pixel together can glance at planes. To read one takes
// as long as some glances.
const GLANCES: u32 = 24576u;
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
        let there = how_far(numbers[number + 1u], ray.through, ray.edge);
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

// What some of the points of the opening have met that a ray stands for.
struct Group {
    // How many of all points these are.
    share: f32,
    sums: mat4x4f,
}

fn is_dense(group: Group) -> bool {
    let sums = group.sums;
    return min(min(sums[0].a, sums[1].a), min(sums[2].a, sums[3].a)) > 0.999;
}

// What a ray shows. Planes cover each other in the order in which it meets them.
// For an open lens this is light.
//
// Where something dense lies next to nothing, some of the points that the ray
// stands for end there, and others go on. Those are kept in two groups: the ones
// whose way was clear, and the ones that something has dimmed.
//
// `glances` are those that all rays of the pixel have left. Without any, a ray
// ends before it has met everything.
fn followed(lens: Lens, list: vec2u, ray: Ray, glances: ptr<function, u32>) -> vec4f {
    var ended = vec4f();
    var clear = Group(1.0, mat4x4f());
    var dimmed = Group();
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
            let ahead = how_far(numbers[entry + 1u], ray.through, ray.edge);
            let met = met(lens, entry, ray, ahead);
            let color = met.colors[0];
            let alpha = color.a;
            if met.square - alpha * alpha < 0.0001 {
                clear.sums = over(clear.sums, met.colors);
                dimmed.sums = over(dimmed.sums, met.colors);
            } else {
                // Some points meet something dense and others nothing, and the
                // rest something between that. Half of a color is the best guess
                // for those, or what is nearest to half and leaves the averages
                // as they are.
                let between = max(alpha - met.square, 0.0);
                let half = clamp(0.5, between / (1.0 - alpha), met.square / alpha);
                let dims = between / (half * (1.0 - half));
                let ends = max(alpha - dims * half, 0.0);
                let misses = max(1.0 - ends - dims, 0.0);
                let dense = four(color / alpha);
                ended += to_light(mixed(over(clear.sums, dense))) * clear.share * ends;
                ended += to_light(mixed(over(dimmed.sums, dense))) * dimmed.share * ends;

                let halves = dense * half;
                let share = dimmed.share * (dims + misses) + clear.share * dims;
                let sums = over(dimmed.sums, halves) * (dimmed.share * dims)
                    + dimmed.sums * (dimmed.share * misses)
                    + over(clear.sums, halves) * (clear.share * dims);
                dimmed = Group(share, sums * (1.0 / max(share, 1e-9)));
                clear.share *= misses;
            }
            is_done = (clear.share < 0.001 || is_dense(clear))
                && (dimmed.share < 0.001 || is_dense(dimmed));
        }
        before = next.ahead.w;
    }
    let rest = four(lens.background);
    let ends = mixed(over(clear.sums, rest));
    if lens.light == 0u {
        return ends;
    }
    let others = mixed(over(dimmed.sums, rest));
    return ended + to_light(ends) * clear.share + to_light(others) * dimmed.share;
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
        let turn = (f32(count) + 0.5) / f32(lens.rays);
        let ray = Ray(through, edge - bend, middle - bend, number.xy - 0.5, turn);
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
