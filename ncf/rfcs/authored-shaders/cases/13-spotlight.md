# 13 — Loupe

[Trial notation](../README.md#how-to-read-the-sketches) · Follow a pointer with a magnifier

Retime the recording and its pointer data together. Check registration at the rim, pointer interpolation and resolution under magnification.

```text
shader loupe : filter;

param pointer : point;                    // where the pointer is: fed from the pointer track
param since   : f32    = 60;              // seconds since its button last went down: from the same track
param radius  : length = 118;             // size of the glass
param power   : f32    = 1.8 in 1..3;     // how much it enlarges
param flat    : f32    = 0.72 in 0..0.95; // share of the radius that enlarges evenly; the rest is the rolled rim
param fringe  : f32    = 0.12 in 0..1;    // how far apart the rim bends red and blue
param give    : f32    = 0.3 in 0..1;     // how far a press pushes the glass toward the picture

reach radius;

const LIGHT = vec2f(-0.6, -0.8);          // the light comes from the upper left

// A soft line across x, brightest at `center`.
fn band(x: f32, center: f32, width: f32) -> f32 {
    let t = (x - center) / width;
    return exp(-t * t);
}

// A press: the glass goes down fast, comes back in a fifth of a second,
// rises a little too far and settles.
fn pressed(age: f32) -> f32 {
    return 2.18 * exp(-age / 0.11) * sin(15.0 * age);
}

fn shade(p: vec2f) -> vec4f {
    let d = p - pointer;
    let r = length(d);
    let n = d / max(r, 0.001);            // outward from the centre of the glass
    let lit = dot(n, LIGHT);              // 1 on the side that faces the light, -1 on the far side
    let edge = r - radius;                // distance outside the rim, negative inside
    let push = give * pressed(since);     // 0 at rest, `give` when fully pressed
    let height = 1.0 - 2.0 * push;        // how far the glass floats above the picture

    // Outside the glass: the picture, and the shadow the glass throws on it.
    // The shadow falls away from the light. It tightens as the glass comes down.
    var outside = source(p).rgb;
    let fall = length(d + 12.0 * height * LIGHT) - radius;
    outside *= 1.0 - 0.24 * (1.0 - smoothstep(-5.0, 5.0 + 22.0 * height, fall));
    outside *= 1.0 - 0.22 * band(edge, 0.0, 2.2);
    if edge > px { return vec4f(outside, 1.0); }

    // Inside, every point shows the picture from nearer the centre, so the
    // picture is enlarged. The face of the glass enlarges evenly. In the rim
    // the lost ground is made up: the picture is squeezed there and meets the
    // outside at the edge, so lines bend but never break. Each colour is
    // squeezed a little differently.
    let strength = power - (power - 1.0) * push;
    let u = r / radius;
    var inside = vec3f(0.0);
    for (var i = 0; i < 6; i++) {
        // The squeezed part is read at six places across one pixel.
        let v = clamp(u + (f32(i) - 2.5) / 6.0 * px / radius, 0.0, 1.0);
        let t = max(v - flat, 0.0) / (1.0 - flat);
        let g = v / strength + (1.0 - 1.0 / strength) * pow(vec3f(t), 2.0 + fringe * vec3f(-1.0, 0.0, 1.0));
        inside += vec3f(fine(pointer + n * radius * g.r).r,
                        fine(pointer + n * radius * g.g).g,
                        fine(pointer + n * radius * g.b).b);
    }
    inside /= 6.0;

    // The body of the glass. The rolled rim takes the light on one side and
    // throws it across to the other: the near side is a little darker inside,
    // the far side glows. A dark line runs just inside the edge, and the edge
    // itself shines where it faces the light.
    let depth = -edge;
    let roll = pow(max(u - flat, 0.0) / (1.0 - flat), 2.0);
    inside *= 1.0 - 0.10 * roll * (0.5 + 0.5 * lit);
    inside += 0.20 * band(depth, 7.0, 5.0) * pow(max(-lit, 0.0), 1.5);
    inside *= 1.0 - 0.34 * band(depth, 2.0, 1.1) * (0.75 - 0.25 * lit);
    let shine = band(depth, 0.6, 0.7) * (0.18 + 0.82 * pow(max(lit, 0.0), 2.0) + 0.45 * pow(max(-lit, 0.0), 6.0));
    inside = mix(inside, vec3f(1.0), min(shine, 1.0));

    return vec4f(mix(inside, outside, smoothstep(-px, px, edge)), 1.0);
}
```
