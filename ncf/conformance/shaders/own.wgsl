// Names of the author's own, also for the point and the color.
struct Look { ink: vec4f }
const steps = 4u;
alias Point = vec2<f32>;
var<private> count: u32;

fn counted() -> u32 {
    count += 1u;
    return count;
}

// The counter starts from zero at every point.
fn effect(at: Point, seen: vec4<f32>, 두께: f32) -> vec4<f32> {
    for (var i = 0u; i < steps; i++) {
        _ = counted();
    }
    var look: Look;
    look.ink = vec4f(0.0, 0.0, 0.0, 1.0);
    if count == steps && at.y < 두께 {
        look.ink.g = 1.0;
    }
    return look.ink;
}
