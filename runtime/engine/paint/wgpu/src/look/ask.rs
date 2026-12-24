//! What the engine asks an author's shader before a graphics card runs it.
use super::{
    Program,
    read::Reach,
    run::{Bits, Runner, Stop},
    stop,
};
use crate::{shader::Mistake, soften::light};
use nothing_picture::Input;
use wgpu::naga::{Function, Handle};

/// What a shader takes for one point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Cost {
    /// See [`stop::MOST`].
    pub(super) steps: u32,
    /// How often it reads the picture. That isn't among the steps.
    pub(super) reads: u32,
}

impl Cost {
    /// How much of [`stop::MOST`] it takes.
    pub(super) fn all(self) -> u32 {
        self.steps + self.reads * stop::READ
    }
}

/// See-through, white, and something between.
const COLORS: [[f32; 4]; 3] = [[0.; 4], [1.; 4], [0.5, 0.25, 0., 0.5]];

impl Program {
    /// How far past its box the shader paints, in the units of its points.
    pub fn reach(&self, inputs: &[Input]) -> Result<f32, Mistake> {
        let Some(Reach { function, takes }) = &self.reach else {
            return Ok(0.);
        };
        let reach = *function;
        let mut runner = self.runner(reach)?;
        let inputs = takes.iter().map(|&control| given(&inputs[control]));
        let answer = runner.run(reach, inputs.collect(), &mut |_| [0.; 4]);
        let answer = answer.and_then(|answer| match runner.variable(self.left) {
            0 => Err(Stop::TooLong),
            _ => Ok(answer),
        });
        let answer = answer.map_err(|stop| self.stopped(reach, stop))?;
        let far = f32::from_bits(answer[0]);
        if !(far.is_finite() && far >= 0.) {
            let words = format!("`reach` gives {far}. A distance is finite and at least 0");
            return Err(self.wrong(reach, words));
        }
        Ok(far)
    }

    /// Try the shader at a few points, and say what the dearest one takes. If it
    /// would be too much for a graphics card, this fails, so that a loop without
    /// an end is found where it does no harm.
    pub(super) fn cost(
        &self,
        inputs: &[Input],
        points: impl IntoIterator<Item = [f32; 2]>,
    ) -> Result<Cost, Mistake> {
        let mut runner = self.runner(self.effect)?;
        let mut most = Cost::default();
        for (turn, point) in points.into_iter().enumerate() {
            // What a shader does can depend on the colors it finds. Every other
            // point finds another one, and always the same when it looks again.
            let picture = |at: [f32; 2]| {
                let [x, y] = [0, 1].map(|axis| (at[axis] - point[axis]).to_bits() as usize);
                let any = (x ^ y.rotate_left(7)) % 101;
                COLORS[(turn + any) % COLORS.len()]
            };
            let mut reads = 0;
            let here = [point.as_slice().into(), picture(point).as_slice().into()];
            let inputs = here.into_iter().chain(inputs.iter().map(given)).collect();
            let answer = runner.run(self.effect, inputs, &mut |at| {
                reads += 1;
                picture(at)
            });
            let left = answer.map(|_| runner.variable(self.left));
            let steps = match left {
                Ok(0) | Err(Stop::TooLong) => return Err(self.endless(point)),
                Ok(left) => stop::MOST - left,
                Err(stop) => return Err(self.stopped(self.effect, stop)),
            };
            let cost = Cost { steps, reads };
            if cost.all() > stop::MOST / 2 {
                let words = format!(
                    "`effect` takes too long. For one point it reads the picture {reads} times \
                     and takes {steps} steps"
                );
                return Err(self.wrong(self.effect, words));
            }
            if cost.all() > most.all() {
                most = cost;
            }
        }
        Ok(most)
    }

    fn runner(&self, function: Handle<Function>) -> Result<Runner<'_>, Mistake> {
        Runner::new(&self.module, &self.info).map_err(|stop| self.stopped(function, stop))
    }

    /// It takes too long at a point.
    pub(super) fn endless(&self, point: [f32; 2]) -> Mistake {
        let [x, y] = point.map(|at| (at * 100.).round() / 100.);
        let words = format!("`effect` takes too long at ({x}, {y}). Maybe a loop in it never ends");
        self.wrong(self.effect, words)
    }

    fn stopped(&self, function: Handle<Function>, stop: Stop) -> Mistake {
        let name = &self.module.functions[function].name;
        let name = name.as_deref().unwrap_or_default();
        self.wrong(
            function,
            match stop {
                Stop::TooLong => format!("`{name}` takes too long. Maybe a loop in it never ends"),
                Stop::TooLarge => format!("`{name}` works with something that is too large"),
                Stop::TooDeep => format!("`{name}` goes too many functions and blocks deep"),
                Stop::Unknown => format!("`{name}` has something in it that can't run here"),
            },
        )
    }
}

/// What the scene says, as the shader gets it.
fn given(input: &Input) -> Bits {
    match input {
        Input::Number(number) => number.to_bits().into(),
        Input::Color(_) => row(input).as_slice().into(),
    }
}

/// The same as four numbers. A color is light, multiplied by its alpha.
pub(super) fn row(input: &Input) -> [f32; 4] {
    match input {
        Input::Number(number) => [*number, 0., 0., 0.],
        Input::Color(color) => {
            let [red, green, blue, alpha] = light(color);
            [red * alpha, green * alpha, blue * alpha, alpha]
        }
    }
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
    fn the_controls_of_reach_go_by_name() {
        let program = program(
            "fn effect(p: vec2f, color: vec4f, a: f32, ink: vec4f, b: f32) -> vec4f { return color; }
             fn reach(b: f32, a: f32, ink: vec4f) -> f32 { return b * 100.0 + a * 10.0 + ink.g; }",
        );
        let green = Color {
            red: 0.,
            green: 1.,
            blue: 0.,
            alpha: 1.,
        };
        let inputs = [Input::Number(2.), Input::Color(green), Input::Number(3.)];
        assert_eq!(program.reach(&inputs).unwrap(), 321.);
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
        let error = |text: &str| {
            let program = program(&format!("{PLAIN}{text}"));
            program.reach(&[]).unwrap_err().to_string()
        };
        let list = |many: u32| format!("array<f32, {many}>()");
        let one = |many| {
            let list = list(many);
            format!("fn reach() -> f32 {{ let x = 1; let list = {list}; return list[x]; }}")
        };
        assert_eq!(
            program(&(PLAIN.to_owned() + &one(1 << 16)))
                .reach(&[])
                .unwrap(),
            0.
        );
        let words = "looks/mine.wgsl:2:4: `reach` works with something that is too large";
        assert_eq!(error(&one(1 << 28)), words);
        let many: String = (0..900)
            .map(|at| format!("const A{at} = {};", list(1 << 12)))
            .collect();
        assert_eq!(
            error(&format!("fn reach() -> f32 {{ return 1.0; }} {many}")),
            words
        );
    }

    #[test]
    fn nothing_deep_takes_the_stack() {
        // Functions that call each other, each from inside of some blocks.
        let nested = |calls: usize, blocks: usize| {
            let functions = (0..calls).map(|at| {
                let next = if at + 1 < calls {
                    format!("step_{}(x)", at + 1)
                } else {
                    "x".to_owned()
                };
                let (open, close) = ("if x > 0.0 { ".repeat(blocks), "}".repeat(blocks));
                format!(
                    "fn step_{at}(x: f32) -> f32 {{ {open} return {next}; {close} return 0.0; }}\n"
                )
            });
            let functions: String = functions.collect();
            let program = program(&format!(
                "{PLAIN}{functions}fn reach() -> f32 {{ return step_0(2.0); }}"
            ));
            program.reach(&[]).map_err(|error| error.to_string())
        };
        let tried = move || {
            for (calls, blocks) in [(390, 0), (3, 110), (30, 12)] {
                assert_eq!(nested(calls, blocks), Ok(2.));
            }
            for (calls, blocks) in [(900, 0), (90, 60), (4, 110)] {
                let error = nested(calls, blocks).unwrap_err();
                let words = "`reach` goes too many functions and blocks deep";
                assert!(error.ends_with(words), "{error}");
            }
        };
        // The main thread has so much on Windows, and others twice that.
        let small = std::thread::Builder::new().stack_size(1 << 20);
        small.spawn(tried).unwrap().join().unwrap();
    }

    #[test]
    fn a_shader_costs_what_its_dearest_point_does() {
        let program = program(
            "fn effect(p: vec2f, color: vec4f, most: f32) -> vec4f {
                 var sum = color;
                 for (var x = 0.0; x < min(p.x, most); x += 1.0) { sum += source(p + x); }
                 return sum;
             }",
        );
        let reads = |most, points: &[f32]| {
            let points = points.iter().map(|&x| [x, 0.]);
            let cost = program.cost(&[Input::Number(most)], points);
            cost.unwrap().reads
        };
        assert_eq!(reads(100., &[]), 0);
        assert_eq!(reads(100., &[3., 40., 7.]), 40);
        assert_eq!(reads(5., &[3., 40., 7.]), 5);
    }

    /// What it does can depend on what it sees.
    #[test]
    fn a_shader_is_tried_with_several_colors() {
        for wrong in ["color.a == 0.0", "color.a == 1.0", "source(p).a == 0.5"] {
            let program = program(&format!(
                "fn effect(p: vec2f, color: vec4f) -> vec4f {{
                     while {wrong} {{ }}
                     return color;
                 }}"
            ));
            let error = program.cost(&[], [[0.; 2]; 3]).unwrap_err().to_string();
            assert!(
                error.contains("`effect` takes too long at (0, 0)"),
                "{wrong}: {error}"
            );
        }
    }

    #[test]
    fn whatever_takes_long_is_found_soon() {
        let long: String = (0..4000)
            .map(|at| format!("if x > {at}.0 {{ return 1.0; }}"))
            .collect();
        for (begins, each) in [
            ("", "for (var y = 0; y < 5; y++) { n += 1.0; }"),
            ("var a: SMALL;", "a = SMALL();"),
            ("var a: SMALL; var b: SMALL;", "a = b;"),
            ("", "var a: SMALL; n += a[3];"),
            ("", "let a = LARGE(); n += a[3];"),
            ("let a = LARGE();", "n += take(a);"),
            ("", "n += give()[3];"),
            ("", "n += long(-1.0);"),
        ] {
            let text = format!(
                "{PLAIN}fn give() -> LARGE {{ return LARGE(); }}
                 fn take(list: LARGE) -> f32 {{ return list[1]; }}
                 fn long(x: f32) -> f32 {{ if x < 0.0 {{ return 2.0; }} {long} return 3.0; }}
                 fn reach() -> f32 {{
                     {begins} var n = 0.0;
                     for (var x = 0; x < 300000; x++) {{ {each} }}
                     return n;
                 }}"
            );
            let lists = [
                ("SMALL", "array<f32, 1000>"),
                ("LARGE", "array<f32, 65536>"),
            ];
            let text = lists
                .iter()
                .fold(text, |text, (name, ty)| text.replace(name, ty));
            let program = program(&text);
            let started = std::time::Instant::now();
            let error = program.reach(&[]).unwrap_err().to_string();
            let words = "`reach` takes too long. Maybe a loop in it never ends";
            assert!(error.ends_with(words), "{each}: {error}");
            // It takes some milliseconds. Computers differ, and what else they do.
            let took = started.elapsed().as_secs_f32();
            assert!(took < 1., "{each} takes {took} seconds");
        }
    }
}
