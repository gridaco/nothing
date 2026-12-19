# 11 — Chroma key

[Trial notation](../README.md#how-to-read-the-sketches) · Replace sky behind a lattice

Inspect the matte and the composite separately. Check semi-transparent edges, blue spill and loss of thin lines after the background changes.

```text
shader sky_key : filter;

param key     : color  = #6dbdd1;         // the clearest sky in the shot
param low     : f32    = 0.54 in 0..1;    // up to this share of sky colour a pixel is kept whole
param high    : f32    = 0.68 in 0..1;    // from this share on it is cut
param spread  : length = 10;              // how far around a pixel the sky colour is gathered
param despill : f32    = 1.0 in 0..1;
param show    : bool   = false;           // view the matte instead of the result

// How much more blue-green than red a colour is. Sky has a lot, paint and steel have none.
fn excess(c: vec3f) -> f32 { return min(c.g, c.b) - c.r; }

// A first picture that holds only the pixels that are surely sky.
fn sure_sky(p: vec2f) -> vec4f {
    let c = unpremul(source(p)).rgb;
    let w = smoothstep(0.47, 0.58, excess(c) / excess(key));
    return vec4f(c * w, w);
}
picture marked = sure_sky;
picture around = blur(marked, spread);

fn shade(p: vec2f) -> vec4f {
    let c = unpremul(source(p));

    // The sky is paler near the ground. Its colour at this place is the average
    // of the sure sky around it, or the picked colour where no sky is near.
    let a = around(p);
    let sky = mix(key, a.rgb / max(a.a, 0.0001), smoothstep(0.02, 0.10, a.a));

    // Coverage: the pixel is cut when it has most of the local sky's colour.
    // A pixel darker than the sky is cut only as far as the sky's light fits
    // into it, so a dark edge darkens whatever is put behind.
    let fits = clamp(min(c.r / sky.r, min(c.g / sky.g, c.b / sky.b)) * 1.08, 0.0, 1.0);
    let through = smoothstep(low, high, excess(c.rgb) / max(excess(sky), 0.05)) * fits;
    let keep = 1.0 - through;
    if show { return vec4f(vec3f(pow(keep, 2.2)), 1.0); }   // a grey of the same value on screen

    // Take the sky's light out of what remains, then the blue-green it left
    // behind. A pixel that is cut whole leaves nothing.
    var rgb = max(c.rgb - through * sky, vec3f(0.0)) * smoothstep(0.0, 0.15, keep);
    let tinge = max(min(rgb.g, rgb.b) - rgb.r, 0.0) * despill;
    rgb = vec3f(rgb.r, rgb.g - tinge, rgb.b - tinge);
    return vec4f(rgb * c.a, keep * c.a);
}
```
