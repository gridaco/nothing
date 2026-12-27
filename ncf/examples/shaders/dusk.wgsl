// Turns a day into a night. Everything gets darker and takes the color of the
// night. What is almost white, such as a lamp in a window, keeps its light.
fn effect(p: vec2f, color: vec4f, amount: f32, night: vec4f) -> vec4f {
    let light = dot(color.rgb, vec3f(0.2126, 0.7152, 0.0722));
    let dark = 0.5 * mix(color.rgb, vec3f(light), 0.6) * night.rgb;
    let lamp = smoothstep(0.70, 0.75, light);
    return vec4f(mix(color.rgb, mix(dark, color.rgb, lamp), amount), color.a);
}
