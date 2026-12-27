//! Keeps each structure that holds a list in a list of its own, for Windows.
//!
//! In `all.list[i] = 1.0` only the shader itself knows which number is meant.
//! Windows' compiler refuses that if `all` is a structure, and takes it if the
//! structure stands in a list, as in `all[0].list[i] = 1.0`. So each variable with
//! such a structure is a list of one here, and so is what a function gets a
//! pointer to. `a_card_writes_by_index` tells whether that has to be.
use super::{super::statements_mut, moves};
use std::{collections::HashMap, num::NonZeroU32};
use wgpu::naga::{
    ArraySize, Expression, Function, FunctionArgument, GlobalVariable, Handle, LocalVariable,
    Module, Span, Statement, Type, TypeInner, UniqueArena, proc::Layouter,
};

/// Do so in a module that has only an author's functions.
pub(super) fn keep(module: &mut Module) {
    let ones = Ones::new(module);
    let expressions = &mut module.global_expressions;
    let variables = module.global_variables.iter_mut().map(|(_, variable)| {
        let GlobalVariable { ty, init, .. } = variable;
        let one = ones.of(*ty)?;
        *ty = one;
        if let Some(init) = init {
            let components = vec![*init];
            let list = Expression::Compose {
                ty: one,
                components,
            };
            *init = expressions.append(list, Span::UNDEFINED);
        }
        Some(one)
    });
    let outside: Vec<_> = variables.map(|one| one.is_some()).collect();
    for (_, function) in module.functions.iter_mut() {
        ones.keep_in(function, &outside, &mut module.types);
    }
}

/// The list of one for each type that needs it.
struct Ones(HashMap<Handle<Type>, Handle<Type>>);

impl Ones {
    fn new(module: &mut Module) -> Self {
        let mut layouts = Layouter::default();
        let measured = layouts.update(module.to_ctx());
        measured.expect("the reader has let these types through");
        let types = &mut module.types;
        // Each stands behind those that it is made of.
        let mut holds_list = Vec::with_capacity(types.len());
        for (_, ty) in types.iter() {
            holds_list.push(match &ty.inner {
                TypeInner::Struct { members, .. } => members.iter().any(|member| {
                    let is_list = matches!(types[member.ty].inner, TypeInner::Array { .. });
                    is_list || holds_list[member.ty.index()]
                }),
                _ => false,
            });
        }
        let those = types.iter().filter(|(ty, _)| holds_list[ty.index()]);
        let those: Vec<_> = those.map(|(ty, _)| ty).collect();
        let list_of = |base| TypeInner::Array {
            base,
            size: ArraySize::Constant(NonZeroU32::MIN),
            stride: layouts[base].to_stride(),
        };
        let ones = those.into_iter().map(|ty| (ty, plain(list_of(ty), types)));
        Self(ones.collect())
    }

    fn of(&self, ty: Handle<Type>) -> Option<Handle<Type>> {
        self.0.get(&ty).copied()
    }

    /// Whatever named a variable or an input of a function names what is in the
    /// list from now on. Only another function gets all of it.
    fn keep_in(&self, function: &mut Function, outside: &[bool], types: &mut UniqueArena<Type>) {
        let inputs = function.arguments.iter_mut();
        let inputs: Vec<_> = inputs.map(|input| self.keep_input(input, types)).collect();
        let variables = function.local_variables.iter_mut();
        let expressions = &mut function.expressions;
        let inside = variables.map(|(_, variable)| {
            let LocalVariable { ty, init, .. } = variable;
            let Some(one) = self.of(*ty) else {
                return false;
            };
            *ty = one;
            if let Some(init) = init {
                let components = vec![*init];
                let list = Expression::Compose {
                    ty: one,
                    components,
                };
                *init = expressions.append(list, Span::UNDEFINED);
            }
            true
        });
        let inside: Vec<_> = inside.collect();
        let is_one = |expression: &Expression| match *expression {
            Expression::FunctionArgument(input) => inputs[input as usize],
            Expression::LocalVariable(variable) => inside[variable.index()],
            Expression::GlobalVariable(variable) => outside[variable.index()],
            _ => false,
        };
        moves::into_first_part(function, is_one);
        let Function {
            body, expressions, ..
        } = function;
        statements_mut(body, &mut |statement| {
            let Statement::Call { arguments, .. } = statement else {
                return;
            };
            for argument in arguments {
                if let Expression::AccessIndex { base, .. } = expressions[*argument]
                    && is_one(&expressions[base])
                {
                    *argument = base;
                }
            }
        });
    }

    fn keep_input(&self, input: &mut FunctionArgument, types: &mut UniqueArena<Type>) -> bool {
        let TypeInner::Pointer { base, space } = types[input.ty].inner else {
            return false;
        };
        let Some(base) = self.of(base) else {
            return false;
        };
        input.ty = plain(TypeInner::Pointer { base, space }, types);
        true
    }
}

/// A type without a name.
fn plain(inner: TypeInner, types: &mut UniqueArena<Type>) -> Handle<Type> {
    types.insert(Type { name: None, inner }, Span::UNDEFINED)
}
