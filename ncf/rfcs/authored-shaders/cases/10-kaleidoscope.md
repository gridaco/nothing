# 10 — Kaleidoscope

[Trial notation](../README.md#how-to-read-the-sketches) · Twist reflected wedges of a shot

Compare tiled output with an entire frame at maximum twist. A sample may land far outside its destination tile.

```text
shader kaleidoscope : filter;

reach all;                                  // may read anywhere in its picture

param center : point  = (0.5, 0.5);         // where the mirrors meet, as a share of the frame
param folds  : i32    = 6 in 2..16;         // mirrored pairs around the centre
param turn   : angle  = 0deg;               // turns the whole figure
param twist  : angle  = 0deg in -90..90;    // extra turn for every doubling of the distance from the centre
param rim    : length = 300 in 50..800;     // the distance that stays put while the twist changes

fn shade(p: vec2f) -> vec4f {
    let c = center * box;
    let d = p - c;
    let r = length(d);

    // The angle of this pixel, less the turn of the figure, less the twist.
    // The twist is the one term that no arrangement of copies can follow.
    var a = atan2(d.y, d.x) - turn - twist * log2(max(r, px) / rim);

    // Fold the angle into half a wedge, there and back, so neighbouring wedges mirror each other.
    let wedge = TAU / f32(folds);
    a = abs(fract(a / wedge) * 2.0 - 1.0) * wedge * 0.5;

    return source(c + r * vec2f(cos(a), sin(a)));
}
```
