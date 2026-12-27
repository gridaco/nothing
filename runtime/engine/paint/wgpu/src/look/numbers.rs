//! How many numbers there are in a value.
use std::ops::Index;
use wgpu::naga::{
    Arena, ArraySize, Expression, Handle, Type, TypeInner, UniqueArena, valid::FunctionInfo,
};

/// So many a value of each type has. A `bool` and a pointer count as one.
pub(super) struct Numbers(Vec<usize>);

impl Numbers {
    pub(super) fn new(types: &UniqueArena<Type>) -> Self {
        let mut numbers = Self(Vec::with_capacity(types.len()));
        // Each stands behind those that it is made of.
        for (_, ty) in types.iter() {
            numbers.0.push(numbers.of(&ty.inner));
        }
        numbers
    }

    pub(super) fn of(&self, ty: &TypeInner) -> usize {
        match ty {
            TypeInner::Vector { size, .. } => *size as usize,
            TypeInner::ValuePointer {
                size: Some(size), ..
            } => *size as usize,
            TypeInner::Matrix { columns, rows, .. } => *columns as usize * *rows as usize,
            TypeInner::Array {
                base,
                size: ArraySize::Constant(count),
                ..
            } => self[*base].saturating_mul(count.get() as usize),
            TypeInner::Struct { members, .. } => {
                let parts = members.iter().map(|part| self[part.ty]);
                parts.fold(0, usize::saturating_add)
            }
            _ => 1,
        }
    }

    /// So many there are in the vector or the matrix in which a pointer finds some
    /// by index. Windows writes all of them, see `link::by_index`.
    pub(super) fn around(
        &self,
        mut pointer: Handle<Expression>,
        (expressions, info): (&Arena<Expression>, &FunctionInfo),
        types: &UniqueArena<Type>,
    ) -> usize {
        let mut numbers = 0;
        loop {
            let (base, is_by_index) = match expressions[pointer] {
                Expression::Access { base, .. } => (base, true),
                Expression::AccessIndex { base, .. } => (base, false),
                _ => return numbers,
            };
            let whole = info[base].ty.inner_with(types).pointer_base_type();
            let whole = whole.as_ref().map(|whole| whole.inner_with(types));
            let Some(whole @ (TypeInner::Vector { .. } | TypeInner::Matrix { .. })) = whole else {
                return numbers;
            };
            if is_by_index {
                numbers = self.of(whole);
            }
            pointer = base;
        }
    }
}

impl Index<Handle<Type>> for Numbers {
    type Output = usize;

    fn index(&self, ty: Handle<Type>) -> &usize {
        &self.0[ty.index()]
    }
}
