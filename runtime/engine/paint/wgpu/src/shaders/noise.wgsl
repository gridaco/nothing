// The seeded permutation and normalized gradients are common to all
// octaves. The two axes of lattice coordinates are shared by entire rows
// and columns. Only the interpolation and accumulation happen per pixel.
fn permutation(start: u32, i: u32) -> u32 {
    return u32(numbers[start+2u+(i & 255u)]);
}

fn noise_corner(start: u32, cell: vec2u, offset: vec2f) -> vec4f {
    let index = permutation(start,permutation(start,cell.x)+cell.y);
    let g = start+258u+8u*index;
    return four(g)*offset.x + four(g+4u)*offset.y;
}

@fragment
fn noise(work: Work) -> @location(0) vec4f {
    let f = filters[work.number];
    let n = u32(numbers[f.start]);
    let fractal = numbers[f.start+1u] != 0.0;
    let size = vec2u(f.output.zw-f.output.xy);
    let p = vec2u(work.at.xy);
    var row = f.start+2306u;
    var sum = vec4f();
    var weight = 1.0;
    for (var i=0u; i<n; i++) {
        let x = triple(row+3u*p.x);
        let y = triple(row+3u*(size.x+p.y));
        let t = vec2f(x.z,y.z);
        let s = t*t*(3.0-2.0*t);
        let a = noise_corner(f.start,vec2u(u32(x.x),u32(y.x)),t);
        let b = noise_corner(f.start,vec2u(u32(x.y),u32(y.x)),t-vec2f(1.0,0.0));
        let c = noise_corner(f.start,vec2u(u32(x.x),u32(y.y)),t-vec2f(0.0,1.0));
        let d = noise_corner(f.start,vec2u(u32(x.y),u32(y.y)),t-1.0);
        let v = mix(mix(a,b,s.x),mix(c,d,s.x),s.y);
        sum += select(abs(v),v,fractal)*weight;
        row += 3u*(size.x+size.y);
        weight *= 0.5;
    }
    return premultiply(select(sum,(sum+1.0)*0.5,fractal));
}
