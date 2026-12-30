// Film is scene-linear and premultiplied. A drawn, unlit surface is
// already display-referred and bypasses both exposure and the shoulder.
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var artwork: texture_2d<f32>;
@group(0) @binding(2) var<uniform> look: vec4f; // exposure gain, keep artwork, output width, height

// Live motion is sampled on a smaller grid. Reconstruct premultiplied
// light before the film curve. Finished pictures use exact texels.
fn read(image: texture_2d<f32>, at: vec2f) -> vec4f {
    let size = textureDimensions(image);
    if all(vec2f(size) == look.zw) {
        return textureLoad(image, vec2i(at), 0);
    }
    let center = at * vec2f(size) / look.zw - .5;
    let low = clamp(vec2i(floor(center)), vec2i(0), vec2i(size) - 1);
    let high = clamp(vec2i(ceil(center)), vec2i(0), vec2i(size) - 1);
    let f = fract(center);
    return mix(
        mix(textureLoad(image, low, 0), textureLoad(image, vec2i(high.x, low.y), 0), f.x),
        mix(textureLoad(image, vec2i(low.x, high.y), 0), textureLoad(image, high, 0), f.x), f.y);
}

@fragment
fn fragment(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let lit = read(scene, at.xy);
    let ink = select(vec4f(0.), read(artwork, at.xy), look.y > 0.);
    let share = select(ink.a, lit.a, lit.a > 0.);
    let straight = max(lit.rgb / max(share, 1e-7), vec3f(0.)) * look.x;
    let excess = max(straight - .7, vec3f(0.));
    let film = min(straight, vec3f(.7)) + .3 * excess / (.3 + excess);
    return vec4f(film * share + ink.rgb, lit.a + ink.a);
}
