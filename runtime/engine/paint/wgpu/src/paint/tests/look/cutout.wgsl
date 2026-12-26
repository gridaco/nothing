// Cut out of paper: one thick, uneven edge around everything on the layer.
// Key `drawing` on every second frame, and it is cut out again each time.
fn effect(p: vec2f, color: vec4f, width: f32, paper: vec4f, drawing: f32) -> vec4f {
    let seed = 17.0 * floor(drawing);
    let shake = 0.25 * width * (vec2f(random(vec2f(seed, 1.0)), random(vec2f(seed, 2.0))) - 0.5);
    let q = p + shake;                                              // set down a little differently
    let out = width * (0.6 + 0.8 * noise(p / 38.0 + seed));         // scissors don't follow the line
    var edge = 0.0;
    for (var i = 0; i < 32; i++) {
        let turn = 6.2832 * f32(i) / 32.0;
        let way = out * vec2f(cos(turn), sin(turn));
        edge = max(edge, max(source(q + way).a, source(q + 0.55 * way).a));
    }
    let inside = source(q);
    let fiber = vec4f(vec3f(0.9 + 0.1 * noise(p / 1.6 + seed)), 1.0);
    return inside + paper * fiber * edge * min(width, 1.0) * (1.0 - inside.a);
}

fn reach(width: f32, paper: vec4f, drawing: f32) -> f32 {
    return 1.6 * width;
}

fn noise(p: vec2f) -> f32 {
    let i = floor(p);
    let t = smoothstep(vec2f(0.0), vec2f(1.0), p - i);
    return mix(mix(random(i), random(i + vec2f(1.0, 0.0)), t.x),
               mix(random(i + vec2f(0.0, 1.0)), random(i + vec2f(1.0, 1.0)), t.x), t.y);
}

fn random(p: vec2f) -> f32 {
    return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453);
}
