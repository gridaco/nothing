# 01 — Halftone

[Trial notation](../README.md#how-to-read-the-sketches) · Print video as dots in lettering

Halve preview resolution. Compare the same dot centers and diameters in document space against a scaled export.

```text
shader halftone : filter;

param ink    : color  = #10243d;        // midnight blue
param paper  : color  = #fae6b9;        // warm stock
param pitch  : length = 8;              // distance between dot centres
param angle  : angle  = 17deg;          // turn of the screen
param soften : length = 1;              // how far the tone is smoothed before screening
param amount : f32    = 1 in 0..1;      // 0 leaves the clip alone, 1 is the full print

// The clip, smoothed a little, so camera noise does not fray the small dots.
picture calm = blur(source, soften);

// How much ink a spot must be asked for before it prints:
// 0 at the centre of a dot, 1 midway between four dots.
fn screen(q: vec2f) -> f32 {
    let axis = vec2f(cos(angle), sin(angle));
    let turned = vec2f(dot(q, axis), dot(q, vec2f(-axis.y, axis.x))) * (TAU / pitch);
    return 0.5 - 0.25 * (cos(turned.x) + cos(turned.y));
}

// Is there ink at q? A dark tone asks for more ink, so its dot grows.
fn inked(q: vec2f) -> f32 {
    let tone   = sqrt(luma(unpremul(calm(q)).rgb));
    let demand = 1.0 - smoothstep(0.055, 0.945, tone);
    return step(screen(q), demand);
}

fn shade(p: vec2f) -> vec4f {
    let c = source(p);
    if c.a <= 0.0 { return c; }

    // Count the ink at sixteen points spread over one drawn pixel.
    // The pixel's size is px, so a rim is one pixel soft at any preview size.
    var printed = 0.0;
    for (var i = 0; i < 16; i++) {
        let o = (vec2f(f32(i % 4), f32(i / 4)) + 0.5) / 4.0 - 0.5;
        printed += inked(p + o * px);
    }
    printed /= 16.0;

    let sheet = vec4f(mix(paper, ink, printed) * c.a, c.a);
    return mix(c, sheet, amount);
}
```
