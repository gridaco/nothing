// An old TV that loses the picture. Every click keys `roll` one whole turn further.
fn effect(p: vec2f, color: vec4f, height: f32, roll: f32, tear: f32, snow: f32, drawing: f32) -> vec4f {
    let seed = vec2f(13.0, 7.0) * floor(drawing);
    let turn = 1.07 * height;                                       // a picture and the dark bar below it
    let y = fract(p.y / turn + roll) * turn;
    let lit = select(1.0, 0.1, y > height);
    let line = random(vec2f(floor(p.y / 9.0), 3.0) + seed);
    let torn = step(0.9, line);
    let slip = tear * (noise(vec2f(p.y / 170.0, 5.0) + seed) - 0.5 + 20.0 * torn * (line - 0.95));
    let q = vec2f(p.x + slip, y);
    let apart = vec2f(0.12 * tear, 0.0);                            // red and blue drift off
    let c = source(q);
    let rgb = vec3f(source(q + apart).r, c.g, source(q - apart).b);
    let speck = pow(random(floor(p / vec2f(7.0, 3.0)) + seed), 7.0);
    return vec4f((rgb + snow * (0.1 + torn) * speck * c.a) * lit, c.a);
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
