// A clustered-dot screen anchored to the full-size footage layer.
// The input and output are linear-light, premultiplied RGBA.
const ink = vec3f(0.0052, 0.0176, 0.0467);     // Midnight blue, #10243d
const paper = vec3f(0.9560, 0.7913, 0.4851);   // Warm stock, #fae6b9
const pitch_px = 8.0;
const screen_angle = 0.296706;                // 17 degrees

fn effect(pixel: vec2<i32>, color: vec4<f32>, amount: f32) -> vec4<f32> {
    if color.a <= 0.0 || amount <= 0.0 { return color; }
    let straight = color.rgb / color.a;
    let luminance = dot(straight, vec3f(0.2126, 0.7152, 0.0722));
    let tone = sqrt(clamp(luminance, 0.0, 1.0));
    let ink_demand = 1.0 - smoothstep(0.055, 0.945, tone);

    let p = vec2f(pixel) + 0.5;
    let axis = vec2f(cos(screen_angle), sin(screen_angle));
    let cross_axis = vec2f(-axis.y, axis.x);
    let frequency = 6.2831853 / pitch_px;
    let phase = frequency * vec2f(dot(p, axis), dot(p, cross_axis));
    // Dots meet at the midtone, leaving paper-colored holes in deep shadows.
    let threshold = 0.5 - 0.25 * (cos(phase.x) + cos(phase.y));
    let slope = 0.25 * frequency * (sin(phase.x) * axis + sin(phase.y) * cross_axis);
    let edge = max(0.012, 0.5 * (abs(slope.x) + abs(slope.y)));
    let printed = smoothstep(threshold - edge, threshold + edge, ink_demand);
    let result = vec4f(mix(paper, ink, printed) * color.a, color.a);
    return mix(color, result, clamp(amount, 0.0, 1.0));
}
