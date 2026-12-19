# 03 — Bloom

[Trial notation](../README.md#how-to-read-the-sketches) · Let just the hot title bloom

Keep a white card beside an emissive stroke. Vary the stroke above white and test where the blur extends beyond the source.

```text
shader bloom : filter;

param ceiling  : f32    = 0.99 in 0.8..1;   // where the footage runs out of room. 1 is white
param heat     : f32    = 16 in 1..64;      // how many times white a burnt-out pixel really was
param fire     : color  = #ffa550;          // the colour it had before it burnt out
param radius   : length = 2.5;              // width of the tightest ring of spilled light
param spread   : f32    = 0.5 in 0..1;      // the share each ring hands on to the next, wider ring
param strength : f32    = 0.5 in 0..2;      // the share of the hot light that spills at all

// Step 1: how bright was this pixel, really?
fn pinned(x: f32) -> f32 { return smoothstep(ceiling - 0.05, ceiling, x); }

fn truth(c: vec3f) -> vec3f {
    if max(c.r, max(c.g, c.b)) > 1.0 { return c; }
    let burnt = pinned(c.r) * pinned(c.g);
    return mix(c, fire * heat, burnt);
}

// Step 2: keep only the light above white.
fn hot(p: vec2f) -> vec4f {
    let t = truth(source(p).rgb);
    let l = luma(t);
    return vec4f(t * max(l - 1.0, 0.0) / max(l, 1e-5), 0.0);
}

picture light = hot;
picture core  = blur(light, radius);
picture halo  = blur(light, radius * 3);
picture glow  = blur(light, radius * 9);
picture skirt = blur(light, radius * 27);
picture veil  = blur(light, radius * 81);

fn shoulder(x: vec3f) -> vec3f {
    let k = 0.8;
    let over = max(x - vec3f(k), vec3f(0.0));
    return min(x, vec3f(k)) + (1.0 - k) * (1.0 - exp(-over / (1.0 - k)));
}

fn shade(p: vec2f) -> vec4f {
    let c = source(p);
    let spill = mix(core(p), mix(halo(p), mix(glow(p), mix(skirt(p), veil(p), spread), spread), spread), spread);
    return vec4f(shoulder(c.rgb + strength * spill.rgb), c.a);
}
```
