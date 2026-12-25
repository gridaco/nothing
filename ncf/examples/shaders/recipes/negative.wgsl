// Turns every color into its opposite, like the negative of a photo.
fn effect(p: vec2f, color: vec4f, amount: f32) -> vec4f {
    // A color comes multiplied by its alpha. Divide by that to get the paint, and
    // multiply again at the end. Otherwise soft edges turn into bright ones.
    let paint = color.rgb / max(color.a, 0.001);
    // The numbers are amounts of light. As in `two-inks.wgsl`, the root is close
    // to what one sees.
    let seen = sqrt(paint);
    let other = 1.0 - seen;
    let mixed = mix(seen, other, amount);
    return vec4f(mixed * mixed * color.a, color.a);
}
