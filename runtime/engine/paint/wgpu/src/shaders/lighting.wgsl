// Sobel differences across the available rows and columns of the output.
// On a border the one-sided difference counts twice. A one-pixel dimension
// has zero slope along that axis.
fn slope(f: Filter, p: vec2i, along_axis: vec2i) -> f32 {
    let lo = max(p-along_axis,f.output.xy);
    let hi = min(p+along_axis,f.output.zw-vec2i(1));
    let span = hi-lo;
    if all(span == vec2i()) { return 0.0; }
    var sum = 0.0;
    var weight = 0.0;
    for (var i = -1; i<=1; i++) {
        let d = i*along_axis.yx;
        if inside(f.output,p+d) {
            let w = select(1.0,2.0,i==0);
            weight += w;
            sum += w*(read_first(f,hi+d).a-read_first(f,lo+d).a);
        }
    }
    return 2.0*sum/(weight*f32(span.x+span.y));
}

fn unit(v: vec3f) -> vec3f {
    return v/max(length(v),1e-20);
}

@fragment
fn lighting(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let p = position(work);
    let scale = pair(f.start);
    let origin = pair(f.start+2u);
    let color = triple(f.start+4u);
    let height = numbers[f.start+7u];
    let reflection = pair(f.start+8u);
    let kind = numbers[f.start+11u];
    let gradient = vec2f(slope(f,p,vec2i(1,0)),slope(f,p,vec2i(0,1)));
    let normal = unit(vec3f(-height*scale*gradient,1.0));
    var light = triple(f.start+12u);
    var strength = reflection.x;
    if kind != 0.0 {
        let surface = vec3f((vec2f(p)-origin)/scale, read_first(f,p).a*height);
        let ray = light-surface;
        light = unit(ray);
        if kind == 2.0 {
            let axis = triple(f.start+15u);
            let cosine = -dot(light,axis);
            let exponent = numbers[f.start+18u];
            let cone = numbers[f.start+19u];
            strength *= select(0.0,pow(max(0.0,cosine),exponent),cosine>0.0);
            if cone > -1.0 {
                let rate = length((cosine*light.xy+axis.xy)/scale)/max(length(ray),1e-20);
                strength *= saturate((cosine-cone)/max(rate,1e-20)+0.5);
            }
        }
    }
    if numbers[f.start+10u] == 0.0 {
        return vec4f(saturate(color*(strength*dot(normal,light))),1.0);
    }
    let halfway = unit(light+vec3f(0.0,0.0,1.0));
    var amount = 1.0;
    if reflection.y != 0.0 {
        amount = pow(max(0.0,dot(normal,halfway)),reflection.y);
    }
    let rgb = saturate(color*(strength*amount));
    return vec4f(rgb,highest(rgb));
}
