// Spatial steps of a cross-bilateral à trous filter. Never borrow
// coverage or history. Guide discontinuities protect labels and silhouettes.
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var albedo: texture_2d<f32>;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var<uniform> filter_settings: vec4f; // stride, color sensitivity

@fragment
fn fragment(@builtin(position) at: vec4f) -> @location(0) vec4f {
    let p = vec2i(at.xy);
    let center = textureLoad(image, p, 0);
    if center.a < .999 { return center; }
    let base = textureLoad(albedo, p, 0).rgb;
    let normal = textureLoad(normals, p, 0).rgb;
    let last = vec2i(textureDimensions(image)) - 1;
    var total = vec3f(0.);
    var sum = 0.;
    var support = 0.;
    var adjacent = vec3f(0.);
    var brightest = 0.;
    for (var i = -1; i <= 1; i++) {
        for (var j = -1; j <= 1; j++) {
            let q = clamp(p + vec2i(i, j) * i32(filter_settings.x), vec2i(0), last);
            let sample = textureLoad(image, q, 0);
            if sample.a < .999 { continue; }
            let dn = normal - textureLoad(normals, q, 0).rgb;
            let db = base - textureLoad(albedo, q, 0).rgb;
            let dc = (center.rgb - sample.rgb) / (.12 + center.rgb + sample.rgb);
            let kernel = f32((2 - abs(i)) * (2 - abs(j)));
            let agreement = exp2(-24. * dot(db, db) - 14. * dot(dn, dn));
            let weight = kernel * agreement * exp2(-filter_settings.y * dot(dc, dc));
            if (i != 0 || j != 0) && agreement > .5 {
                support += agreement;
                adjacent += agreement * sample.rgb;
                brightest = max(brightest, max(sample.r, max(sample.g, sample.b)));
            }
            total += weight * sample.rgb;
            sum += weight;
        }
    }
    // A lone, very bright return in a smooth patch can dominate all later
    // passes. Require independent neighbours on the same surface. Leave
    // silhouettes, narrow highlights and textured details alone.
    let peak = max(center.r, max(center.g, center.b));
    if filter_settings.x == 1. && support > 4. && peak > .12 + 2. * brightest {
        return vec4f(adjacent / support, center.a);
    }
    return vec4f(total / max(sum, 1e-6), center.a);
}
