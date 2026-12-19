# 06 — Dry ink

[Trial notation](../README.md#how-to-read-the-sketches) · Run a brush dry along a curve

Lengthen the stroke, then split it. Compare distance along and across the join against a stretched brush profile. Keep paper fibers fixed to the page.

```text
shader dry_ink : paint;

param ink      : color  = #0e0c0a;
param tooth    : image;                    // the sheet's height map, laid over the page: white is high
param written  : f32    = 1 in 0..1;       // how far the brush has come, as a share of the stroke
param dryness  : f32    = 1.0 in 0..1.2;   // how dry the brush is when it lifts
param bristles : f32    = 44 in 4..80;     // hairs across the brush
param bite     : f32    = 0.24 in 0..0.6;  // how much the paper's tooth breaks dry ink
param lean     : f32    = -0.3 in -1..1;   // which side of the brush holds less ink
param width    : length = 70;              // the stroke's own width, repeated by the document

// Smooth noise between 0 and 1. `k` picks one of many unrelated fields.
fn vnoise(q: vec2f, k: f32) -> f32 {
    let i = floor(q);
    let f = fract(q);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(vec3f(i, k), seed), hash(vec3f(i + vec2f(1.0, 0.0), k), seed), u.x),
               mix(hash(vec3f(i + vec2f(0.0, 1.0), k), seed), hash(vec3f(i + vec2f(1.0, 1.0), k), seed), u.x), u.y);
}

// How much of the stroke's width the brush touches, from 0 to 1.
// The hand lands hard, eases off, presses again on the way down, and lifts.
fn pressure(run: f32) -> f32 {
    let land  = 0.16 * (1.0 - smoothstep(0.015, 0.10, run));
    let swell = 0.24 * smoothstep(0.25, 0.62, run) * (1.0 - smoothstep(0.82, 1.0, run));
    let lift  = 1.0 - 0.20 * smoothstep(0.88, 1.0, run);
    return (0.68 + land + swell) * lift;
}

// How much ink the hair in this lane still holds: 0 dry, 1 full.
// Hairs clump, so neighbours agree, and a clump stays itself for a long way along the stroke.
fn held(lane: f32, along: f32, lane_px: f32) -> f32 {
    var v = 0.0;
    var total = 0.0;
    var f = 0.0625;
    let span = 300.0;                   // how far along the stroke a clump stays itself
    for (var i = 0; i < 5; i++) {
        // Clumps finer than a drawn pixel are left out.
        let w = array<f32, 5>(1.0, 0.8, 0.4, 0.7, 0.9)[i] * smoothstep(0.6, 1.2, lane_px / f);
        v += w * vnoise(vec2f(lane * f, along / span), f32(i));
        total += w;
        f *= 2.0;
    }
    let clump = smoothstep(0.24, 0.76, v / max(total, 1e-3));
    let lone = vnoise(vec2f(lane, along / 150.0), 11.0) * 2.0 - 1.0;    // one hair, drier or wetter than its clump
    return max(clump + 0.3 * lone * lone * lone, 0.0);
}

// The paper as a moving hair meets it: its height, smeared along the direction of travel.
fn dragged(p: vec2f, dir: vec2f) -> f32 {
    var v = 0.0;
    for (var i = -5; i <= 5; i++) {
        let k = f32(i);
        v += (6.0 - abs(k)) / 36.0 * sample(tooth, (p + dir * k * 0.7) / box).r;
    }
    return smoothstep(0.28, 0.72, v);
}

fn shade(p: vec2f) -> vec4f {
    let s = stroke(p);
    let run = s.along / s.length;                  // 0 where the brush landed, 1 where it lifted
    let half = 0.5 * width;
    let dir = stroke_direction(p);
    let peak = dragged(p, dir);

    // The footprint of the brush. It is narrower than the stroke where the hand presses less.
    let press = pressure(run);
    let pool = 1.0 - smoothstep(0.0, 0.07, run);   // 1 where the brush landed and the ink pooled
    let wobble = (vnoise(vec2f(s.along / 60.0, sign(s.across) * 3.0), 5.0) - 0.5) * 0.10
               + (vnoise(p / 20.0, 6.0) - 0.5) * 0.24 * pool;
    let edge = abs(s.across) / press + wobble;
    let fibre = sample(tooth, p / box).r;
    let outside = (edge - 1.0) * press * half - (mix(peak, fibre, pool) - 0.5) * (0.9 + 0.2 * pool);   // scene units outside the footprint

    // How dry the brush is here. It starts full, runs dry as it travels, and gives least as it lifts.
    let dry = dryness * pow(run, 1.2) + 0.35 * smoothstep(0.86, 1.0, run);

    // The hairs fan out as the brush is pressed, and drift a little from side to side.
    let drift = (vnoise(vec2f(s.along / 210.0, 0.5), 8.0) - 0.5) * 0.12;
    let fan = (s.across / mix(1.0, press / 0.8, 0.5) + drift) * 0.5 * bristles;
    let lane = fan + 2.0 * (vnoise(vec2f(fan / 9.0, s.along / 260.0), 14.0) - 0.5);
    let lane_px = width / bristles / px;           // drawn pixels per hair

    // What a hair must hold to leave ink here. Patches of the stroke skip,
    // one side of the brush is drier, and the edges keep their ink longest.
    let skip = vnoise(vec2f(s.along / 64.0, s.across * 1.2), 7.0) - 0.5;
    let rim = smoothstep(0.80, 0.97, edge) * vnoise(vec2f(s.along / 110.0, sign(s.across) * 7.0), 12.0);
    let need = dry * (1.0 + 0.32 * skip + 0.3 * lean * s.across - 0.24 * rim) - 0.14;

    // Where the ink is thin the paper decides: high fibres take ink, low places stay bare.
    let grit = mix(0.10, bite, smoothstep(0.1, 0.6, dry)) * (1.0 - 0.45 * smoothstep(0.86, 1.0, run));

    // A hair is finer than a pixel. Ask at five places across this pixel and average.
    let soft = 0.07 * px;
    var laid = 0.0;
    var spare = 0.0;
    for (var i = -2; i <= 2; i++) {
        let h = held(lane + f32(i) * 0.2 / lane_px, s.along, lane_px);
        laid += 0.2 * smoothstep(need - soft, need + soft, (1.0 - grit) * h + grit * peak);
        spare += 0.2 * (h + 0.25 * grit * (peak - 0.5) - need);
    }

    // The body. Its edge follows the paper's fibres a little, and is softer where the ink pooled.
    let blur = 0.8 * px + 0.5 * pool;
    var cover = (1.0 - smoothstep(-blur, blur, outside)) * laid;

    // Thin ink is greyer. The pool where the brush landed is the blackest.
    let thin = 1.0 - smoothstep(0.0, 0.5, spare);
    cover *= 0.997 - 0.035 * thin * smoothstep(0.1, 0.4, dry) - 0.007 * (1.0 - pool);

    // The brush has come this far. Its footprint has a round front, and the hairs are not all one length.
    let lead = 0.9 * press * half;
    let a = clamp(s.across / press, -1.0, 1.0);
    let bow = lead * (1.0 - sqrt(1.0 - a * a));
    let fray = 6.0 * vnoise(vec2f(lane * 0.8, 0.5), 9.0) * smoothstep(4.0, 40.0, s.along);
    let tip = written * (s.length + lead + 6.0) - bow - fray;
    cover *= smoothstep(-px, px, tip - s.along);

    // The brush lifts where the path ends, and its hairs leave the paper at slightly different places.
    let left = s.length - s.along;
    cover *= smoothstep(0.0, 2.0 * px, left - 14.0 * vnoise(vec2f(lane * 0.8, 3.5), 13.0));

    // Just behind the brush the ink is still a wet film, and the flank that faces the lamp shines a little.
    // The shine is gone by the time the brush lifts.
    let film = max(1.0 - dry, 0.0) * smoothstep(2.0, 30.0, s.along) * (1.0 - smoothstep(0.92, 1.0, written));
    let wet = (1.0 - smoothstep(75.0, 300.0, tip - s.along)) * film * film;
    let toward = dot(vec2f(-dir.y, dir.x), vec2f(-0.7071, -0.7071));      // the lamp is up and to the left
    let tilt = a * toward;
    let glint = 0.07 * wet * exp(-(tilt - 0.45) * (tilt - 0.45) / 0.1225) * cover * (0.4 + 0.6 * peak);

    return vec4f(ink * cover + vec3f(0.92, 0.95, 1.0) * glint, cover);
}
```
