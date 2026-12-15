// Each invocation owns one pixel. Visit the triangles of its tile in mesh
// order, quantizing each hit as in the CPU painter's opaque gray scratch.
struct Triangle {
    top: i32, mid: i32, bottom: i32,
    x: i32, dx: i32, u: i32, du: i32, v: i32, dv: i32,
    flags: u32,
    a: f32, b: f32, c: f32, d: f32, e: f32, f: f32,
}

struct Tiles {
    width: u32, height: u32, stride: u32, columns: u32,
    art_width: u32, art_height: u32,
    indices: array<u32>,
}

@group(0) @binding(0) var<storage, read> triangles: array<Triangle>;
@group(0) @binding(1) var<storage, read> tiles: Tiles;
@group(0) @binding(2) var<storage, read_write> mask: array<u32>;
@group(0) @binding(3) var<storage, read> original: array<u32>;
@group(0) @binding(4) var<storage, read> reveal: array<u32>;

fn owns(t: Triangle, p: vec2i) -> bool {
    if p.y < t.top || p.y >= t.bottom { return false; }
    let x0 = (t.x + t.dx * (p.y - t.top)) >> 16u;
    var x1: i32;
    if p.y < t.mid {
        x1 = (t.u + t.du * (p.y - t.top)) >> 16u;
    } else {
        x1 = (t.v + t.dv * (p.y - t.mid)) >> 16u;
    }
    return p.x >= min(x0, x1) && p.x < max(x0, x1);
}

const UNIT = 1.0f / 255.0f;
fn texel(p: vec2f, limited: bool) -> f32 {
    let last = vec2f(f32(tiles.art_width - 1u), f32(tiles.art_height - 1u));
    let coord = vec2u(clamp(p, vec2f(0.0), last));
    let index = coord.y * tiles.art_width + coord.x;
    let word = select(original[index >> 2u], reveal[index >> 2u], limited);
    return f32((word >> ((index & 3u) * 8u)) & 255u) * UNIT;
}

// Reproduce the ARM64 raster pipeline's matrix and four bilinear taps.
// The destination is a byte after every triangle. Keeping the Lighten
// arithmetic (including interpolated alpha) preserves half-byte ties.
fn lighten(t: Triangle, p: vec2f, dst: u32) -> u32 {
    let uv = fma(p.xx, vec2f(t.a, t.d), fma(p.yy, vec2f(t.b, t.e), vec2f(t.c, t.f)));
    let limited = (t.flags & 1u) != 0u;
    let hi = uv + 0.5;
    let lo = uv - 0.5;
    let w = hi - floor(hi);
    let r = vec2f(1.0) - w;
    var s = vec2f(0.0);
    s = fma(vec2f(texel(lo, limited), 1.0), vec2f(r.x * r.y), s);
    s = fma(vec2f(texel(vec2f(hi.x, lo.y), limited), 1.0), vec2f(w.x * r.y), s);
    s = fma(vec2f(texel(vec2f(lo.x, hi.y), limited), 1.0), vec2f(r.x * w.y), s);
    s = fma(vec2f(texel(hi, limited), 1.0), vec2f(w.x * w.y), s);
    s = min(s, vec2f(1.0));
    let d = f32(dst) * UNIT;
    return u32(round(clamp((s.x + d) - min(s.x, d * s.y), 0.0, 1.0) * 255.0));
}

fn coverage(p: vec2u, tile: u32, aa: u32) -> u32 {
    if aa == 0u { return 0u; }
    var gray = 0u;
    var hit = false;
    let end = tiles.indices[tile + 1u];
    for (var i = tiles.indices[tile]; i < end; i++) {
        let t = triangles[tiles.indices[i]];
        let fringe = (t.flags & 2u) != 0u;
        // Even a zero gray body hit prevents a fringe from filling it.
        if fringe && hit { break; }
        if owns(t, vec2i(p)) {
            gray = lighten(t, vec2f(p) + 0.5, gray);
            hit = !fringe;
        }
    }
    return (gray * aa + 127u) / 255u;
}

// Replace the white footprint in place, four bytes per storage word.
// No other workgroup reads or writes any of these words.
var<workgroup> values: array<u32, 64>;
@compute @workgroup_size(8, 8)
fn cover(@builtin(global_invocation_id) id: vec3u, @builtin(workgroup_id) group: vec3u,
         @builtin(local_invocation_index) lane: u32) {
    let at = id.y * tiles.stride + id.x / 4u;
    let inside = id.x < tiles.width && id.y < tiles.height;
    var value = 0u;
    if inside {
        let aa = (mask[at] >> ((id.x & 3u) * 8u)) & 255u;
        value = coverage(id.xy, group.y * tiles.columns + group.x, aa);
    }
    values[lane] = value;
    storageBarrier();
    workgroupBarrier();
    if inside && (lane & 3u) == 0u {
        mask[at] = values[lane] | (values[lane + 1u] << 8u)
                 | (values[lane + 2u] << 16u) | (values[lane + 3u] << 24u);
    }
}
