// Colors as light, and as they are stored.

fn to_light(stored: vec4f) -> vec4f {
    if stored.a <= 0.0 {
        return vec4f();
    }
    let color = stored.rgb / stored.a;
    let bright = pow((color + 0.055) / 1.055, vec3f(2.4));
    return vec4f(select(bright, color / 12.92, color <= vec3f(0.04045)) * stored.a, stored.a);
}

fn to_stored(light: vec4f) -> vec4f {
    if light.a <= 0.0 {
        return vec4f();
    }
    let color = max(light.rgb / light.a, vec3f());
    // Written like this, full light stays exactly full.
    let bright = 1.0 + 1.055 * (pow(color, vec3f(1.0 / 2.4)) - 1.0);
    return vec4f(select(bright, color * 12.92, color <= vec3f(0.0031308)) * light.a, light.a);
}
