//! Ends an author's functions where they take too much.
//!
//! A pixel that keeps a graphics card busy for long takes it away from every
//! program on the computer. Whether a loop ends can depend on the point, and a
//! few points that were tried don't tell about all the others. So each pixel can
//! take only so much. Whatever could go on without an end counts that down: each
//! turn of a loop, and each call of a function. Once nothing is left, all loops
//! end and all functions return at once.
//!
//! The functions count wherever they run, so the same shader takes the same on a
//! card and without one.
use super::{contract::Found, is_held, is_written_out, link::two_rows, numbers::Numbers};
use wgpu::naga::{
    AddressSpace, Arena, BinaryOperator, Block, Expression, Function, GlobalVariable, Handle,
    Literal, MathFunction, Module, Scalar, Span, Statement, Type, TypeInner,
    proc::GlobalCtx,
    valid::{FunctionInfo, ModuleInfo},
};

/// So many steps can one pixel take, for all of its points. An Apple M4 Pro is
/// through with that in 15 milliseconds at most, however many other pixels it
/// works on.
///
/// A statement counts one, and so does each expression and each number that it
/// gives, that is stored, that is written out or that a variable begins with.
/// Those of a [`LONG`] list count more.
pub(super) const MOST: u32 = 1 << 20;

/// A list of more numbers has no place in the registers of a graphics card.
const LONG: u32 = 32;

/// So many times as long does it take to write such a list. An Apple M4 Pro takes
/// three to eleven times as long as [`MOST`] says.
const SLOW: u32 = 8;

/// So long does it take for each number of a vector or a matrix in which one is
/// written by index. Windows writes all of them then, see `link::by_index`. The
/// others count the same.
const AROUND: u32 = 20;

/// To count takes this long itself.
const COUNT: u32 = 8;

/// A branch that takes less is counted as if it always ran.
const BRANCH: u32 = 64;

/// Let all functions of an author's count. What ours take is known. The answer is
/// the variable that says how much is left.
pub(super) fn counting(
    module: &mut Module,
    info: &ModuleInfo,
    (ours, effect): (&Found, Handle<Function>),
) -> Handle<GlobalVariable> {
    let number = TypeInner::Scalar(Scalar::U32);
    let number = Type {
        name: None,
        inner: number,
    };
    let most = Expression::Literal(Literal::U32(MOST));
    let left = GlobalVariable {
        name: Some("left".to_owned()),
        space: AddressSpace::Private,
        binding: None,
        ty: module.types.insert(number, Span::UNDEFINED),
        init: Some(module.global_expressions.append(most, Span::UNDEFINED)),
        memory_decorations: Default::default(),
    };
    let numbers = Numbers::new(&module.types);
    // Every point begins with the first values of the author's own.
    let first = module.global_variables.iter();
    let first = first
        .map(|(_, variable)| written(numbers[variable.ty]))
        .fold(0, u32::saturating_add);
    let left = module.global_variables.append(left, Span::UNDEFINED);
    let mut functions = module.functions.take();
    for (handle, function) in functions.iter_mut() {
        if ours.which(handle).is_some() {
            continue;
        }
        let before = if handle == effect { first } else { 0 };
        let known = (module.to_ctx(), &info[handle], &numbers);
        count(function, known, left, before);
    }
    module.functions = functions;
    left
}

/// Let a function count, also so many steps for what comes before it.
fn count(
    function: &mut Function,
    (context, info, numbers): (GlobalCtx<'_>, &FunctionInfo, &Numbers),
    left: Handle<GlobalVariable>,
    before: u32,
) {
    let mut counter = Counter {
        context,
        info,
        numbers,
        left,
        held: (function.expressions.iter())
            .map(|(value, _)| is_held(function, value))
            .collect(),
        expressions: std::mem::take(&mut function.expressions),
    };
    let variables = function.local_variables.iter();
    let begin = variables
        .map(|(_, variable)| written(numbers[variable.ty]))
        .fold(before, u32::saturating_add);
    let steps = counter.block(&mut function.body).saturating_add(begin);
    let value = function.result.as_ref();
    let value = value.map(|result| counter.add(Expression::ZeroValue(result.ty)));
    let end = Statement::Return { value };
    counter.take(&mut function.body, steps, Some(end));
    function.expressions = counter.expressions;
}

struct Counter<'a> {
    context: GlobalCtx<'a>,
    info: &'a FunctionInfo,
    numbers: &'a Numbers,
    left: Handle<GlobalVariable>,
    /// Which of the author's expressions are values of their own.
    held: Vec<bool>,
    expressions: Arena<Expression>,
}

impl Counter<'_> {
    /// How many steps a block takes. What a part of it counts for itself isn't
    /// among them.
    fn block(&mut self, block: &mut Block) -> u32 {
        let mut steps = 0_u32;
        for statement in block.iter_mut() {
            let more = match statement {
                Statement::Emit(range) => {
                    let steps = range.clone().map(|value| match self.held[value.index()] {
                        true => 1 + self.size_of(value) + self.looked_into(value),
                        false => 2 + self.looked_into(value),
                    });
                    steps.fold(0, u32::saturating_add)
                }
                Statement::Store { pointer, value } => {
                    let around = self.around(*pointer).saturating_mul(AROUND);
                    self.size_of(*value).saturating_add(around)
                }
                Statement::Call {
                    arguments, result, ..
                } => self.on_its_way(arguments.iter().chain(&*result)),
                Statement::Return { value } => self.on_its_way(&*value),
                Statement::Block(block) => self.block(block),
                Statement::If { accept, reject, .. } => {
                    self.branch(accept).max(self.branch(reject))
                }
                Statement::Switch { cases, .. } => {
                    let cases = cases.iter_mut().map(|case| self.branch(&mut case.body));
                    cases.max().unwrap_or(0)
                }
                Statement::Loop {
                    body, continuing, ..
                } => {
                    let steps = self.block(body).saturating_add(self.block(continuing));
                    self.take(body, steps, Some(Statement::Break));
                    0
                }
                _ => 0,
            };
            steps = steps.saturating_add(more).saturating_add(1);
        }
        steps
    }

    /// Only one of several branches runs. If they take different amounts, each
    /// counts for itself.
    fn branch(&mut self, block: &mut Block) -> u32 {
        let steps = self.block(block);
        if steps <= BRANCH {
            return steps;
        }
        self.take(block, steps, None);
        0
    }

    /// Take so many steps from what is left before a block runs. Once nothing
    /// is, do something else than the block.
    fn take(&mut self, block: &mut Block, steps: u32, other: Option<Statement>) {
        let pointer = self.add(Expression::GlobalVariable(self.left));
        let steps = steps.saturating_add(COUNT);
        let [steps, nothing] =
            [steps, 0].map(|number| self.add(Expression::Literal(Literal::U32(number))));
        let left = self.add(Expression::Load { pointer });
        let taken = self.add(Expression::Math {
            fun: MathFunction::Min,
            arg: left,
            arg1: Some(steps),
            arg2: None,
            arg3: None,
        });
        let rest = self.add(Expression::Binary {
            op: BinaryOperator::Subtract,
            left,
            right: taken,
        });
        let is_over = self.add(Expression::Binary {
            op: BinaryOperator::Equal,
            left: rest,
            right: nothing,
        });
        let mut before = vec![
            Statement::Emit(self.expressions.range_from(left.index())),
            Statement::Store {
                pointer,
                value: rest,
            },
        ];
        if let Some(other) = other {
            before.push(Statement::If {
                condition: is_over,
                accept: vec![other].into(),
                reject: Block::new(),
            });
        }
        block.splice(0..0, before.into());
    }

    fn add(&mut self, expression: Expression) -> Handle<Expression> {
        self.expressions.append(expression, Span::UNDEFINED)
    }

    /// What goes from one function to another takes no time, unless it is a long
    /// list.
    fn on_its_way<'a>(&self, values: impl IntoIterator<Item = &'a Handle<Expression>>) -> u32 {
        let sizes = values.into_iter().map(|value| self.size_of(*value));
        let long = sizes.filter(|size| *size > LONG);
        long.fold(0, u32::saturating_add)
    }

    /// How many numbers Windows writes for one that is found by index.
    fn around(&self, pointer: Handle<Expression>) -> u32 {
        let known = (&self.expressions, self.info);
        self.numbers.around(pointer, known, self.context.types) as u32
    }

    /// If this is a part of a list that is only written out for that, how long it
    /// takes to write the list. For Windows a whole structure is written to get a
    /// list of small matrices out of it, and then the list.
    fn looked_into(&self, part: Handle<Expression>) -> u32 {
        let expression = &self.expressions[part];
        let (Expression::Access { base, .. } | Expression::AccessIndex { base, .. }) = *expression
        else {
            return 0;
        };
        if two_rows::out_of(expression, self.info, self.context.types).is_some() {
            return self.size_of(base).saturating_add(self.size_of(part));
        }
        match is_written_out(self.context.constants, &self.expressions[base]) {
            true => self.size_of(base),
            false => 0,
        }
    }

    /// How long it takes to write what an expression gives.
    fn size_of(&self, expression: Handle<Expression>) -> u32 {
        let ty = self.info[expression].ty.inner_with(self.context.types);
        written(self.numbers.of(ty))
    }
}

/// How long it takes to write so many numbers.
fn written(numbers: usize) -> u32 {
    let numbers = u32::try_from(numbers).unwrap_or(u32::MAX);
    numbers.saturating_mul(if numbers > LONG { SLOW } else { 1 })
}

#[cfg(test)]
mod tests {
    use super::{
        super::{
            Program,
            ask::Cost,
            limits, link,
            run::{Bits, Runner},
        },
        *,
    };
    use nothing_picture::{Shader, Shared};
    use wgpu::naga::{
        front::wgsl,
        valid::{Capabilities, ValidationFlags, Validator},
    };

    fn program(text: &str) -> Program {
        let (file, text) = ("looks/mine.wgsl".into(), text.to_owned());
        Program::read(Shared::new(Shader { file, text })).unwrap()
    }

    #[test]
    fn whatever_has_no_end_gets_one() {
        for (rest, body) in [
            ("", "loop { }"),
            ("", "while true { x += 1.0; }"),
            ("", "for (;;) { if x > 0.0 { continue; } x += 1.0; }"),
            (
                "",
                "for (var i = 0; i < 2; i -= 0) { for (;;) { x += 1.0; } }",
            ),
            ("", "loop { switch i32(x) { default: { continue; } } }"),
            ("", "loop { loop { loop { x += source(p).a; } } }"),
            (
                "",
                "loop { let list = array<vec4f, 40>(); x += list[i32(x) % 40].x; }",
            ),
            ("fn wait() { loop { } }", "loop { wait(); }"),
            (
                "fn wait(x: f32) -> f32 { loop { if x < 0.0 { return 1.0; } } return 2.0; }",
                "loop { x += wait(x * x); }",
            ),
        ] {
            let text = format!(
                "{rest} fn effect(p: vec2f, color: vec4f) -> vec4f {{
                     var x = p.x; {body} return color * x;
                 }}"
            );
            let error = program(&text).cost(&[], [0.; 4], [[1., 7.]]).unwrap_err();
            let words = "`effect` takes too long at (1, 7). Maybe a loop in it never ends";
            assert!(error.to_string().ends_with(words), "{body}: {error}");
        }
    }

    #[test]
    fn only_what_runs_is_counted() {
        let cost = |body: &str, at: f32| {
            let text = format!(
                "fn effect(p: vec2f, color: vec4f) -> vec4f {{ var sum = color; {body} return sum; }}"
            );
            program(&text).cost(&[], [0.; 4], [[at, 0.]]).unwrap()
        };
        let long = "sum = sin(sum) + cos(sum) * tan(sum) - exp(sum) / (sum + 3.0);".repeat(3);
        let plain = cost("", 1.).steps;
        // A long branch counts if it runs, and a short one always.
        for (branch, always) in [(&*long, false), ("sum += 1.0;", true)] {
            let body = format!("if p.x > 5.0 {{ {branch} }}");
            let [off, on] = [1., 9.].map(|at| cost(&body, at).steps - plain);
            assert_eq!(off == on, always, "{branch}: {off} {on}");
        }
        // Each turn of a loop takes the same.
        let turns = |turns: f32| {
            cost(
                &format!("for (var x = 0.0; x < p.x; x += 1.0) {{ {long} }}"),
                turns,
            )
        };
        let [none, one, ten] = [0., 1., 10.].map(|count| turns(count).steps);
        assert_eq!(ten - none, 10 * (one - none));
        // Reads are apart.
        let reads = cost(
            "for (var x = 0.0; x < 30.0; x += 1.0) { sum += source(p + x); }",
            1.,
        );
        assert_eq!(reads.reads, 30);
        assert_eq!(
            cost("", 1.),
            Cost {
                steps: plain,
                reads: 0
            }
        );
    }

    /// One point must not find what another one has left.
    #[test]
    fn every_point_begins_with_the_first_values() {
        let steps = |variables: &str| {
            let text = format!(
                "{variables} fn effect(p: vec2f, color: vec4f) -> vec4f {{ return color; }}"
            );
            program(&text).cost(&[], [0.; 4], [[0.; 2]]).unwrap().steps
        };
        let none = steps("");
        for (variables, more) in [
            ("var<private> a: f32;", 1),
            ("var<private> a = 1.0; var<private> b: vec4f;", 5),
            ("var<private> a: array<f32, 1000>;", 1000 * SLOW),
            ("var<private> a: array<bool, 1000>;", 1000 * SLOW),
        ] {
            assert_eq!(steps(variables), none + more, "{variables}");
        }
    }

    /// The library writes some lists out just to look one thing up in them.
    #[test]
    fn a_list_without_a_place_counts_each_time() {
        let steps = |body: &str| {
            let text = format!(
                "const ROWS = array(array<bool, 100>(), array<bool, 100>());
                 fn on(row: i32, at: i32) -> f32 {{ return f32(ROWS[row][at]); }}
                 fn effect(p: vec2f, color: vec4f) -> vec4f {{ let i = i32(p.x); {body} }}"
            );
            program(&text).cost(&[], [0.; 4], [[1., 0.]]).unwrap().steps
        };
        let none = steps("return color;");
        let once = 2 * 100 * SLOW;
        for (body, times) in [
            ("return color * f32(ROWS[i][i]);", 1),
            (
                "let rows = ROWS; return color * f32(rows[i][1]) * f32(rows[0][i]);",
                2,
            ),
            (
                "var rows = ROWS; return color * f32(rows[i][1]) * f32(rows[0][i]);",
                1,
            ),
            (
                "var sum = 0.0; for (var at = 0; at < 5; at++) { sum += on(i, at); } return color * sum;",
                5,
            ),
            ("return color * array<vec4f, 25>()[i].x;", 0),
            ("return color * array<mat2x2f, 100>()[i][i].x;", 2),
        ] {
            assert_eq!((steps(body) - none) / once, times, "{body}");
        }
    }

    /// Windows gets some functions with much more in them than their author wrote,
    /// see `link::fit`. That is counted for every device.
    #[test]
    fn no_device_takes_twice_what_is_counted() {
        for body in [
            "ink[i] = x;",
            "pair[i] = x;",
            "turn[i] = vec4f(x);",
            "turn[i][i] = x;",
            "turn[1][i] = x;",
            "turn[i].y = x;",
            "small[i] = vec2f(x);",
            "small[i][i] = x;",
            "wide[i][i] = x;",
            "kept.ink[i] = x;",
            "kept.list[i] = x;",
            "kept.turns[i][i][i] = x;",
            "kept.turns[i] = small;",
            "kept.turn = small;",
            "x += unpack4x8snorm(1u).x;",
            "x += small[i].x;",
            "x += given.turns[i][i].x;",
            "let list = given.turns; x += list[i][i].x;",
        ] {
            let all = format!("{{ {body} }}").repeat(10);
            let text = format!(
                "struct Kept {{ ink: vec4f, turn: mat2x2f, turns: array<mat2x2f, 12>, list: array<f32, 40> }}
                 fn effect(i: i32, much: f32, given: Kept) -> f32 {{
                     var x = much; var ink: vec4f; var pair: vec2f; var turn: mat4x4f;
                     var small: mat2x2f; var wide: mat4x2f; var kept: Kept;
                     for (var k = 0; k < 10; k++) {{ {all} }}
                     return x + ink.x + pair.x + turn[0].x + small[0].x + wide[0].x + kept.list[0];
                 }}"
            );
            let plain = wgsl::parse_str(&text).unwrap();
            let mut fitted = plain.clone();
            link::fit(&mut fitted, &validated(&plain), wgpu::Backend::Dx12);
            let [(size, steps), (more, longer)] = [plain, fitted].map(taken);
            let words = format!("{body}: {size} for {more}, {steps} for {longer}");
            assert!(more < 2 * size && longer < 2 * steps, "{words}");
        }
    }

    fn validated(module: &Module) -> ModuleInfo {
        let mut validator = Validator::new(ValidationFlags::all(), Capabilities::empty());
        validator.validate(module).unwrap()
    }

    /// How large the only function of a module is, and how many steps it counts.
    fn taken(mut module: Module) -> (u32, u32) {
        let (effect, _) = module.functions.iter().next().unwrap();
        let (info, ours) = (validated(&module), Found::default());
        let size = limits::sizes(&module, &info, &ours)[0];
        let left = counting(&mut module, &info, (&ours, effect));
        let info = validated(&module);
        let mut runner = Runner::new(&module, &info, &ours).unwrap();
        let given = Numbers::new(&module.types)[module.functions[effect].arguments[2].ty];
        let inputs = vec![1.into(), 1_f32.to_bits().into(), Bits::zeros(given)];
        let answer = &mut |_, _: &[Bits]| Bits::zeros(4);
        runner.run(effect, inputs, answer).unwrap();
        (size, MOST - runner.variable(left))
    }

    /// Whatever writes a long list takes long on a card. To look something up in
    /// one doesn't.
    #[test]
    fn long_lists_count_more() {
        let steps = |numbers: u32, body: &str| {
            let text = format!(
                "const ROWS: array<array<f32, N>, 2> = array<array<f32, N>, 2>();
                 fn give(x: f32) -> array<f32, N> {{ var a: array<f32, N>; a[3] = x; return a; }}
                 fn take(a: array<f32, N>, x: f32) -> f32 {{ return a[i32(x)]; }}
                 fn effect(p: vec2f, color: vec4f) -> vec4f {{
                     let i = i32(p.x);
                     {body}
                 }}"
            );
            let program = program(&text.replace('N', &numbers.to_string()));
            program.cost(&[], [0.; 4], [[1., 0.]]).unwrap().steps
        };
        for (body, times) in [
            ("return color * ROWS[i][i + 1];", 0),
            ("let row = ROWS[i]; return color * row[i];", 1),
            ("var a: array<f32, N>; a[i] = p.x; return color * a[2];", 1),
            ("var a: array<f32, N>; a = ROWS[i]; return color * a[2];", 2),
            // It is made there, read, handed back and taken.
            ("let a = give(p.x); return color * a[2];", 4),
            // It is looked up, and goes along each time.
            (
                "let row = ROWS[i]; return color * (take(row, 1.0) + take(row, 2.0));",
                3,
            ),
        ] {
            let [short, long] = [LONG, 2 * LONG].map(|numbers| steps(numbers, body));
            // One that goes along is only counted if it is long.
            let least = times * (2 * LONG * SLOW - LONG);
            let more = long - short;
            assert!((least..=least + 3 * LONG).contains(&more), "{body}: {more}");
        }
    }
}
