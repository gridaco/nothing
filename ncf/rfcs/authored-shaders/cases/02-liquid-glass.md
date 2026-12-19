# 02 — Liquid glass

[Trial notation](../README.md#how-to-read-the-sketches) · Bend threads under glass

Move a thread from behind the glass to the foreground. Only the earlier layer should bend. Check the edge of the allowed sample region.

```text
shader fusion : filter;

param gap  : length = 151;            // edge to edge distance between the two bodies; negative when they overlap
param bend : length = 37 in 0..48;    // how far the rolled edge shifts what is seen through it
reach 1.15 * bend + 2;                // the bend at its steepest, plus the split of the colours

// The distance from q to the edge of the glass. Negative inside.
fn glass(q: vec2f) -> f32 {
    let joined = 1.0 - smoothstep(-103.0, 48.0, gap);
    let radius = 84.0 + 3.0 * joined;
    let capsule = sd_capsule(q - vec2f(465.0, 207.0), 181.0 - radius, radius);
    // The drop fattens a little as it settles into the longer body. Its
    // width stays fixed, so gap stays the distance between the two edges.
    let drop = sd_ellipse(q - vec2f(728.0 + gap, 207.0), vec2f(82.0, 82.0 + 7.0 * joined));
    // Joined smoothly, the two grow a neck before their edges touch.
    return smooth_union(capsule, drop, 96.0);
}

// A soft line, brightest at one distance from the edge.
fn band(x: f32, center: f32, sharpness: f32) -> f32 {
    return exp2(-sharpness * (x - center) * (x - center));
}

fn shade(p: vec2f) -> vec4f {
    let d = glass(p);
    let plate = source(p);
    if d > 34.0 { return plate; }

    // Which way the edge faces here. Where the two bodies meet the surface
    // flattens, and the direction shrinks there instead of flipping.
    let e = vec2f(0.7, 0.0);
    let grad = vec2f(glass(p + e.xy) - glass(p - e.xy), glass(p + e.yx) - glass(p - e.yx)) / 1.4;
    let n = grad / max(length(grad), 0.52);

    // Two lights fixed to the frame, not to the glass: a soft box above and
    // the table below. delivery() says where a point lands on screen, so the
    // difference of two of them is a direction on screen. The soft box leans
    // over as the two close.
    let along = delivery(p + vec2f(-n.y, n.x)) - delivery(p);
    let facing_out = vec2f(along.y, -along.x) / max(length(along), 0.52);
    let closing = 1.0 - smoothstep(-114.0, 116.0, gap);
    let key = normalize(vec2f(-0.59 + 0.55 * closing + (658.0 - delivery(p).x) * 0.00091, -0.91));
    let facing = dot(facing_out, key);
    let softbox = pow(max(facing, 0.0), 3.4);
    let floor_light = pow(max(-facing, 0.0), 3.0);

    // Just outside the edge: the shadow of the glass, and a warm line of
    // light that the glass gathers onto the silk below it.
    var outside = plate;
    if d > -1.0 {
        let penumbra = 1.0 - smoothstep(-6.0, 23.0, glass(p - vec2f(3.0, 7.5)));
        let skirt = 1.0 - smoothstep(17.0, 33.0, d);
        let density = (0.31 * penumbra + 0.09 * band(d, 1.1, 0.12)) * skirt;
        outside = vec4f(outside.rgb * (1.0 - density), outside.a);
        let caustic = floor_light * skirt
                    * (0.20 * band(d, 5.5 + 2.9 * floor_light, 0.21) + 0.055 * band(d, 9.5, 0.045));
        outside = mix(outside, vec4f(1.0, 0.89, 0.65, 1.0), caustic);
        if d >= 0.65 * px { return outside; }
    }

    // The bend. The edge is rolled: a steep outer shoulder, then a wide
    // clear face. The silk is read from a position shifted against the way
    // the edge faces, by more where the shoulder is steeper. So its threads
    // bend at the rim and through the neck. Red and blue are read a little
    // to either side, which leaves a fringe of colour.
    let depth = max(-d, 0.0);
    let t = clamp(depth / 30.0, 0.0, 1.0);
    let slope = 4.0 * sqrt(t) * (1.0 - t) * (1.0 - t);
    let shift = -n * (bend * slope);
    var seen = source(p + shift);
    if slope > 0.01 {
        let split = n * (1.45 * slope);
        let red = source(p + shift - split);
        let blue = source(p + shift + split);
        seen.r = seen.a * red.r / max(red.a, 0.00001);
        seen.b = seen.a * blue.b / max(blue.a, 0.00001);
    }

    // The rim light: a darker bevel, a faint veil on the face, and three
    // lines of reflected light that follow the edge of the joined shape.
    let dark = band(depth, 3.9, 0.16) * (0.20 + 0.15 * floor_light) + band(depth, 12.5, 0.029) * 0.045;
    seen = vec4f(seen.rgb * (1.0 - dark), seen.a);
    let veil = 0.017 + 0.045 * softbox * band(depth, 15.0, 0.007);
    let face = mix(seen, vec4f(0.82, 0.91, 0.97, 1.0), veil);
    let grazing = band(depth, 0.5, 0.75) * (0.31 + 0.55 * softbox + 0.31 * floor_light);
    let roll = band(depth, 2.0, 0.32) * (0.16 * softbox + 0.056 * floor_light);
    let second = band(depth, 7.2 + 1.8 * softbox, 0.44) * (0.075 + 0.24 * floor_light);
    let silver = mix(vec3f(0.77, 0.89, 1.0), vec3f(1.0, 0.95, 0.85), softbox);
    let lit = mix(face, vec4f(silver, 1.0), clamp(grazing + roll + second, 0.0, 0.95));
    return mix(lit, outside, smoothstep(-0.65 * px, 0.65 * px, d));
}
```
