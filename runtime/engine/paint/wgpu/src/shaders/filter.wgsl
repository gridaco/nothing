// Every position is in grid pixels. The pool can lend a larger texture,
// so test against the *logical* input rectangle, including for taps.
struct Filter {
    output: vec4i,
    first: vec4i,
    second: vec4i,
    start: u32,
    first_scale: f32,
    second_scale: f32,
    keep_fraction: u32,
}

@group(0) @binding(0) var<storage, read> filters: array<Filter>;
@group(0) @binding(1) var<storage, read> numbers: array<f32>;

fn position(work: Work) -> vec2i {
    return vec2i(work.at.xy) + filters[work.number].output.xy;
}

fn pair(i: u32) -> vec2f {
    return vec2f(numbers[i], numbers[i+1u]);
}

fn triple(i: u32) -> vec3f {
    return vec3f(pair(i), numbers[i+2u]);
}

fn four(i: u32) -> vec4f {
    return vec4f(pair(i), pair(i+2u));
}

fn inside(r: vec4i, p: vec2i) -> bool {
    return all(p >= r.xy) && all(p < r.zw);
}

fn read_first(f: Filter, p: vec2i) -> vec4f {
    if !inside(f.first,p) { return vec4f(); }
    return textureLoad(source,p-f.first.xy,0)*f.first_scale;
}

fn read_second(f: Filter, p: vec2i) -> vec4f {
    if !inside(f.second,p) { return vec4f(); }
    return textureLoad(second,p-f.second.xy,0)*f.second_scale;
}

fn straight(color: vec4f) -> vec4f {
    if color.a <= 0.0 { return vec4f(); }
    return vec4f(min(color.rgb / color.a,vec3f(1.0)),color.a);
}

fn premultiply(color: vec4f) -> vec4f {
    let c = saturate(color);
    return vec4f(c.rgb*c.a,c.a);
}

@fragment
fn flood(work: Work) -> @location(0) vec4f {
    return four(filters[work.number].start);
}

@fragment
fn copy_grid(work: Work) -> @location(0) vec4f {
    return textureLoad(source, vec2i(work.at.xy), 0);
}

@fragment
fn alpha_only(work: Work) -> @location(0) vec4f {
    return vec4f(0.0,0.0,0.0,read_first(filters[work.number], position(work)).a);
}

@fragment
fn linearize(work: Work) -> @location(0) vec4f {
    return to_light(read_first(filters[work.number], position(work)));
}

@fragment
fn encode(work: Work) -> @location(0) vec4f {
    return to_stored(read_first(filters[work.number], position(work)));
}

@fragment
fn shift(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    return read_first(f,position(work)-vec2i(pair(f.start)));
}

fn modulo(p: vec2i, size: vec2i) -> vec2i {
    return ((p % size)+size) % size;
}

@fragment
fn tile(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let cell = vec4i(four(f.start));
    let size = cell.zw - cell.xy;
    if any(size <= vec2i()) { return vec4f(); }
    return read_first(f,cell.xy + modulo(position(work)-cell.xy,size));
}

// FXC cannot write a vector component through a runtime index. Keep
// these rows and the channel writes statically addressable.
fn matrix_row(c: vec4f, row: u32) -> f32 {
    return dot(c, four(row)) + numbers[row + 4u];
}

@fragment
fn color_matrix(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let c = straight(read_first(f, position(work)));
    return premultiply(vec4f(
        matrix_row(c, f.start),
        matrix_row(c, f.start + 5u),
        matrix_row(c, f.start + 10u),
        matrix_row(c, f.start + 15u)
    ));
}

fn remap(value: u32, divisor: u32, start: u32, count: u32) -> f32 {
    // Locate jumps in integer byte units. A rounded reciprocal just below
    // an exact boundary would pick the preceding interval.
    let numerator = value * count;
    let index = min(numerator / divisor, count - 1u);
    let ends = pair(start + 2u * index);
    let fraction = numerator - index * divisor;
    if fraction == divisor { return ends.y; }
    return mix(ends.x, ends.y, f32(fraction) / f32(divisor));
}

@fragment
fn transfer(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let c = vec4u(round(read_first(f, position(work)) * 255.0));
    let divisor = max(1u, c.a);
    let count = vec4u(four(f.start));
    let r = f.start + 4u;
    let g = r + 2u * count.r;
    let b = g + 2u * count.g;
    let a = b + 2u * count.b;
    return premultiply(vec4f(
        remap(c.r, divisor, r, count.r),
        remap(c.g, divisor, g, count.g),
        remap(c.b, divisor, b, count.b),
        remap(c.a, 255u, a, count.a)
    ));
}

@fragment
fn mix_images(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let p = position(work);
    return blend_colors(u32(numbers[f.start]),read_first(f,p),read_second(f,p),true,numbers[f.start+1u]!=0.0);
}

@fragment
fn composite(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let p = position(work);
    let s = read_first(f,p);
    let d = read_second(f,p);
    switch u32(numbers[f.start]) {
        case 0u: { return s + d*(1.0-s.a); }
        case 1u: { return s*d.a; }
        case 2u: { return s*(1.0-d.a); }
        case 3u: { return s*d.a + d*(1.0-s.a); }
        case 4u: { return s*(1.0-d.a) + d*(1.0-s.a); }
        case 5u: { return min(s+d,vec4f(1.0)); }
        default: {
            let k = four(f.start+1u);
            let result = saturate(k.x*s*d + k.y*s + k.z*d + k.w);
            return min(result,vec4f(result.a));
        }
    }
}

@fragment
fn displace(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let p = position(work);
    let color = straight(read_second(f,p));
    let channels = vec2u(pair(f.start+2u));
    let delta = pair(f.start)*(vec2f(color[channels.x],color[channels.y])-0.5);
    // Round the displacement itself, with both half ties away from zero.
    // Valid coordinates are within ±2^24. Larger distances cannot
    // reach another region. Split off the fraction before rounding so
    // adding half does not change an already integral large value.
    let distance = min(abs(delta),vec2f(33554432.0));
    let whole = floor(distance);
    let shift_by = sign(delta)*(whole + step(vec2f(0.5),distance-whole));
    return read_first(f,p+vec2i(shift_by));
}

fn along(f: Filter) -> vec2i {
    return select(vec2i(1,0),vec2i(0,1),numbers[f.start]!=0.0);
}

@fragment
fn extrema(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let p = position(work);
    let d = along(f)*i32(numbers[f.start+1u]);
    let a = read_first(f,p-d);
    let b = read_first(f,p);
    let c = read_first(f,p+d);
    return select(min(min(a,b),c),max(max(a,b),c),numbers[f.start+2u]!=0.0);
}

// Round a complete separable sum once, with ties upward. The first
// axis leaves its fractions in byte units for the second.
fn sum_result(f: Filter, value: vec4f) -> vec4f {
    let bytes = value*255.0;
    if f.keep_fraction != 0u { return bytes; }
    return floor(bytes+0.50001)/255.0;
}

@fragment
fn downsample(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let d = along(f);
    let p = position(work)*(d+vec2i(1));
    return sum_result(f,((read_first(f,p-d)+read_first(f,p+2*d)) +
            3.0*(read_first(f,p)+read_first(f,p+d)))*0.125);
}

@fragment
fn upsample(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let d = along(f);
    let at = position(work);
    let side = select(-1, 1, (select(at.x, at.y, d.y != 0) & 1) != 0);
    let p = at >> vec2u(d);
    return sum_result(f, (3.0 * read_first(f, p) + read_first(f, p + d * side)) * 0.25);
}

@fragment
fn weighted_sum(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let count = u32(numbers[f.start+1u]);
    let p = position(work);
    var sum = read_first(f,p)*numbers[f.start+2u];
    for (var i=1u; i<count; i++) {
        let d = along(f)*i32(i);
        sum += (read_first(f,p-d)+read_first(f,p+d))*numbers[f.start+2u+i];
    }
    return sum_result(f,sum);
}

fn extended(f: Filter, p: vec2i, edge: u32) -> vec4f {
    // The sampling boundary is the output subregion. A smaller source
    // contributes transparent pixels inside it.
    let low = f.output.xy;
    let high = f.output.zw;
    let size = high-low;
    if any(size <= vec2i()) { return vec4f(); }
    switch edge {
        case 1u: { return read_first(f,clamp(p,low,high-vec2i(1))); }
        case 2u: { return read_first(f,low+modulo(p-low,size)); }
        case 3u: {
            let v = modulo(p-low,2*size);
            return read_first(f,low+min(v,2*size-vec2i(1)-v));
        }
        default: { return select(vec4f(),read_first(f,p),inside(f.output,p)); }
    }
}

@fragment
fn convolve(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let size = vec2i(pair(f.start));
    let p = position(work);
    let start = p-vec2i(pair(f.start+2u));
    let edge = u32(numbers[f.start+4u]);
    let bias = numbers[f.start+5u];
    let preserve = numbers[f.start+6u]!=0.0;
    var total = vec4f();
    for (var i = 0; i<size.x*size.y; i++) {
        let q = start + vec2i(i%size.x,i/size.x);
        // Start from the stored bytes. With opposite, very large weights,
        // even one bit of variation in the input normalization matters.
        let bytes = round(extended(f, q, edge) * 255.0);
        let scale = select(1.0 / 255.0, 1.0 / max(1.0, bytes.a), preserve);
        let weight = numbers[f.start + 7u + u32(i)];
        total = fma(bytes * scale, vec4f(weight), total);
    }
    if preserve {
        return premultiply(vec4f(total.rgb+bias,read_first(f,p).a));
    }
    let a = saturate(total.a+bias);
    return vec4f(clamp(total.rgb+bias*a,vec3f(),vec3f(a)),a);
}
