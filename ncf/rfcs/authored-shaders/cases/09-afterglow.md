# 09 — Afterglow

[Trial notation](../README.md#how-to-read-the-sketches) · Let a fading trail follow a launch

Seek cold into the trail and compare with sequential playback. Change a frame inside the previous 32 frames and one outside that range.

```text
shader afterglow : filter;

frames -32..0;                              // reads the 32 frames before this one

param threshold : f32   = 1.0 in 0..4;      // only light brighter than this leaves a trace. 1 is white.
param cool      : f32   = 0.047 in 0.02..1; // how much heat the glow loses each frame
param ember     : color = #ff4d00;          // the colour the glow cools to

fn shade(p: vec2f) -> vec4f {
    // The hottest light that crossed this pixel lately, after each moment
    // has cooled by its age.
    var heat = 0.0;
    for (var i = 1; i <= 32; i++) {
        let lit = luma(source_at(p, -i).rgb) - threshold;
        heat = max(heat, lit - cool * f32(i));
    }
    // White while it is hot, the ember colour as it cools, nothing once cold.
    let glow = heat * pow(max(ember, vec3f(0.0001)), vec3f(1.0 - min(heat, 1.0)));
    return source(p) + vec4f(glow, 0.0);
}
```
