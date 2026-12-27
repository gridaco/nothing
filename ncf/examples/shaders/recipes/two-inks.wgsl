// Prints a picture in two inks. What looks dark takes one, what looks light the
// other.
fn effect(p: vec2f, color: vec4f, dark: vec4f, light: vec4f) -> vec4f {
    // Eyes see green best and blue least. This is an amount of light, and half
    // of that still looks quite bright. Its square root is close to what one sees.
    let amount = dot(color.rgb, vec3f(0.2126, 0.7152, 0.0722));
    let bright = sqrt(amount / max(color.a, 0.001));
    return mix(dark, light, smoothstep(0.35, 0.95, bright)) * color.a;
}
