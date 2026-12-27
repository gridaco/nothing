//! Variables that never change.
//!
//! Many shaders keep a table in a `var`. Each pixel would get a copy of its own
//! whenever the function is called, and a noise function does that a hundred
//! times. So what is read of such a variable is looked up in a constant.
use super::{super::blocks, Tables, leave_out};
use wgpu::naga::{
    Arena, Block, Expression, Function, Handle, LocalVariable, Module, Scalar, Span, Statement,
    Type, TypeInner,
    valid::{FunctionInfo, ModuleInfo},
};

/// Let constants take the place of all lists in variables that only ever have
/// one value.
pub(in crate::look) fn settle(module: &mut Module, info: &ModuleInfo) {
    let nothing = Type {
        name: None,
        inner: TypeInner::Scalar(Scalar::U32),
    };
    let nothing = module.types.insert(nothing, Span::UNDEFINED);
    let (mut tables, functions) = Tables::of(module);
    for (handle, function) in functions.iter_mut() {
        tables.settle(function, &info[handle], nothing);
    }
}

impl Tables<'_> {
    /// The variables themselves stay as the type `nothing`, so that no other
    /// one moves.
    fn settle(&mut self, function: &mut Function, info: &FunctionInfo, nothing: Handle<Type>) {
        let Variables { into, others, only } = Variables::of(function, info);
        let expressions = &mut function.expressions;
        let outside = self.outside(expressions);
        let variables = function.local_variables.iter_mut_span();
        let settled = variables.map(|(at, variable, span)| {
            let only = only[at.index()].filter(|_| others[at.index()] == 0)?;
            let fits = self.is_list(variable.ty) && self.fit[variable.ty.index()];
            let value = outside[only.index()].filter(|_| fits)?;
            let table = self.table(value, variable.ty, *span);
            (variable.init, variable.ty) = (None, nothing);
            Some(table)
        });
        let settled: Vec<_> = settled.collect();
        if settled.iter().all(Option::is_none) {
            return;
        }
        let mut is_out = vec![false; expressions.len()];
        let all: Vec<_> = expressions.iter().map(|(at, _)| at).collect();
        for at in all {
            let table = |variable: Handle<LocalVariable>| settled[variable.index()];
            let now = match expressions[at] {
                Expression::LocalVariable(variable) => table(variable).map(Expression::Constant),
                // The pointer to it is the place in the constant by now.
                Expression::Load { pointer } => {
                    (into[pointer.index()].and_then(table)).map(|_| expressions[pointer].clone())
                }
                _ => None,
            };
            if let Some(now) = now {
                is_out[at.index()] = matches!(now, Expression::Constant(_));
                expressions[at] = now;
            }
        }
        leave_out(&mut function.body, &is_out);
    }
}

/// What happens to a function's variables.
struct Variables {
    /// The one that each pointer goes into.
    into: Vec<Option<Handle<LocalVariable>>>,
    /// The value that each begins with.
    only: Vec<Option<Handle<Expression>>>,
    /// How often something else happens to each than that it is read while it
    /// has that value.
    others: Vec<usize>,
}

impl Variables {
    fn of(function: &Function, info: &FunctionInfo) -> Self {
        let first = function.local_variables.iter();
        let first = first.map(|(_, variable)| variable.init);
        let mut variables = Self {
            into: Vec::with_capacity(function.expressions.len()),
            only: first.collect(),
            others: vec![0; function.local_variables.len()],
        };
        for (at, expression) in function.expressions.iter() {
            let (variable, read) = match *expression {
                Expression::LocalVariable(variable) => (Some(variable), None),
                Expression::Access { base, .. } | Expression::AccessIndex { base, .. } => {
                    let variable = variables.into[base.index()];
                    (variable, variable)
                }
                Expression::Load { pointer } => (None, variables.into[pointer.index()]),
                _ => (None, None),
            };
            if let Some(variable) = variable {
                variables.others[variable.index()] += info[at].ref_count;
            }
            if let Some(variable) = read {
                variables.others[variable.index()] -= 1;
            }
            variables.into.push(variable);
        }
        let mut begun: Vec<_> = variables.only.iter().map(Option::is_some).collect();
        variables.look_through(&function.body, &function.expressions, &mut begun);
        variables
    }

    /// A statement gives a variable its value where that isn't there from the
    /// start of the function. Only what stands behind it in the same block
    /// surely reads that value.
    fn look_through(&mut self, block: &Block, all: &Arena<Expression>, begun: &mut [bool]) {
        let mut here = Vec::new();
        for statement in block {
            match statement {
                Statement::Emit(values) => {
                    for at in values.clone() {
                        if let Expression::Load { pointer } = all[at]
                            && let Some(variable) = self.into[pointer.index()]
                            && !begun[variable.index()]
                        {
                            self.others[variable.index()] += 1;
                        }
                    }
                }
                Statement::Store { pointer, value } => {
                    if let Expression::LocalVariable(variable) = all[*pointer]
                        && self.only[variable.index()].is_none()
                    {
                        self.only[variable.index()] = Some(*value);
                        self.others[variable.index()] -= 1;
                        begun[variable.index()] = true;
                        here.push(variable);
                    }
                }
                _ => {}
            }
            for block in blocks(statement) {
                self.look_through(block, all, begun);
            }
        }
        here.iter().for_each(|it| begun[it.index()] = false);
    }
}

#[cfg(test)]
mod tests {
    use super::super::{
        super::Program,
        tests::{is_list, lists, program},
    };

    /// How many lists stand in variables.
    fn in_variables(program: &Program) -> usize {
        let types = &program.module.types;
        let functions = program.module.functions.iter();
        let all = functions.flat_map(|(_, function)| function.local_variables.iter());
        all.filter(|(_, it)| is_list(&types[it.ty].inner)).count()
    }

    #[test]
    fn a_variable_that_never_changes_is_a_table() {
        for (body, expected) in [
            ("var a = array(1.5, 2.5); return a[i];", 2.5),
            (
                "var a = array(1.5, 2.5); let b = a; return a[0] + b[i];",
                4.,
            ),
            ("var a = array(1.5, 2.5); let b = &a; return (*b)[i];", 2.5),
            ("var a = array(1.5, 2.5); let b = &a[i]; return *b;", 2.5),
            (
                "var a = array(array(1.0, 2.0), array(3.0, 4.0)); return a[i][i - 1];",
                3.,
            ),
            (
                "var a = array(vec2f(1.0), vec2f(3.0, 4.0)); return a[i].y + a[0][i];",
                5.,
            ),
            (
                "var a = Mark(1.0, vec3f(2.0, 3.0, 4.0)); return a.size + a.ink[i];",
                4.,
            ),
            (
                "var a = array(Mark(), Mark(1.0, vec3f(2.0))); return a[i].ink.z;",
                2.,
            ),
            // Another one next to it stays.
            (
                "var a = array(1.5, 2.5); var b = 1.0; b += a[i]; return b;",
                3.5,
            ),
            // It gets its value later.
            ("let b = array(1.5, 2.5); var a = b; return a[i];", 2.5),
            (
                "var a: array<f32, 2>; a = array(1.5, 2.5); return a[i];",
                2.5,
            ),
            (
                "var sum = 0.0;
                 for (var k = 0; k < 2; k++) { var a = array(1.5, 2.5); sum += a[k]; }
                 return sum;",
                4.,
            ),
        ] {
            let text = format!(
                "struct Mark {{ size: f32, ink: vec3f }}
                 fn reach() -> f32 {{ let i = 1; {body} }}"
            );
            let program = program(&text);
            assert_eq!(lists(&program), (1, 0), "{body}");
            assert_eq!(in_variables(&program), 0, "{body}");
            assert_eq!(program.reach(&[]), Ok(expected), "{body}");
        }
    }

    #[test]
    fn one_that_can_change_stays() {
        for (body, expected) in [
            (
                "var a = array(1.5, 2.5); a[0] = 4.0; return a[i] + a[0];",
                6.5,
            ),
            (
                "var a = array(1.5, 2.5); if i > 5 { a[i] = 4.0; } return a[i];",
                2.5,
            ),
            (
                "var a = array(1.5, 2.5); a = array(3.0, 4.0); return a[i];",
                4.,
            ),
            (
                "var a = array(1.5, 2.5); let b = &a[1]; *b += 1.0; return a[i];",
                3.5,
            ),
            ("var a = array(1.5, 2.5); change(&a); return a[i];", 5.),
            ("var a: array<f32, 2>; return a[i];", 0.),
            (
                "var a: array<f32, 2>; if i > 5 { a = array(1.5, 2.5); } return a[i];",
                0.,
            ),
            (
                "var a: array<f32, 2>; let b = a[i]; a = array(1.5, 2.5); return a[i] + b;",
                2.5,
            ),
            (
                "var a: array<f32, 2>; var sum = 0.0;
                 for (var k = 0; k < 3; k++) { sum += a[i]; a = array(1.5, 2.5); }
                 return sum;",
                5.,
            ),
            (
                "var a: array<f32, 2>; a = array(1.5, 2.5); a = array(3.0, 4.0); return a[i];",
                4.,
            ),
        ] {
            let program = program(&format!(
                "fn change(a: ptr<function, array<f32, 2>>) {{ (*a)[1] *= 2.0; }}
                 fn reach() -> f32 {{ let i = 1; {body} }}"
            ));
            assert_eq!(in_variables(&program), 1, "{body}");
            assert_eq!(program.reach(&[]), Ok(expected), "{body}");
        }
    }
}
