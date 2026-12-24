// Bends a reflection sideways, the way small waves do. The picture stands on
// the waterline, 150 units down, and is seen upside down in the water.
// Key `phase` to move the waves. A shader has no clock of its own.
fn effect(p: vec2f, color: vec4f, height: f32, phase: f32) -> vec4f {
    // Waves that come toward us look longer and higher.
    let near = (150.0 - p.y) / 150.0;
    let wave = sin(phase - 34.0 * log(near + 0.2));
    return source(p + vec2f(height * near * wave, 0.0));
}

// A bent line can leave the picture by the height of a wave.
fn reach(height: f32, phase: f32) -> f32 {
    return height;
}
