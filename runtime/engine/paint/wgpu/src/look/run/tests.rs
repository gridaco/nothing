//! A card runs the same functions, and it knows nothing of the code here.
use super::*;
use crate::{
    look::{link, tables},
    testing::device,
};
use std::{borrow::Cow, fmt::Write};
use wgpu::{naga, util::DeviceExt};

/// What stands outside of the functions, for all of them.
const SHARED: &str = "
    struct Pair { left: vec2f, right: array<mat2x2f, 2> }
    const TABLE = array<f32, 5>(0.5, 1.5, 2.5, 3.5, 4.5);
    const PAIR = Pair(vec2f(1.0, 2.0), array(mat2x2f(1.0, 2.0, 3.0, 4.0), mat2x2f()));
    const LONG = vec3f(TABLE[1]) + vec3f(1.0, 2.0, 3.0);
    const BARE = array(0.5, -1.5, 2.5, 4.5);
    const ROWS = array(BARE, array(5.0, 6.0, 7.0, 8.0));
    struct Mark { on: bool, ink: vec3f, size: f32, turn: mat2x2f, more: array<bool, 3> }
    const MARKS = array(
        Mark(true, vec3f(1.0, 2.0, 3.0), 4.0, mat2x2f(5.0, 6.0, 7.0, 8.0), array(true, false, true)),
        Mark(),
        Mark(false, vec3f(9.0), 0.5, mat2x2f(), array(false, true, true)),
    );
    var<private> total: f32 = 10.0;
    var<private> empty: array<vec3f, 2>;
    fn add(x: f32) -> f32 { total += x; return total; }
    fn double(x: ptr<function, f32>) { *x *= 2.0; }
    fn change(x: ptr<private, f32>) { *x += 0.25; }
    fn early(x: f32) -> f32 { if x > 0.0 { return 1.0; } return -1.0; }
    fn nothing_to_say(x: f32) { if x > 100.0 { return; } total += 1.0; }
    fn whole(m: mat2x2f) -> vec4f { return vec4f(m[0], m[1]); }
    fn pick(at: u32) -> f32 { return BARE[at % 4u]; }
    fn give() -> array<f32, 4> { return BARE; }
    fn take(list: array<f32, 4>, at: u32) -> f32 { return list[at % 4u]; }
";

/// Each is a `vec4f`, and close to what the card says.
const NUMBERS: &[&str] = &[
    "a + b",
    "a - b * 2.0",
    "a * b / 3.0",
    "1.0 / a",
    "a % b",
    "-a",
    "abs(a)",
    "min(a, b)",
    "max(a, b)",
    "clamp(a, vec4f(-1.0), vec4f(1.0))",
    "saturate(a)",
    "sign(vec4f(a.xy, 0.0, -0.0))",
    "cos(a)",
    "cosh(a)",
    "sin(a)",
    "sinh(a)",
    "tan(a)",
    "tanh(a)",
    "acos(a / 3.0)",
    "asin(a / 3.0)",
    "atan(a)",
    "atan2(a, b)",
    "asinh(a)",
    "acosh(1.0 + abs(a))",
    "atanh(a / 3.0)",
    "radians(a * 100.0)",
    "degrees(a)",
    "ceil(a)",
    "floor(a)",
    "round(vec4f(0.5, 1.5, -2.5, a.x))",
    "fract(a)",
    "trunc(a)",
    "modf(a).fract + 10.0 * modf(a).whole",
    "vec4f(modf(a.z).fract, modf(a.z).whole, 0.0, 0.0)",
    "frexp(a * 100.0).fract",
    "ldexp(a, i.xxyx)",
    "exp(a)",
    "exp2(a)",
    "log(abs(a))",
    "log2(abs(a))",
    "pow(abs(a), b)",
    "sqrt(abs(a))",
    "inverseSqrt(abs(a))",
    "fma(a, b, a)",
    "mix(a, b, 0.25)",
    "mix(a, b, abs(a) / 3.0)",
    "step(a, b)",
    "smoothstep(vec4f(-2.0), vec4f(3.0), a)",
    "vec4f(dot(a, b), dot(a.xy, b.xy), length(a), length(a.y))",
    "vec4f(distance(a, b), distance(a.x, b.x), 0.0, 0.0)",
    "normalize(a)",
    "vec4f(cross(a.xyz, b.xyz), 1.0)",
    "faceForward(a, b, a) + faceForward(b, a, -b)",
    "reflect(a, normalize(b))",
    "vec4f(refract(normalize(a.xy), normalize(b.xy), 0.7), refract(normalize(a.xy), b.xy, 9.0))",
    "quantizeToF16(vec4f(a.x, a.y * 1.0e-5, a.z * 1.0e-7, a.w * 1.0e4))",
    // Matrices.
    "whole(mat2x2f(a.xy, b.xy) * mat2x2f(b.zw, a.zw))",
    "whole(mat2x2f(a.x, a.y, b.x, b.y))",
    "vec4f(mat2x3f(a.xyz, b.xyz) * a.xy, 0.0)",
    "vec4f(a.xyz * mat2x3f(a.xyz, b.xyz), 0.0, 1.0)",
    "vec4f((mat3x2f(a.xy, b.xy, a.zw) * mat2x3f(a.xyz, b.xyz))[1], 0.0, 1.0)",
    "whole(mat2x2f(a.xy, b.xy) * 2.0 + mat2x2f(b.xy, a.xy) - 3.0 * mat2x2f(a.zw, a.zw))",
    "vec4f(transpose(mat2x3f(a.xyz, b.xyz))[2], 0.0, 0.0)",
    "vec4f(determinant(mat2x2f(a.xy, b.xy)), determinant(mat3x3f(a.xyz, b.xyz, a.wzy)), 0.0, 0.0)",
    "vec4f(determinant(mat4x4f(a, b, a.wxyz, vec4f(1.0, 2.0, 0.5, -1.0))))",
    // Picking, putting together, turning into something else.
    "a.wzyx",
    "vec4f(a.zz, b.yx)",
    "vec4f(a.xyz.zyx, b[2])",
    "vec4f(a[i.z], a[u.x % 4u], 0.0, 0.0)",
    "vec4f(TABLE[u.x % 5u], TABLE[2], LONG.xy)",
    "vec4f(PAIR.left, PAIR.right[0][1])",
    "vec4f(empty[1], total)",
    "select(a, b, a < b)",
    "select(a, b, a.x < b.x)",
    "vec4f(i)",
    "vec4f(u)",
    "vec4f(a < b)",
    "vec4f(f32(i.x), f32(u.x), f32(true), f32(a.x < 0.0))",
    "bitcast<vec4f>(bitcast<vec4u>(a) + 1u)",
    "vec4f(bitcast<f32>(1065353216), bitcast<f32>(1073741824u), 0.0, 0.0)",
    "unpack4x8snorm(0x7f80ff01u)",
    "unpack4x8unorm(0x7f80ff01u)",
    "vec4f(unpack2x16snorm(0x7fff8001u), unpack2x16unorm(0x7fff8001u))",
    "4.0e4 + 4.0e4 * vec4f(unpack2x16snorm(0x80008001u), 0.0, 0.0)",
    "vec4f(unpack2x16float(0x3c00c000u), unpack2x16float(0x00010400u) * 1.0e4)",
];

/// Each is a `vec4u`, and the same to the last bit.
const BITS: &[&str] = &[
    "vec4u(i + j)",
    "vec4u(i - j)",
    "vec4u(i * j)",
    "vec4u(i / j)",
    "vec4u(i % j)",
    "vec4u(i / i.zzzz) + vec4u(i % i.zzzz)",
    "u + v",
    "u - v",
    "u * v",
    "u / v",
    "u % v",
    "u / u.zzzz + u % u.zzzz",
    "u & v",
    "u | v",
    "u ^ v",
    "~u",
    "u << v",
    "u >> v",
    "vec4u(i >> v)",
    "vec4u(i << v)",
    "vec4u(-i)",
    "vec4u(abs(i)) + abs(u)",
    "vec4u(min(i, j)) + min(u, v)",
    "vec4u(max(i, j)) + max(u, v)",
    "vec4u(clamp(i, vec4i(-5), vec4i(5))) + clamp(u, vec4u(4u), vec4u(9u))",
    "vec4u(sign(i))",
    "vec4u(vec2u(u32(dot(i, j)), dot(u, v)), 0u, 0u)",
    "vec4u(i < j) + 2u * vec4u(i <= j) + 4u * vec4u(i > j) + 8u * vec4u(i >= j)",
    "vec4u(u < v) + 2u * vec4u(u <= v) + 4u * vec4u(u > v) + 8u * vec4u(u >= v)",
    "vec4u(a < b) + 2u * vec4u(a <= b) + 4u * vec4u(a > b) + 8u * vec4u(a >= b)",
    "vec4u(i == j) + 2u * vec4u(i != j) + 4u * vec4u(a == a) + 8u * vec4u(a != b)",
    "vec4u(!(a < b)) + 2u * vec4u((a < b) & (i < j)) + 4u * vec4u((a < b) | (i < j))",
    "vec4u(u32(all(a < b)), u32(any(a < b)), u32(all(a == a)), u32(any(a != a)))",
    "vec4u(u32(a.x < 0.0 && b.x > 0.0), u32(a.x < 0.0 || b.x > 0.0), u32(!(a.x < 0.0)), 0u)",
    "vec4u(vec4i(a * 10.0))",
    "vec4u(abs(a) * 10.0)",
    "vec4u(vec4i(vec4<bool>(a)))",
    "vec4u(vec4<bool>(i)) + vec4u(vec4<bool>(u))",
    "bitcast<vec4u>(i)",
    "countTrailingZeros(u)",
    "countLeadingZeros(u)",
    "countOneBits(u) + vec4u(countOneBits(i))",
    "reverseBits(u)",
    "firstTrailingBit(u)",
    "firstLeadingBit(u)",
    "vec4u(firstLeadingBit(i))",
    "extractBits(u, 3u, 7u) + extractBits(u, 0u, 32u) + extractBits(u, v.w - 1u, v.x * 3u)",
    "vec4u(extractBits(i, 2u, 5u))",
    "vec4u(extractBits(i, u.x, v.x))",
    "vec4u(extractBits(i, u.x, u.z))",
    "insertBits(u, v, 3u, 7u) + insertBits(u, v, 0u, 32u) + insertBits(u, v, v.w + 1u, 1u)",
    "vec4u(frexp(a * 100.0).exp)",
    // None of these lies in the middle of two steps. A card can round either way there.
    "vec4u(pack4x8snorm(a), pack4x8unorm(a * 0.5), pack2x16snorm(a.xy), pack2x16unorm(a.xz * 0.35))",
    "vec4u(pack2x16float(vec2f(1.0, -2.0)), pack2x16float(vec2f(65504.0, 6.0e-8)), 0u, 0u)",
    "vec4u(pack4xU8(u), pack4xI8(i), pack4xU8Clamp(u), pack4xI8Clamp(i))",
    "unpack4xU8(0x7f80ff01u) + vec4u(unpack4xI8(0x7f80ff01u))",
    "vec4u(dot4U8Packed(0x7f80ff01u, 0x02030405u), u32(dot4I8Packed(0x7f80ff01u, 0x02030405u)), 0u, 0u)",
];

/// Whole bodies, each with a `vec4f` in the end.
const BODIES: &[&str] = &[
    // Loops in all their forms.
    "var sum = 0.0; for (var n = 0; n < 5; n++) { if n == 3 { continue; } sum += f32(n); }
     return vec4f(sum);",
    "var n = 0; while n < 7 { n += 2; if n == 6 { break; } } return vec4f(f32(n));",
    "var n = 0.0; loop { n += 1.0; if n < 3.0 { continue; } n += 10.0;
     continuing { n += 0.5; break if n > 30.0; } } return vec4f(n);",
    "for (var y = 0; y < 3; y++) { for (var x = 0; x < 3; x++) {
     if x * y == 2 { return vec4f(f32(x), f32(y), 0.0, 0.0); } } } return a;",
    "var sum = a; for (var n = 0u; n < 3u; n++) { switch n { case 0u: { sum += b; }
     case 1u: { continue; } default: { break; } } sum *= 2.0; } return sum;",
    // Switches.
    "switch i.x { case 1, 7: { return a; } case 2: { return b; } default: { return a + b; } }",
    "var x = 0.0; switch u.x { case 5u: { x = 1.0; } case 9u, default: { x = 2.0; } } return vec4f(x);",
    "var x = 0.0; switch u.x { default: { x = 2.0; } case 7u: { x = 3.0; if b.x > 0.0 { break; } x = 4.0; } }
     return vec4f(x);",
    // Variables and pointers to them, or to a part.
    "var x = a.x; double(&x); double(&x); change(&total); return vec4f(x, total, 0.0, 0.0);",
    "var list = array<vec2f, 3>(a.xy, b.xy, a.zw); list[1].y = 5.0; list[u.x % 3u] += vec2f(1.0);
     let part = &list[2]; (*part).x = 7.0; let copy = list; list[2] = vec2f();
     return vec4f(list[1], copy[2]);",
    "var pair: Pair; pair.left = a.xy; pair.right[1][0] = b.xy; pair.right[1][1].y = 3.0;
     let m = pair.right[1]; return vec4f(pair.left, 0.0, 0.0) + whole(m) + whole(pair.right[0]);",
    "var m = mat3x2f(); m[1] = a.xy; m[2].x = 4.0; m *= 2.0; return vec4f(m[1], m[2]);",
    "var c = a; c.y = 2.0; c[2] = 3.0; c[u.x % 4u] = 9.0; c.x += 1.0; return c;",
    // Past the end is the last one.
    "var list = array<f32, 3>(1.0, 2.0, 3.0); list[u.w] = 5.0; return vec4f(list[2], list[i.w], 0.0, 0.0);",
    // Lists that never change, wherever they stand.
    "let list = array(1.5, 2.5, 3.5); var copy = BARE; copy[u.x % 4u] += a.x;
     return vec4f(list[u.y % 3u], copy[u.x % 4u], BARE[u.x % 4u], pick(2u) + BARE[1]);",
    "let row = ROWS[u.x % 2u]; let both = array(TABLE, TABLE, array(a.x, a.y, a.z, a.w, 1.0));
     return vec4f(row[u.y % 4u], both[u.x % 3u][1], ROWS[1][u.x % 4u], ROWS[0][2]);",
    "let pairs = array(Pair(vec2f(1.0), array(mat2x2f(), mat2x2f(1.0, 2.0, 3.0, 4.0))), PAIR);
     if a.x > 0.0 { let nobody_asks = array(9.0, 9.5); return whole(pairs[u.x % 2u].right[1]) + pairs[0].left.xyxy; }
     return vec4f(take(BARE, u.x), give()[u.x % 4u], take(array(a.x, a.x, 1.0, 2.0), 1u), 0.0);",
    "var list = array<vec3f, 5>(); list[u.x % 5u].y = 2.0; let zeros = array<vec2f, 3>();
     return vec4f(list[u.x % 5u], zeros[u.x % 3u].x);",
    "let mark = MARKS[u.x % 3u]; let marks = array(mark, MARKS[2]);
     return vec4f(f32(mark.on), mark.ink[u.y % 3u], mark.size, mark.turn[1].x)
         + vec4f(MARKS[u.x % 3u].ink, f32(marks[u.x % 2u].more[u.y % 3u]));",
    // Written by index.
    "var pair = PAIR; pair.left[u.x % 2u] = a.x; pair.right[u.x % 2u][u.y % 2u] = b.xy;
     pair.right[u.y % 2u][u.x % 2u][u.y % 2u] *= 5.0;
     return vec4f(pair.left, pair.right[0][1].x, pair.right[1][0].y);",
    "var marks = array(MARKS[0], MARKS[2]); marks[u.x % 2u].more[u.y % 3u] = true;
     marks[u.x % 2u].ink[u.x % 3u] = a.x; marks[1].turn[u.x % 2u] = b.xy;
     return vec4f(marks[1].ink.xy, marks[1].turn[1].y, f32(marks[1].more[0]));",
    "var pair = Pair();
     for (var k = 0u; k < u.x; k++) { pair.right[k % 2u][k % 2u][k / 4u] += f32(k); }
     return vec4f(pair.right[0][0], pair.right[1][1]);",
    "var turn = mat4x4f(); turn[u.x] = a; turn[u.y][u.x] = b.y; turn[u.x % 4u][u.x % 3u] = b.x;
     var k = u.x % 3u; let one = &turn[k]; k = 0u; (*one)[u.y % 4u] = a.z;
     return turn[0] + turn[1] * 10.0 + turn[2] + turn[3] * 100.0;",
    // Small matrices.
    "var mark = MARKS[0]; mark.turn = mat2x2f(a.xy, b.xy); mark.turn *= 2.0; var pair = PAIR;
     pair.right[1] = mark.turn; return vec4f(mark.turn[0], pair.right[u.x % 2u][u.x % 2u]);",
    "var pair = PAIR; pair.right[0][u.x].x *= 2.0;
     return vec4f(pair.right[0][u.x], pair.right[0][i.y]) + pair.right[u.y % 2u][0].xyxy;",
    "let pairs = array(PAIR, Pair(a.xy, array(mat2x2f(a.xy, b.xy), mat2x2f(b.zw, a.zw))));
     return vec4f(pairs[u.x % 2u].right[u.y % 2u][1], pairs[u.y % 2u].right[0][u.x % 2u]);",
    // Order and early ends.
    "let x = add(1.0) * 100.0 + add(2.0); return vec4f(x, total, early(a.x), early(a.y));",
    "nothing_to_say(a.x); nothing_to_say(1000.0); return vec4f(total);",
    "var n = 0.0; { var n = 5.0; n += 1.0; total = n; } return vec4f(n, total, 0.0, 0.0);",
    "let safe = i.z != 0 && 10 / i.z > 1; return vec4f(select(1.0, 2.0, safe));",
];

/// The inputs of every function, as bits.
const INPUTS: [[f64; 4]; 6] = [
    [0.3, -1.7, 2.5, 0.9],
    [1.2, 0.4, -0.6, 3.],
    [7., -9., 0., 100_000.],
    [3., -4., 5., -1.],
    [7., 4_294_967_280., 0., 12_345.],
    [3., 2., 5., 31.],
];

fn inputs() -> Vec<Bits> {
    let bits = |(at, numbers): (usize, &[f64; 4])| {
        numbers
            .iter()
            .map(|&number| match at {
                0 | 1 => (number as f32).to_bits(),
                2 | 3 => number as i32 as u32,
                _ => number as u32,
            })
            .collect()
    };
    INPUTS.iter().enumerate().map(bits).collect()
}

const FORM: &str = "(a: vec4f, b: vec4f, i: vec4i, j: vec4i, u: vec4u, v: vec4u)";

/// One function for each, and what it is.
fn cases() -> (String, Vec<&'static str>) {
    let mut text = SHARED.to_owned();
    let numbers = NUMBERS.iter().map(|it| (*it, "vec4f", true));
    let bits = BITS.iter().map(|it| (*it, "vec4u", true));
    let bodies = BODIES.iter().map(|it| (*it, "vec4f", false));
    let mut names = Vec::new();
    for (case, result, is_plain) in numbers.chain(bits).chain(bodies) {
        let _ = write!(text, "\nfn case_{}{FORM} -> {result} {{ ", names.len());
        let _ = match is_plain {
            true => write!(text, "return {case}; }}"),
            false => write!(text, "{case} }}"),
        };
        names.push(case);
    }
    (text, names)
}

/// What the card says about each.
fn on_a_card(text: &str, count: usize) -> Vec<[u32; 4]> {
    let mut text = format!(
        "{text}
         struct In {{ a: vec4f, b: vec4f, i: vec4i, j: vec4i, u: vec4u, v: vec4u }}
         @group(0) @binding(0) var<storage, read> given: In;
         @group(0) @binding(1) var<storage, read_write> results: array<vec4u>;
         @compute @workgroup_size(1) fn all_of_them() {{
         let a = given.a; let b = given.b; let i = given.i;
         let j = given.j; let u = given.u; let v = given.v;"
    );
    for at in 0..count {
        let _ = write!(
            text,
            "total = 10.0; results[{at}] = bitcast<vec4u>(case_{at}(a, b, i, j, u, v));"
        );
    }
    text += "}";
    // Tables are taken out before a card gets the functions of an author, and
    // Windows gets them in its own way.
    let (mut module, info) = checked(&text);
    tables::take_out(&mut module, &info);
    let (device, queue) = device();
    let backend = device.adapter_info().backend;
    if backend == wgpu::Backend::Dx12 {
        let info = validated(&module);
        link::fit(&mut module, &info, backend);
    }
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Naga(Cow::Owned(module)),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: None,
        compilation_options: Default::default(),
        cache: None,
    });
    let given: Vec<u32> = inputs().iter().flat_map(|input| input.to_vec()).collect();
    let given = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: None,
        contents: bytemuck::cast_slice(&given),
        usage: wgpu::BufferUsages::STORAGE,
    });
    let buffer = |usage| {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: count as u64 * 16,
            usage,
            mapped_at_creation: false,
        })
    };
    let results = buffer(wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC);
    let read = buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST);
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: given.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: results.as_entire_binding(),
            },
        ],
    });
    let mut commands = device.create_command_encoder(&Default::default());
    {
        let mut pass = commands.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(1, 1, 1);
    }
    commands.copy_buffer_to_buffer(&results, 0, &read, 0, None);
    queue.submit([commands.finish()]);
    read.map_async(wgpu::MapMode::Read, .., |result| result.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let view = read.get_mapped_range(..).unwrap();
    bytemuck::pod_collect_to_vec(&view)
}

fn checked(text: &str) -> (Module, ModuleInfo) {
    let module = naga::front::wgsl::parse_str(text).unwrap();
    let info = validated(&module);
    (module, info)
}

fn validated(module: &Module) -> ModuleInfo {
    let flags = naga::valid::ValidationFlags::all();
    let mut validator = naga::valid::Validator::new(flags, naga::valid::Capabilities::empty());
    validator.validate(module).unwrap()
}

/// What each of the functions gives here.
fn here(module: &Module, info: &ModuleInfo, count: usize) -> Vec<[u32; 4]> {
    let ours = Found::default();
    let mut runner = Runner::new(module, info, &ours).unwrap();
    let numbers = (0..count).map(|at| {
        let function = function(module, &format!("case_{at}"));
        let given = runner.run(function, inputs(), &mut |_, _| Bits::zeros(4));
        given.unwrap()[..].try_into().unwrap()
    });
    numbers.collect()
}

fn function(module: &Module, name: &str) -> Handle<Function> {
    let mut functions = module.functions.iter();
    let named = |function: &Function| function.name.as_deref() == Some(name);
    functions.find(|(_, function)| named(function)).unwrap().0
}

#[test]
fn functions_give_what_they_give_on_a_card() {
    let (text, cases) = cases();
    let (module, info) = checked(&text);
    let here = here(&module, &info, cases.len());
    let card = on_a_card(&text, cases.len());
    let mut wrong = String::new();
    for (case, (here, card)) in cases.iter().zip(here.into_iter().zip(card)) {
        if BITS.contains(case) {
            if here != card {
                let _ = writeln!(wrong, "{case}\n  here {here:?}\n  card {card:?}");
            }
            continue;
        }
        let (here, card) = (here.map(f32::from_bits), card.map(f32::from_bits));
        let is_close = |(here, card): (&f32, &f32)| {
            here == card || (here - card).abs() <= 1e-3 * here.abs().max(0.1)
        };
        if !here.iter().zip(&card).all(is_close) {
            let _ = writeln!(wrong, "{case}\n  here {here:?}\n  card {card:?}");
        }
    }
    assert!(wrong.is_empty(), "{wrong}");
}

/// A device gets them as it needs them, see `link::fit`. That changes no number.
#[test]
fn functions_give_the_same_for_every_device() {
    let (text, cases) = cases();
    let (module, info) = checked(&text);
    let plain = here(&module, &info, cases.len());
    for backend in [wgpu::Backend::Metal, wgpu::Backend::Dx12] {
        let mut module = module.clone();
        link::fit(&mut module, &info, backend);
        let fitted = here(&module, &validated(&module), cases.len());
        for (case, (plain, fitted)) in cases.iter().zip(plain.iter().zip(fitted)) {
            assert_eq!(*plain, fitted, "{backend}: {case}");
        }
    }
}
