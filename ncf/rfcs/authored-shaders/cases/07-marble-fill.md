# 07 — Marble fill

[Trial notation](../README.md#how-to-read-the-sketches) · Use marbled ink in type and on a sheet

Reuse the paint on both owners. Zoom, move the lettering and compare the edge against a mask applied once.

```text
shader ebru : paint;

param bath  : color  = #efe6d2;          // the bare bath; it survives as the pale veins
param ink_a : color  = #1a2859;
param ink_b : color  = #12544f;
param ink_c : color  = #c9a044;
param ink_d : color  = #0e131c;
param scale : length = 150;              // distance between two passes of the rake
param drops : f32    = 1 in 0..1;        // how much of the ink has been dropped
param rake  : f32    = 1 in 0..1;        // the stylus, drawn up and down through the stones
param comb  : f32    = 0 in 0..1;        // a fine comb, drawn across the raked ink
param curl  : f32    = 1 in 0..1;        // curls, turned one after another with the stylus
param flow  : f32    = 1 in 0..4;        // speed of the slow drift

const ROUNDS = 40;       // rounds of drops, oldest first
const REACH = 1.6;       // a drop moves the ink around it out to this many radii
const SAMPLES = 32;      // samples averaged per pixel

// What lies at a point of the bath: which ink (-1 is the bare bath), where inside
// its drop (0 at the centre, 1 at the edge), the drop's size, and a number that names it.
struct Spot { ink: i32, at: vec2f, radius: f32, id: f32 }

fn turn(a: f32) -> mat2x2f {
    let c = cos(a);
    let s = sin(a);
    return mat2x2f(c, s, -s, c);
}

// Which drop of ink lies at a point of the bath, after every later drop has pushed it aside.
fn stones(start: vec2f) -> Spot {
    var q = start;
    var order = array<i32, 7>(2, 1, 0, 3, 0, 1, 0);
    for (var i = ROUNDS - 1; i >= 0; i--) {
        let n = f32(i);
        // One round: a tilted grid with one drop somewhere in every cell.
        let size = 0.3 + 1.6 * pow(fract(n * 0.618034), 1.7);
        let grid = turn(n * 2.399963);
        let g = (grid * q) / size + vec2f(n * 3.7, n * 1.3);
        let cell = floor(g);
        let h = hash(vec3f(cell, n), seed);
        let k = hash(vec3f(cell, n + 0.5), seed);
        if fract(k * 13.0) < 0.2 { continue; }
        let born = clamp(drops * (f32(ROUNDS) + 5.0) - n - h, 0.0, 5.0) / 5.0;
        let spread = 1.0 - pow(1.0 - born, 3.0);
        let centre = cell + 0.5 + (vec2f(h, fract(h * 97.0)) - 0.5) * 0.24;
        let d = (g - centre) * size;
        let radius = size * mix(0.10, 0.235, k) * spread;
        let reach = radius * REACH;
        let r2 = dot(d, d);
        if r2 >= reach * reach { continue; }
        if r2 < radius * radius {
            return Spot(order[(i + i32(fract(k * 31.0) * 3.0)) % 7], d / radius, radius, k);
        }
        // The ink that was here before the drop landed: undo its push.
        let kk = 1.0 / (REACH * REACH);
        let e = r2 - radius * radius;
        let b = 1.0 - 2.0 * kk;
        let u = 2.0 * e / (b + sqrt(b * b + 4.0 * kk * e / (reach * reach)));
        q += transpose(grid) * d * (sqrt(u / r2) - 1.0);
    }
    return Spot(-1, q, 1.0, 0.0);
}

// A hand never spaces its strokes evenly.
fn uneven(x: f32) -> f32 {
    return x + 0.16 * sin(x * 0.83 + 1.7) + 0.08 * sin(x * 2.11 + 4.3);
}

// The pull of a row of tines one unit apart, drawn alternately one way and the other.
fn zigzag(x: f32, sharp: f32) -> f32 {
    let cell = floor(x);
    let r = x - cell;
    let s = 1.0 - 2.0 * (cell - 2.0 * floor(cell * 0.5));
    return s * sinh((1.0 - 2.0 * r) * sharp) / sinh(sharp);
}

// The pull of a row of tines one unit apart, all drawn the same way.
fn scallop(x: f32, sharp: f32) -> f32 {
    return cosh((1.0 - 2.0 * fract(x)) * sharp) / cosh(sharp);
}

// Where a point was before the curls. There is one curl in every cell of a grid,
// turned alternately one way and the other, and they are made one after another
// across the shape. The ink turns about the tip of the stylus, most close to it.
fn uncurl(start: vec2f, wide: f32) -> vec2f {
    let size = 1.5;
    let g = start / size;
    let cell = floor(g);
    let h = hash(vec3f(cell, 71.0), seed);
    let centre = (cell + 0.5 + (vec2f(h, fract(h * 97.0)) - 0.5) * 0.2) * size;
    let d = start - centre;
    let radius = 0.4 * size;
    let near = 1.0 - dot(d, d) / (radius * radius);
    if near <= 0.0 { return start; }
    let made = smoothstep(0.0, 0.5, curl * 1.75 - centre.x / wide - 0.15);
    let way = 1.0 - 2.0 * (cell.x + cell.y - 2.0 * floor((cell.x + cell.y) * 0.5));
    return centre + turn(-7.0 * way * made * near * near) * d;
}

// The color at one point of the sheet. `w` is the width of a drawn pixel there,
// and `wide` the width of the shape. Each step undoes one thing done to the bath,
// the last thing first.
fn marbled(start: vec2f, w: f32, wide: f32) -> vec3f {
    var q = start;
    let t = time * flow;

    // The whole bath sways a little, for as long as the film runs.
    q -= vec2f(0.05, 0.016) * t;
    q.x -= 0.22 * sin(q.y * 0.9 - t * 0.37 + 0.8);
    q.y -= 0.18 * sin(q.x * 0.7 + t * 0.29 + 2.1);

    // The curls, the comb, then the rake. The rake works its way across the
    // shape from left to right.
    let raked = smoothstep(0.0, 1.0, (rake * 1.6 - start.x / wide) / 0.6);
    q = uncurl(q, wide);
    q.x -= comb * 0.3 * scallop(uneven(q.y / 0.3), 1.4);
    q.y -= raked * 0.8 * zigzag(uneven(q.x), 1.2);

    let spot = stones(q);
    if spot.ink < 0 { return bath; }
    var inks = array<vec3f, 4>(ink_a, ink_b, ink_c, ink_d);

    // How much pigment lies here. Every drop took up its own share, and a little
    // more of it settles along the edge of the drop.
    let r2 = dot(spot.at, spot.at);
    var pigment = mix(0.82, 1.12, fract(spot.id * 57.0)) * (0.97 + 0.3 * pow(r2, 14.0));

    // Pigment is grainy at every size. Add only the grain a drawn pixel can show:
    // the tools have squeezed the ink many times thinner.
    let pixel = w * (1.5 + 3.0 * raked + 4.0 * comb + 6.0 * curl) / spot.radius;
    let m = spot.at + spot.id * vec2f(91.7, 37.3);
    var wobbles = 2.0;
    var depth = 0.16;
    for (var o = 0; o < 7; o++) {
        let shown = smoothstep(1.5, 4.0, 1.0 / (wobbles * pixel));
        if shown <= 0.0 { break; }
        pigment *= 1.0 + depth * shown * (noise(m * wobbles, seed + f32(o)) - 0.5);
        wobbles *= 2.7;
        depth *= 1.1;
    }

    // Ink is a film over the pale bath: more pigment, deeper color.
    return bath * pow(inks[spot.ink] / bath, vec3f(pigment));
}

fn shade(p: vec2f) -> vec4f {
    var sum = vec3f(0.0);
    for (var i = 0; i < SAMPLES; i++) {
        let o = fract(vec2f(0.7548777, 0.5698403) * (f32(i) + 0.5)) - 0.5;
        sum += marbled((p + o * px) / scale, px / scale, box.x / scale);
    }
    return vec4f(sum / f32(SAMPLES), 1.0);
}
```
