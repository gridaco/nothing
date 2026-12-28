// Porter-Duff source-over with a blend function on the overlap. The
// operation numbers match nothing_picture::Blend. Inputs are premultiplied.
fn lum(c: vec3f) -> f32 {
    return dot(c, vec3f(0.30, 0.59, 0.11));
}

fn lowest(c: vec3f) -> f32 {
    return min(min(c.r, c.g), c.b);
}

fn highest(c: vec3f) -> f32 {
    return max(max(c.r, c.g), c.b);
}

fn sat(c: vec3f) -> f32 {
    return highest(c) - lowest(c);
}

fn set_sat(c: vec3f, amount: f32) -> vec3f {
    let span = sat(c);
    if span == 0.0 { return vec3f(0.0); }
    return (c - lowest(c)) * (amount / span);
}

// Group colors clip negative components independently. A filter preserves
// luminosity by rescaling around it when a component goes below zero.
fn set_lum(c: vec3f, value: f32, preserve: bool) -> vec3f {
    let r = c + (value - lum(c));
    let low = lowest(r);
    let high = highest(r);
    if preserve && low < 0.0 {
        return value + (r - value) * (value / (value - low));
    }
    if high > 1.0 {
        return value + (r - value) * ((1.0 - value) / (high - value));
    }
    return max(r, vec3f(0.0));
}

fn hard_light(s: vec3f, d: vec3f) -> vec3f {
    return select(1.0 - 2.0 * (1.0 - s) * (1.0 - d), 2.0 * s * d, s <= vec3f(0.5));
}

fn mixed_color(mode: u32, s: vec3f, d: vec3f, preserve: bool) -> vec3f {
    switch mode {
        case 1u: { return s * d; }
        case 2u: { return s + d - s * d; }
        case 3u: { return hard_light(d, s); }
        case 4u: { return min(s, d); }
        case 5u: { return max(s, d); }
        case 6u: {
            let result = min(d / max(1.0 - s, vec3f(1e-12)), vec3f(1.0));
            return select(result, vec3f(0.0), d == vec3f(0.0));
        }
        case 7u: {
            let result = 1.0 - min((1.0 - d) / max(s, vec3f(1e-12)), vec3f(1.0));
            return select(result, vec3f(1.0), d == vec3f(1.0));
        }
        case 8u: { return hard_light(s, d); }
        case 9u: {
            let lift = select(sqrt(d), ((16.0 * d - 12.0) * d + 4.0) * d, d <= vec3f(0.25));
            return d + (2.0 * s - 1.0) * select(lift - d, d * (1.0 - d), s <= vec3f(0.5));
        }
        case 10u: { return abs(s - d); }
        case 11u: { return s + d - 2.0 * s * d; }
        case 12u: { return set_lum(set_sat(s, sat(d)), lum(d), preserve); }
        case 13u: { return set_lum(set_sat(d, sat(s)), lum(d), preserve); }
        case 14u: { return set_lum(s, lum(d), preserve); }
        case 15u: { return set_lum(d, lum(s), preserve); }
        default: { return s; }
    }
}

fn blend_colors(mode: u32, src: vec4f, dst: vec4f, preserve: bool, composite: bool) -> vec4f {
    if mode == 16u { return min(vec4f(1.0), src + dst); }
    if src.a == 0.0 { return select(vec4f(0.0), dst, composite); }
    if dst.a == 0.0 { return src; }
    let s = clamp(src.rgb / src.a, vec3f(0.0), vec3f(1.0));
    let d = clamp(dst.rgb / dst.a, vec3f(0.0), vec3f(1.0));
    let behind = select(0.0, 1.0 - src.a, composite);
    let rgb = src.rgb * (1.0 - dst.a) + dst.rgb * behind
              + src.a * dst.a * mixed_color(mode, s, d, preserve);
    return vec4f(rgb, src.a + dst.a * behind);
}
