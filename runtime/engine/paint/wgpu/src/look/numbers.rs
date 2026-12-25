//! How many numbers there are in a value.
use std::ops::Index;
use wgpu::naga::{ArraySize, Handle, Type, TypeInner, UniqueArena};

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
}

impl Index<Handle<Type>> for Numbers {
    type Output = usize;

    fn index(&self, ty: Handle<Type>) -> &usize {
        &self.0[ty.index()]
    }
}
