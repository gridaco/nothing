//! The types that a shader names.
//!
//! `a_type_can_have_several_names` tells whether a card needs this. Metal does on
//! macOS 26, and the library itself for constants.
use wgpu::naga::{
    Expression, Function, Handle, Module, SpecialTypes, Type, TypeInner, UniqueArena,
};

/// Let each type be there once, whatever names an author gives it.
///
/// The library keeps a type of its own for each `alias`. So it refuses a
/// constant whose list was made without that name, and Metal refuses whatever
/// hands one of the two on as the other. From here on only structures have
/// names.
pub(super) fn once(module: &mut Module) {
    let mut types = UniqueArena::new();
    let mut now = Vec::with_capacity(module.types.len());
    // Each stands behind those that it is made of.
    for (handle, ty) in module.types.iter() {
        let mut ty = ty.clone();
        for part in parts_mut(&mut ty) {
            *part = now[part.index()];
        }
        if !matches!(ty.inner, TypeInner::Struct { .. }) {
            ty.name = None;
        }
        now.push(types.insert(ty, module.types.get_span(handle)));
    }
    module.types = types;
    in_module(module, |ty| *ty = now[ty.index()]);
}

/// The types that another one is made of.
pub(super) fn parts_mut(ty: &mut Type) -> Vec<&mut Handle<Type>> {
    match &mut ty.inner {
        TypeInner::Array { base, .. }
        | TypeInner::BindingArray { base, .. }
        | TypeInner::Pointer { base, .. } => vec![base],
        TypeInner::Struct { members, .. } => members.iter_mut().map(|part| &mut part.ty).collect(),
        _ => Vec::new(),
    }
}

/// The type that an expression names.
pub(super) fn of_expression(expression: &mut Expression) -> Option<&mut Handle<Type>> {
    match expression {
        Expression::ZeroValue(ty)
        | Expression::Compose { ty, .. }
        | Expression::Bitcast { ty, .. }
        | Expression::AtomicResult { ty, .. }
        | Expression::WorkGroupUniformLoadResult { ty }
        | Expression::SubgroupOperationResult { ty } => Some(ty),
        _ => None,
    }
}

/// All types that a function names.
pub(super) fn of_function(function: &mut Function) -> impl Iterator<Item = &mut Handle<Type>> {
    let inputs = function.arguments.iter_mut().map(|input| &mut input.ty);
    let result = function.result.iter_mut().map(|result| &mut result.ty);
    let variables = function.local_variables.iter_mut();
    let variables = variables.map(|(_, variable)| &mut variable.ty);
    let expressions = function.expressions.iter_mut();
    let expressions = expressions.filter_map(|(_, expression)| of_expression(expression));
    inputs.chain(result).chain(variables).chain(expressions)
}

/// All types that anything in a module names, but for other types. What no
/// author can have is refused later, so it can still be there.
fn in_module(module: &mut Module, mut see: impl FnMut(&mut Handle<Type>)) {
    let SpecialTypes {
        ray_desc,
        ray_intersection,
        ray_vertex_return,
        external_texture_params,
        external_texture_transfer_function,
        predeclared_types,
    } = &mut module.special_types;
    let special = [
        ray_desc,
        ray_intersection,
        ray_vertex_return,
        external_texture_params,
        external_texture_transfer_function,
    ];
    special.into_iter().flatten().for_each(&mut see);
    predeclared_types.values_mut().for_each(&mut see);
    module
        .constants
        .iter_mut()
        .for_each(|(_, it)| see(&mut it.ty));
    module
        .overrides
        .iter_mut()
        .for_each(|(_, it)| see(&mut it.ty));
    let variables = module.global_variables.iter_mut();
    variables.for_each(|(_, it)| see(&mut it.ty));
    let expressions = module.global_expressions.iter_mut();
    let expressions = expressions.filter_map(|(_, expression)| of_expression(expression));
    expressions.for_each(&mut see);
    let functions = module.functions.iter_mut().map(|(_, function)| function);
    let entries = module.entry_points.iter_mut();
    let functions = functions.chain(entries.map(|entry| &mut entry.function));
    functions.flat_map(of_function).for_each(&mut see);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::Program;
    use nothing_picture::{Shader, Shared};
    use std::collections::HashSet;

    #[test]
    fn an_alias_is_the_type_itself() {
        let text = "alias Row = array<f32, 3>;
            alias Line = array<f32, 3>;
            alias Rows = array<Row, 2>;
            alias Numbers = vec4<f32>;
            alias Pointer = ptr<function, Row>;
            alias Bits = vec4<u32>;
            struct Kept { row: Line, ink: Numbers }
            alias Same = Kept;
            const ROWS: Rows = array(array(1.0, 2.0, 3.0), array(4.0, 5.0, 6.0));
            var<private> mine: Row = array(1.0, 2.0, 3.0);
            fn give() -> Line { return Row(); }
            fn put(row: Pointer) { (*row)[0] = 0.5; }
            fn effect(p: vec2f, color: vec4f) -> Numbers {
                var row: Row = give();
                put(&row);
                mine = ROWS[u32(p.x) % 2];
                let kept = Same(row, Numbers(modf(p.x).fract));
                return kept.ink * mine[0] + bitcast<Numbers>(Bits(1)) * kept.row[0];
            }";
        let (file, text) = ("looks/mine.wgsl".into(), text.to_owned());
        let program = Program::read(Shared::new(Shader { file, text })).unwrap();
        let mut seen = HashSet::new();
        for (_, ty) in program.module.types.iter() {
            let is_structure = matches!(ty.inner, TypeInner::Struct { .. });
            assert_eq!(ty.name.is_some(), is_structure, "{ty:?}");
            assert!(seen.insert(&ty.inner), "{ty:?} is there twice");
        }
    }
}
