//! What the engine asks an author's shader without a device.
use super::{
    Program,
    run::{Bits, Runner, Stop},
};
use crate::soften::light;
use anyhow::{Error, Result};
use nothing_picture::Input;
use wgpu::naga::{Function, Handle};

impl Program {
    /// How far past its box the shader paints, in the units of its points.
    pub fn reach(&self, inputs: &[Input]) -> Result<f32> {
        let Some(reach) = self.reach else {
            return Ok(0.);
        };
        let mut runner = self.runner(reach)?;
        let answer = runner.run(reach, given(inputs).collect(), &mut |_| [0.; 4]);
        let answer = answer.map_err(|stop| self.stopped(reach, stop))?;
        let far = f32::from_bits(answer[0]);
        if !(far.is_finite() && far >= 0.) {
            let words = format!("`reach` gives {far}. A distance is finite and at least 0");
            return Err(self.wrong(reach, words));
        }
        Ok(far)
    }

    fn runner(&self, function: Handle<Function>) -> Result<Runner<'_>> {
        Runner::new(&self.module, &self.info).map_err(|stop| self.stopped(function, stop))
    }

    fn stopped(&self, function: Handle<Function>, stop: Stop) -> Error {
        let name = &self.module.functions[function].name;
        let name = name.as_deref().unwrap_or_default();
        self.wrong(
            function,
            match stop {
                Stop::TooLong => format!("`{name}` takes too long. Maybe a loop in it never ends"),
                Stop::TooLarge => format!("`{name}` works with something that is too large"),
                Stop::TooDeep => format!("`{name}` calls too many functions inside of each other"),
                Stop::Unknown => format!("`{name}` has something in it that can't run here"),
            },
        )
    }
}

/// What the scene says, as the shader gets it. A color is light, multiplied by
/// its alpha.
fn given(inputs: &[Input]) -> impl Iterator<Item = Bits> {
    inputs.iter().map(|input| match input {
        Input::Number(number) => number.to_bits().into(),
        Input::Color(color) => {
            let [red, green, blue, alpha] = light(color);
            let color = [red * alpha, green * alpha, blue * alpha, alpha];
            color.as_slice().into()
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Color, Shader, Shared};

    fn program(text: &str) -> Program {
        let file = "looks/mine.wgsl".into();
        let text = text.to_owned();
        Program::read(Shared::new(Shader { file, text })).unwrap()
    }

    const PLAIN: &str = "fn effect(p: vec2f, color: vec4f) -> vec4f { return color; }\n";

    #[test]
    fn reach_is_asked_with_what_the_scene_says() {
        let program = program(
            "var<private> twice = 2.0;
             fn effect(p: vec2f, color: vec4f, wide: f32, ink: vec4f) -> vec4f { return color; }
             fn reach(wide: f32, ink: vec4f) -> f32 {
                 twice += 1.0;
                 var sum = 0.0;
                 for (var side = 0; side < 4; side++) { sum += ink[side]; }
                 return wide * twice + sum;
             }",
        );
        let half = Color {
            red: 1.,
            green: 0.,
            blue: 0.5,
            alpha: 0.5,
        };
        // A color is light, multiplied by its alpha, and variables begin anew.
        for _ in 0..2 {
            let inputs = [Input::Number(10.), Input::Color(half)];
            let far = program.reach(&inputs).unwrap();
            assert!(
                (far - (30. + 0.5 + 0.5 * 0.214 + 0.5)).abs() < 1e-3,
                "{far}"
            );
        }
    }

    #[test]
    fn a_shader_without_reach_stays_inside() {
        assert_eq!(program(PLAIN).reach(&[]).unwrap(), 0.);
    }

    #[test]
    fn a_distance_is_finite_and_not_below_zero() {
        for (gives, words) in [
            (
                "-1.5",
                "`reach` gives -1.5. A distance is finite and at least 0",
            ),
            (
                "zero() / zero()",
                "`reach` gives NaN. A distance is finite and at least 0",
            ),
            (
                "1.0 / zero()",
                "`reach` gives inf. A distance is finite and at least 0",
            ),
            (
                "forever()",
                "`reach` takes too long. Maybe a loop in it never ends",
            ),
        ] {
            let program = program(&format!(
                "{PLAIN}@must_use\nfn  reach() -> f32 {{ return {gives}; }}
                 fn zero() -> f32 {{ return 0.0; }}
                 fn forever() -> f32 {{ var x = 0.0; loop {{ x += 1.0; }} return x; }}"
            ));
            let error = program.reach(&[]).unwrap_err().to_string();
            assert_eq!(error, format!("looks/mine.wgsl:3:5: {words}"));
        }
    }

    #[test]
    fn a_huge_value_never_takes_the_memory() {
        let list = |many: u32, turns: u32| {
            program(&format!(
                "{PLAIN}fn reach() -> f32 {{
                     var sum = 0.0;
                     for (var x = 0; x < {turns}; x++) {{ sum += pick(x); }}
                     return sum;
                 }}
                 fn pick(x: i32) -> f32 {{ var list: array<f32, {many}>; return list[x]; }}"
            ))
        };
        assert_eq!(list(1000, 10).reach(&[]).unwrap(), 0.);
        for (program, words) in [
            (list(1 << 28, 1), "works with something that is too large"),
            (
                list(1 << 16, 1000),
                "takes too long. Maybe a loop in it never ends",
            ),
        ] {
            let error = program.reach(&[]).unwrap_err().to_string();
            assert_eq!(error, format!("looks/mine.wgsl:2:4: `reach` {words}"));
        }
    }

    #[test]
    fn deep_calls_never_take_the_stack() {
        let nested = |depth: usize| {
            let calls = (0..depth).map(|at| {
                let next = if at + 1 < depth {
                    format!("step_{}(x)", at + 1)
                } else {
                    "x".to_owned()
                };
                format!("fn step_{at}(x: f32) -> f32 {{ return {next}; }}\n")
            });
            let calls: String = calls.collect();
            program(&format!(
                "{PLAIN}{calls}fn reach() -> f32 {{ return step_0(2.0); }}"
            ))
        };
        assert_eq!(nested(90).reach(&[]).unwrap(), 2.);
        let error = nested(2000).reach(&[]).unwrap_err().to_string();
        assert!(error.ends_with("`reach` calls too many functions inside of each other"));
    }
}
