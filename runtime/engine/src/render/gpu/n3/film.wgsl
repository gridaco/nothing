// Film is scene-linear and premultiplied. A drawn, unlit surface is
// already display-referred and bypasses both exposure and the shoulder.
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var artwork: texture_2d<f32>;
struct Film {
    look: vec4f, // exposure gain, keep artwork, output width, height
    offset: vec2f, // N3's current sample measured from the pixel centre
}
@group(0) @binding(2) var<uniform> film: Film;

// The cubic B-spline covers more than one noisy sample even on a grid
// point. Its nonnegative weights preserve coverage and sum to one.
fn cubic(t: f32) -> vec4f {
    let s = 1. - t;
    return vec4f(s*s*s, 4. - 6.*t*t + 3.*t*t*t, 4. - 6.*s*s + 3.*s*s*s, t*t*t) / 6.;
}

// Reconstruct a moving view in premultiplied linear light. Use the exact
// authored grid for Finals and pictures already at the requested size.
fn read(image: texture_2d<f32>, at: vec2f) -> vec4f {
    let size = textureDimensions(image);
    if all(vec2f(size) == film.look.zw) {
        return textureLoad(image, vec2i(at), 0);
    }
    let center = at * vec2f(size) / film.look.zw - .5 - film.offset;
    let low = vec2i(floor(center)) - 1;
    let wx = cubic(fract(center.x));
    let wy = cubic(fract(center.y));
    var result = vec4f(0.);
    for (var y = 0; y < 4; y++) {
        for (var x = 0; x < 4; x++) {
            let p = clamp(low + vec2i(x, y), vec2i(0), vec2i(size) - 1);
            result += textureLoad(image, p, 0) * (wx[x] * wy[y]);
        }
    }
    return result;
}

@fragment
fn fragment(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let lit = read(scene, at.xy);
    var ink = vec4f(0.);
    if film.look.y > 0. { ink = read(artwork, at.xy); }
    // Direct groups have no studio film.look. Their emissive colors, like
    // ink, already describe the light to send to the display.
    if film.look.x < 0. {
        return lit + ink;
    }
    let share = select(ink.a, lit.a, lit.a > 0.);
    let straight = max(lit.rgb / max(share, 1e-7), vec3f(0.)) * film.look.x;
    let excess = max(straight - .7, vec3f(0.));
    let curve = min(straight, vec3f(.7)) + .3 * excess / (.3 + excess);
    return vec4f(curve * share + ink.rgb, lit.a + ink.a);
}
