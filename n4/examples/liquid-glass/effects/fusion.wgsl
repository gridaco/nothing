// Pressed clear glass. The project animates the unblended edge-to-edge gap
// in local pixels. Both the silhouette and its optical surface use this field.
fn fusion_field(local: vec2f, gap: f32) -> vec3f {
    let p = local - vec2f(1.0); // Antialias guard on the enclosing rect.
    let joined = 1.0 - smoothstep(-103.0, 48.0, gap);
    let body_radius = 84.0 + 3.0 * joined;
    let a = p - vec2f(465.0, 207.0);
    let da = length(vec2f(max(abs(a.x) - (181.0 - body_radius), 0.0), a.y)) - body_radius;

    // The droplet fattens slightly as it settles into the longer body. Its
    // horizontal radius stays fixed, so 'gap' continues to be a distance.
    let b = p - vec2f(728.0 + gap, 207.0);
    let radii = vec2f(82.0, 82.0 + 7.0 * joined);
    let scaled = b / radii;
    let k = length(scaled);
    let db = select(-min(radii.x, radii.y),
                    k * (k - 1.0) / max(length(scaled / radii), 0.00001), k > 0.0001);

    // Polynomial smooth union. Two separated faces first develop a continuous
    // meniscus when their raw gap drops below half the fusion radius.
    let fusion_radius = 96.0;
    let w = clamp(0.5 + 0.5 * (db - da) / fusion_radius, 0.0, 1.0);
    let surface = mix(db, da, w) - fusion_radius * w * (1.0 - w);
    return vec3f(da, db, surface);
}

fn glass_band(x: f32, center: f32, sharpness: f32) -> f32 {
    let distance = x - center;
    return exp2(-sharpness * distance * distance);
}

fn backdrop_pixel(local: vec2f, size: vec2f, screen: vec2f) -> vec4f {
    let gap = backdrop_params().x;
    let d = fusion_field(local, gap).z;
    let plate = backdrop_at(vec2f(0.0));
    if d > 34.0 { return plate; }

    let h = 0.7;
    let dx = vec2f(h, 0.0);
    let dy = vec2f(0.0, h);
    let gradient = vec2f(fusion_field(local + dx, gap).z - fusion_field(local - dx, gap).z,
                         fusion_field(local + dy, gap).z - fusion_field(local - dy, gap).z)
                   / (2.0 * h);
    // At the saddle where the bubbles meet, both curvature and refraction
    // flatten. Keep the gradient continuous there, including the pinch frame.
    let n = gradient / max(length(gradient), 0.52);
    let tangent = backdrop_screen_delta(vec2f(-n.y, n.x));
    let screen_n = vec2f(tangent.y, -tangent.x) / max(length(tangent), 0.52);
    let join_amount = 1.0 - smoothstep(-114.0, 116.0, gap);
    let key = normalize(vec2f(-0.59 + 0.55 * join_amount + (658.0 - screen.x) * 0.00091, -0.91));
    let facing = dot(screen_n, key);
    let softbox = pow(max(facing, 0.0), 3.4);
    let floor_light = pow(max(-facing, 0.0), 3.0);

    // Cast and focus light on the plate a few pixels beyond the meniscus.
    // The exact input shows through outside this short falloff.
    var outside = plate;
    if d > -1.0 {
        let shadow_distance = fusion_field(local - vec2f(3.0, 7.5), gap).z;
        let penumbra = 1.0 - smoothstep(-6.0, 23.0, shadow_distance);
        let skirt = 1.0 - smoothstep(17.0, 33.0, d);
        let density = (0.31 * penumbra + 0.09 * glass_band(d, 1.1, 0.12)) * skirt;
        outside = vec4f(outside.rgb * (1.0 - density), outside.a);
        let caustic = floor_light * (0.20 * glass_band(d, 5.5 + 2.9 * floor_light, 0.21)
                                  + 0.055 * glass_band(d, 9.5, 0.045)) * skirt;
        outside = mix(outside, vec4f(1.0, 0.89, 0.65, 1.0), caustic);
        if d >= 0.65 { return outside; }
    }

    // The rolled edge has a steep outer shoulder and a wide, clear face.
    // Bending the live plate also bends features crossing the newly made neck.
    let depth = max(-d, 0.0);
    let t = clamp(depth / 30.0, 0.0, 1.0);
    let slope = 4.0 * sqrt(t) * (1.0 - t) * (1.0 - t);
    let offset = -n * (37.0 * slope);
    var transmitted = backdrop_at(offset);
    if slope > 0.01 {
        let spread = n * (1.45 * slope);
        let red = backdrop_at(offset - spread);
        let blue = backdrop_at(offset + spread);
        transmitted.r = transmitted.a * red.r / max(red.a, 0.00001);
        transmitted.b = transmitted.a * blue.b / max(blue.a, 0.00001);
    }

    // Two soft studio cards, a darker rolled bevel and a fine rear-surface
    // reflection. Each follows the normal of the complete fused contour.
    let dark = glass_band(depth, 3.9, 0.16) * (0.20 + 0.15 * floor_light)
             + glass_band(depth, 12.5, 0.029) * 0.045;
    transmitted = vec4f(transmitted.rgb * (1.0 - dark), transmitted.a);
    let veil = 0.017 + 0.045 * softbox * glass_band(depth, 15.0, 0.007);
    let face = mix(transmitted, vec4f(0.82, 0.91, 0.97, 1.0), veil);
    let grazing = glass_band(depth, 0.5, 0.75) * (0.31 + 0.55 * softbox + 0.31 * floor_light);
    let roll = glass_band(depth, 2.0, 0.32) * (0.16 * softbox + 0.056 * floor_light);
    let secondary = glass_band(depth, 7.2 + 1.8 * softbox, 0.44) * (0.075 + 0.24 * floor_light);
    let silver = mix(vec3f(0.77, 0.89, 1.0), vec3f(1.0, 0.95, 0.85), softbox);
    let glass = mix(face, vec4f(silver, 1.0), clamp(grazing + roll + secondary, 0.0, 0.95));
    return mix(glass, outside, smoothstep(-0.65, 0.65, d));
}
