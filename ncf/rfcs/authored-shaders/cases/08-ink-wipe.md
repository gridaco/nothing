# 08 — Ink wipe

[Trial notation](../README.md#how-to-read-the-sketches) · Wipe between two shots

Reverse the two shots. Read the matte as arrival times and verify that color management does not change the transition order.

```text
shader ink_wipe : transition;

param matte  : image;                     // when the ink reaches each point: black first, white last
param ink    : color = #101c2c;           // the pigment
param settle : f32 = 0.2 in 0.06..0.5;    // how long a point stays wet, as a share of the transition
param rim    : f32 = 0.35 in 0..2;        // pigment gathered in a line along the front
param soak   : length = 8 in 0..40;       // how far the wet picture is carried along the flow
param grain  : f32 = 0.12 in 0..1;        // pigment caught in the paper while it is wet

const LEAD = 0.06;    // the paper darkens this long before the pigment arrives
const SOFT = 0.03;    // every point takes at least this long to turn

// The second shot is also needed blurred. Only a function or the first
// picture can be blurred, so one line hands the second shot over.
reach soak;
picture arriving = incoming;
picture bled = blur(arriving, soak * 0.5);

fn incoming(p: vec2f) -> vec4f { return to(p); }

// The moment the ink reaches a point, from 0 to 1.
fn arrival(q: vec2f) -> f32 {
    return grey16(sample(matte, clamp(q, vec2f(0.5), box - 0.5) / box));
}

// How much later the ink arrives one unit further on. It points the way the
// front travels, and it is short where the front runs fast.
fn slope(q: vec2f, d: f32) -> vec2f {
    return vec2f(arrival(q + vec2f(d, 0.0)) - arrival(q - vec2f(d, 0.0)),
                 arrival(q + vec2f(0.0, d)) - arrival(q - vec2f(0.0, d))) / (2.0 * d);
}

fn shade(p: vec2f) -> vec4f {
    // The clock starts a little early and runs on after the last point is
    // reached. So the frame is exactly the first shot at 0, and everything
    // has dried to exactly the second shot at 1.
    let clock = mix(-LEAD, 1.0 + settle, progress);
    let age   = clock - arrival(p);                 // how long ago the ink came here; negative means not yet

    let steep  = max(length(slope(p, 1.0)), 1e-6);
    let behind = max(age, 0.0) / steep;             // the same, as a distance behind the front

    // 1. Which shot. The edge is soft where the front runs fast and crisp
    //    where it creeps, and never sharper than one drawn pixel.
    let blur_t  = min(max(SOFT, steep * px), LEAD);
    let reached = smoothstep(-blur_t, blur_t, age);

    // 2. How wet. Full at the front, dry once `settle` has passed.
    let wet   = reached * (1.0 - smoothstep(0.0, settle, age));
    let water = smoothstep(-LEAD, 0.0, age) * (1.0 - reached);    // damp paper ahead of the pigment

    // 3. The wet picture. It is read a little upstream, never further than
    //    `soak`, and not at all where two fronts meet. It is soft and deep
    //    while wet.
    let flow  = slope(p, 6.0);
    let back  = 0.2 * settle * wet;
    let knee  = back / (2.0 * max(soak, 1e-3));
    let carry = flow * back / (dot(flow, flow) + knee * knee + 1e-12);
    let fresh = mix(to(p - carry), bled(p - carry), wet);
    let dense = pow(fresh.rgb, vec3f(1.0 + 0.4 * wet));

    // 4. The pigment. A line of steady width along the front, a wash that
    //    is heavier where the front crept, and grain caught in the paper.
    let line    = rim * wet * exp(-behind / 2.5);
    let deposit = steep / (steep + 0.006);
    let tooth   = fbm(p / 2.5, seed);
    let load    = line + 0.2 * water + wet * (0.3 * deposit + grain * tooth);

    let colour = mix(from(p).rgb, dense, reached) * pow(ink, vec3f(load));
    return vec4f(colour, 1.0);
}
```
