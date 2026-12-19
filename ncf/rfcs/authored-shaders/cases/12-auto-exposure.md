# 12 — Auto exposure

[Trial notation](../README.md#how-to-read-the-sketches) · Match exposure across a cut

Compare a tile and the same area of a full frame. Both need the same whole-picture measurement. Compare with a keyed exposure.

```text
shader level : filter;

param grey    : f32 = 0.18 in 0.05..0.5;   // the brightness every picture is brought to
param trust   : f32 = 1.0  in 0..1;        // how far to go: 0 leaves a picture alone, 1 goes all the way
param limit   : f32 = 2.5  in 0..4;        // never move a picture by more than this many stops
param neutral : f32 = 0.3  in 0..1;        // how much of the colour cast to take out

// One colour for the whole picture. The host measures it before any pixel is shaded.
value mean = average(source);

// How far a value is from black, counted against how far it is from white.
fn odds(x: f32) -> f32 { return x / (1.0 - x); }

// Exposure for a picture that ends at white. Near black it is a plain multiplication.
// Towards white the curve leans over, so white stays white and nothing clips.
fn expose(x: vec3f, gain: vec3f) -> vec3f {
    return gain * x / (1.0 + (gain - 1.0) * x);
}

fn shade(p: vec2f) -> vec4f {
    let c = unpremul(source(p));
    let m = unpremul(mean).rgb;
    let seen = clamp(luma(m), 1e-4, 0.999);       // how bright the whole picture is

    // Brightness. The distance to the target in stops, taken only part of the way.
    let aim = seen * exp2(clamp(trust * log2(grey / seen), -limit, limit));
    let gain = odds(min(aim, 0.999)) / odds(seen);    // carries the measured brightness onto the aim

    // Colour. The average colour with its brightness divided out is the tint of the picture.
    let tint = m / seen;                              // 1, 1, 1 for a picture with no tint
    let wash = mix(vec3f(1.0), tint, neutral);
    let balance = (1.0 / wash) / luma(tint / wash);   // changes the colour, keeps the brightness

    let rgb = expose(min(c.rgb, vec3f(1.0)), gain * balance);
    return premul(vec4f(rgb, c.a));
}
```
