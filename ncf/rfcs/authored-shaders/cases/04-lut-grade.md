# 04 — Lookup-table grade

[Trial notation](../README.md#how-to-read-the-sketches) · Grade several shots with one table

Replace one look file in place. Compare shadows and highlights across cuts and check the color space on each side of the lookup.

```text
shader grade : filter;

param day       : lut;                  // the look of the film: a .cube file
param dusk      : lut;                  // the look it turns into as the light goes
param nightfall : f32 = 0 in 0..1;      // how far the dusk has risen through the tones
param exposure  : f32 = 0 in -8..4;     // stops of light, set for each shot
param warmth    : f32 = 0 in -1..1;     // stops taken from blue and given to red

const SOFT = 0.06;                      // the edge of the dusk: under a stop either side

// The shaper. A table only covers 0 to 1, and light does not stop at white:
// after a push, parts of the picture are brighter. So the tables are not fed
// colour. They are fed stops: 0 is eight stops under middle grey, 1 is five
// stops over it. White lands at 0.8, and the rest is room for highlights.
fn to_log(light: vec3f) -> vec3f {
    return (log2(max(light, vec3f(0.000001)) / 0.18) + 8.0) / 13.0;
}

fn shade(p: vec2f) -> vec4f {
    let c = unpremul(source(p));

    // Each shot is first set right as light, the way a lens and a filter
    // would: so many stops brighter, so many stops warmer. One stop doubles.
    let lit = c.rgb * exp2(exposure + warmth * vec3f(1.0, 0.0, -1.0));
    let shaped = to_log(lit);

    // Dusk rises through the tones like a tide. A pixel turns when the tide
    // passes its own light, so shadows go first. Red light is the last to
    // leave, so the red channel is the measure.
    let tide = mix(-SOFT, 1.0 + SOFT, nightfall);
    let turned = smoothstep(-SOFT, SOFT, tide - shaped.r);

    let graded = mix(lookup(day, shaped), lookup(dusk, shaped), turned);
    return premul(vec4f(decode_rec709(graded), c.a));
}
```
