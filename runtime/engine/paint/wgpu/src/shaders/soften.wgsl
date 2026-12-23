// Everything that works on light: colors are taken out of their stored form,
// softened, and stored again.

fn to_light(stored: vec4f) -> vec4f {
    if stored.a <= 0.0 {
        return vec4f();
    }
    let color = stored.rgb / stored.a;
    let bright = pow((color + 0.055) / 1.055, vec3f(2.4));
    return vec4f(select(bright, color / 12.92, color <= vec3f(0.04045)) * stored.a, stored.a);
}

fn to_stored(light: vec4f) -> vec4f {
    if light.a <= 0.0 {
        return vec4f();
    }
    let color = max(light.rgb / light.a, vec3f());
    // Written like this, full light stays exactly full.
    let bright = 1.0 + 1.055 * (pow(color, vec3f(1.0 / 2.4)) - 1.0);
    return vec4f(select(bright, color * 12.92, color <= vec3f(0.0031308)) * light.a, light.a);
}

struct Light {
    blocks: Blocks,
    // The pixel of the image that the first one shows, and how many go by with
    // each one after it.
    first: vec2i,
    step: vec2i,
    size: vec2i,
    stored: u32,
    // Whether the outermost colors go on past the end of the image.
    goes_on: u32,
    // From pixels of the image to the units of its end, and back.
    back: mat3x2f,
    there: mat3x2f,
    // The middles of the outermost pixels, in those units.
    low: vec2f,
    high: vec2f,
}

@group(0) @binding(0) var<storage, read> lights: array<Light>;

fn lit(about: Light, pixel: vec2i) -> vec4f {
    var at = pixel;
    if about.goes_on != 0u {
        let units = about.back * vec3f(vec2f(pixel) + 0.5, 1.0);
        let inside = min(max(units, about.low), about.high);
        at = vec2i(floor(about.there * vec3f(inside, 1.0)));
        at = clamp(at, vec2i(), about.size - 1);
    }
    if any(at < vec2i()) || any(at >= about.size) {
        return vec4f();
    }
    let color = textureLoad(source, at + about.blocks.first, 0);
    if about.stored != 0u {
        return to_light(color);
    }
    return color;
}

// Four pixels in a row become one. Those in the middle count three times.
const HALVED = array(0.125, 0.375, 0.375, 0.125);

@fragment
fn light(work: Work) -> @location(0) vec4f {
    let about = lights[work.number];
    let first = about.first + pixel(work, about.blocks) * about.step;
    let halves = about.step == vec2i(2);
    var sum = vec4f();
    for (var y = 0; y < select(1, 4, halves.y); y++) {
        for (var x = 0; x < select(1, 4, halves.x); x++) {
            let at = first + vec2i(x, y) - select(vec2i(), vec2i(1), halves);
            let share = select(1.0, HALVED[x], halves.x) * select(1.0, HALVED[y], halves.y);
            sum += lit(about, at) * share;
        }
    }
    return sum;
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

struct Finish {
    blocks: Blocks,
    // From the middle of a pixel to where it is on the soft image.
    scale: vec2f,
    offset: vec2f,
    low: vec2f,
    high: vec2f,
    // Of a shadow, as light. Its alpha stays apart. For glass that ends within
    // a pixel, where the image says how much of a pixel lies in it.
    color: vec4f,
    // The same pixel on the image itself, and how large that is.
    first: vec2i,
    size: vec2i,
    stored: u32,
    stores: u32,
    @size(24) halved: vec2u,
}

@group(0) @binding(0) var<storage, read> finishes: array<Finish>;

struct Spline {
    // Two points to read on a line, and how much the first one counts.
    near: f32,
    far: f32,
    share: f32,
}

// Pixels of a halved image grow into bells that lie over each other, so none
// of them can be told from the others.
fn spline(at: f32, halved: u32) -> Spline {
    if halved == 0u {
        return Spline(at, at, 1.0);
    }
    let first = floor(at - 0.5);
    let f = at - 0.5 - first;
    let g = 1.0 - f;
    let second = (4.0 - 6.0 * f * f + 3.0 * f * f * f) / 6.0;
    let third = (4.0 - 6.0 * g * g + 3.0 * g * g * g) / 6.0;
    let near = g * g * g / 6.0 + second;
    let far = f * f * f / 6.0 + third;
    return Spline(first - 0.5 + second / near, first + 2.5 - third / far, near);
}

fn grown(work: Work, about: Finish) -> vec4f {
    let at = middle(work, about.blocks) * about.scale + about.offset;
    let x = spline(at.x, about.halved.x);
    let y = spline(at.y, about.halved.y);
    let blocks = about.blocks;
    let upper = mix(
        between(blocks, vec2f(x.far, y.near), about.low, about.high),
        between(blocks, vec2f(x.near, y.near), about.low, about.high),
        x.share,
    );
    let lower = mix(
        between(blocks, vec2f(x.far, y.far), about.low, about.high),
        between(blocks, vec2f(x.near, y.far), about.low, about.high),
        x.share,
    );
    return mix(lower, upper, y.share);
}

// The image itself, as light.
fn itself(work: Work, about: Finish) -> vec4f {
    let at = pixel(work, about.blocks) + about.first;
    if any(at < vec2i()) || any(at >= about.size) {
        return vec4f();
    }
    let color = textureLoad(second, at + about.blocks.second, 0);
    if about.stored != 0u {
        return to_light(color);
    }
    return color;
}

fn finished(about: Finish, light: vec4f) -> vec4f {
    if about.stores != 0u {
        return to_stored(light);
    }
    return light;
}

@fragment
fn grow(work: Work) -> @location(0) vec4f {
    let about = finishes[work.number];
    return finished(about, grown(work, about));
}

// Soft inside of a shape, and sharp outside. They mix as light.
@fragment
fn within(work: Work) -> @location(0) vec4f {
    let about = finishes[work.number];
    let at = pixel(work, about.blocks) + about.first + about.blocks.second;
    let part = textureLoad(second, at + vec2i(about.color.xy), 0).a;
    return finished(about, mix(itself(work, about), grown(work, about), part));
}

@fragment
fn drop(work: Work) -> @location(0) vec4f {
    let about = finishes[work.number];
    let image = itself(work, about);
    let alpha = grown(work, about).a * about.color.a;
    let shadow = vec4f(about.color.rgb * alpha, alpha);
    return finished(about, image + shadow * (1.0 - image.a));
}

@fragment
fn shade(work: Work) -> @location(0) vec4f {
    let about = finishes[work.number];
    let image = itself(work, about);
    let part = (1.0 - grown(work, about).a) * about.color.a;
    let color = mix(image.rgb, about.color.rgb * image.a, part);
    return finished(about, vec4f(color, image.a));
}
