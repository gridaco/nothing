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
/// gives, that is stored or that a variable begins with.
pub(super) const MOST: u32 = 1 << 20;

/// To read the input takes as long as so many steps. That is three places of an
/// image, so no pixel reads more than 12,288 of them.
pub(super) const READ: u32 = 256;

/// To count takes this long itself.
const COUNT: u32 = 8;

/// A branch that takes less is counted as if it always ran.
const BRANCH: u32 = 64;

/// Let all functions of a module count, except `source`. The answer is the
/// variable that says how much is left.
pub(super) fn counting(module: &mut Module, info: &ModuleInfo) -> Handle<GlobalVariable> {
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
    let left = module.global_variables.append(left, Span::UNDEFINED);
    let mut functions = module.functions.take();
    for (handle, function) in functions.iter_mut() {
        if function.name.as_deref() != Some("source") {
            count(function, (module.to_ctx(), &info[handle]), left);
        }
    }
    module.functions = functions;
    left
}

fn count(
    function: &mut Function,
    (context, info): (GlobalCtx<'_>, &FunctionInfo),
    left: Handle<GlobalVariable>,
) {
    let mut counter = Counter {
        context,
        info,
        left,
        expressions: std::mem::take(&mut function.expressions),
    };
    let variables = function.local_variables.iter();
    let variables: u32 = variables
        .map(|(_, variable)| counter.size(&context.types[variable.ty].inner))
        .sum();
    let steps = counter.block(&mut function.body).saturating_add(variables);
    let value = function.result.as_ref();
    let value = value.map(|result| counter.add(Expression::ZeroValue(result.ty)));
    let end = Statement::Return { value };
    counter.take(&mut function.body, steps, Some(end));
    function.expressions = counter.expressions;
}

struct Counter<'a> {
    context: GlobalCtx<'a>,
    info: &'a FunctionInfo,
    left: Handle<GlobalVariable>,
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
                    let sizes = range.clone().map(|expression| self.size_of(expression) + 1);
                    sizes.fold(0, u32::saturating_add)
                }
                Statement::Store { value, .. } => self.size_of(*value),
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

    /// How many numbers an expression gives.
    fn size_of(&self, expression: Handle<Expression>) -> u32 {
        self.size(self.info[expression].ty.inner_with(self.context.types))
    }

    /// How many numbers a value of this type has. Nothing has more than the
    /// library can count.
    fn size(&self, ty: &TypeInner) -> u32 {
        ty.try_size(self.context).unwrap_or(1 << 30) / 4
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Program, ask::Cost};
    use nothing_picture::{Shader, Shared};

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
            let error = program(&text).cost(&[], [[1., 7.]]).unwrap_err();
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
            program(&text).cost(&[], [[at, 0.]]).unwrap()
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
}
