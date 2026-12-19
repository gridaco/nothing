# 05 — Film grain

[Trial notation](../README.md#how-to-read-the-sketches) · Enlarge a held frame of grain

Seek away and back. Compare the same seed and source frame at delivery scale, then change just the seed.

```text
shader stock : filter;

param size    : length = 0.5 in 0.3..1.2;   // width of one cell of the film, in pixels of the export
param enlarge : f32    = 1 in 1..16;        // how far the picture has been blown up
param about   : point  = (640, 360);        // the point that stayed put while it grew
param gate    : i32    = 0;                 // the frame of film in the gate; a held frame keeps its number
reach 1.75 * size * enlarge + 1.2 * px + 2.6;   // a grain reads the picture at its own centre

const GRAINS = 16;      // most crystals one cell of the film can hold
const FULL   = 5.5;     // crystals a cell holds on average where the film is black
const DOSE   = 1.38;    // one over the share of a cell that one crystal covers on average
const ROUGH  = 0.5;     // how far a crystal's outline strays from a circle, in cells
const DEEP   = 0.5;     // how far out of focus the deepest crystal lies, in cells
const SOFT   = 1.3;     // softness of the print, in pixels of the export
const VEIL   = 0.97;    // the clearest the film gets; a few crystals always develop
const INK    = vec3f(0.050, 0.047, 0.055);  // the black of the print, as display values
const PAPER  = vec3f(0.985, 0.972, 0.945);  // and its white

// What this stock makes of the light at one point of the picture: a grey from 0 to 1.
// It sees blue best and no red, so haze prints light and foliage dark.
fn tone(at: vec2f) -> f32 {
    let light = unpremul(source(at)).rgb;
    let grey = encode_rec709(vec3f(dot(light, vec3f(0.0, 0.3, 0.7)))).x;
    let x = clamp((grey - 0.06) / 0.80, 0.0001, 1.0);
    return VEIL * mix(x, x * x * (3.0 - 2.0 * x), 0.7);
}

// The share of a pixel that one grain covers. d is the distance to the centre
// of the grain, r its radius, w half the width of the pixel's soft edge.
// Summed over the film it is the grain's own area, whatever the pixel's size.
fn cover(d: f32, r: f32, w: f32) -> f32 {
    let inner = sqrt(max(r * r - 0.2 * w * w, w * w)) - w;
    let peak = min(1.0, r * r / (1.2 * w * w));
    return peak * (1.0 - smoothstep(inner, inner + 2.0 * w, d));
}

fn shade(p: vec2f) -> vec4f {
    // Where this pixel looks on the frame of film, and how soft its edge is there.
    // px is 1 in the export and 2 in a half-size preview, so a preview pixel
    // gathers the same grains over a wider patch.
    let straight = about + (delivery(p) - about) / enlarge;
    let w = length(vec2f(0.6 * px, SOFT)) / enlarge;
    let widest = length(vec2f(w, DEEP * size));

    // No crystal is round. Bending the film a little under the pixel gives each one its own outline.
    let q = straight / size * 0.9 + 9.7 * f32(gate);
    let film = straight + ROUGH * size * (vec2f(fbm(q, seed), fbm(q + 31.7, seed)) - 0.5) * 2.0;

    var clear = 1.0;                                // the share of the pixel no grain covers
    let far = max(0.75 * size + widest, 2.0 * widest);
    let first = floor((film - far) / size);
    let last = floor((film + far) / size);
    for (var j = first.y; j <= last.y; j += 1.0) {
        for (var i = first.x; i <= last.x; i += 1.0) {
            var need = 0.0;                         // how dark it must be for the next crystal to stay
            for (var k = 0; k < GRAINS; k++) {
                // Every number a crystal has comes from its cell, its place in the cell and the frame in the gate.
                let id = vec3f(i, j, f32(k) + 16.0 * f32(gate));
                need -= log(1.0 - hash(id, seed));
                if need > FULL { break; }
                let centre = (vec2f(i, j) + vec2f(hash(id, seed + 1.0), hash(id, seed + 2.0))) * size;
                let seen = about + (centre - about) * enlarge;      // where that centre is on the export
                if need < -DOSE * log(tone(p + seen - delivery(p))) {
                    let r = size * 0.26 * exp(1.05 * hash(id, seed + 3.0));
                    let depth = hash(id, seed + 4.0);
                    let blur = length(vec2f(w, DEEP * size * depth * depth));
                    clear *= 1.0 - cover(distance(film, centre), r, blur);
                }
            }
        }
    }

    // Darker than every crystal together: the grains have fused.
    let v = clear * min(1.0, tone(p) / exp(-FULL / DOSE));
    return vec4f(decode_rec709(mix(INK, PAPER, v)), 1.0);
}
```
