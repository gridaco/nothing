//! What each expression in a function gives.
use super::{Bits, Call, Result, Runner, Stop, math};
use wgpu::naga::{
    ArraySize, BinaryOperator, Expression, Handle, Literal, RelationalFunction, TypeInner,
};

impl<'a> Runner<'a> {
    /// What an expression gave. One that never changes isn't worked out by a
    /// statement, so that happens here.
    pub(super) fn value(
        &mut self,
        call: &mut Call<'a>,
        expression: Handle<Expression>,
    ) -> Result<Bits> {
        if let Some(value) = &call.results[expression.index()] {
            return Ok(value.clone());
        }
        let value = self.work_out(call, expression)?;
        // A constant is there already.
        let is_there = matches!(
            call.function.expressions[expression],
            Expression::Constant(_)
        );
        self.step(if is_there { 1 } else { value.len() })?;
        call.results[expression.index()] = Some(value.clone());
        Ok(value)
    }

    pub(super) fn work_out(
        &mut self,
        call: &mut Call<'a>,
        expression: Handle<Expression>,
    ) -> Result<Bits> {
        let (module, info) = (self.module, call.info);
        let ty = |of: Handle<Expression>| info[of].ty.inner_with(&module.types);
        let kind = |of| ty(of).scalar_kind().ok_or(Stop::Unknown);
        Ok(match &call.function.expressions[expression] {
            Expression::Literal(literal) => number(literal)?,
            Expression::Constant(constant) => self.constants[constant.index()].clone(),
            Expression::ZeroValue(ty) => Bits::zeros(self.sizes[ty.index()]),
            Expression::Compose { components, .. } => {
                let mut whole = Vec::with_capacity(components.len());
                for part in components {
                    whole.extend_from_slice(&self.value(call, *part)?);
                }
                whole.into_iter().collect()
            }
            Expression::Access { base, index } => {
                let index = self.value(call, *index)?[0];
                self.part(call, *base, index)?
            }
            Expression::AccessIndex { base, index } => self.part(call, *base, *index)?,
            Expression::Splat { size, value } => {
                let value = self.value(call, *value)?[0];
                std::iter::repeat_n(value, *size as usize).collect()
            }
            Expression::Swizzle {
                size,
                vector,
                pattern,
            } => {
                let vector = self.value(call, *vector)?;
                let picked = pattern[..*size as usize].iter();
                picked.map(|part| vector[*part as usize]).collect()
            }
            Expression::FunctionArgument(index) => call.inputs[*index as usize].clone(),
            Expression::GlobalVariable(variable) => self.globals[variable.index()].into(),
            Expression::LocalVariable(variable) => call.variables[variable.index()].into(),
            Expression::Load { pointer } => {
                let size = self.size(self.behind(ty(*pointer)));
                let at = self.value(call, *pointer)?[0] as usize;
                self.memory[at..at + size].into()
            }
            Expression::Unary { op, expr } => {
                math::unary(*op, kind(*expr)?, &self.value(call, *expr)?)
            }
            Expression::Binary { op, left, right } => {
                let (first, second) = (self.value(call, *left)?, self.value(call, *right)?);
                match (op, product(ty(*left), ty(*right))) {
                    (BinaryOperator::Multiply, Some((by, across))) => {
                        math::product(&first, by, &second, across)
                    }
                    _ => math::binary(*op, kind(*left)?, &first, &second),
                }
            }
            Expression::Select {
                condition,
                accept,
                reject,
            } => {
                let condition = self.value(call, *condition)?;
                let (accept, reject) = (self.value(call, *accept)?, self.value(call, *reject)?);
                math::select(&condition, &accept, &reject)
            }
            Expression::Relational { fun, argument } => {
                let value = self.value(call, *argument)?;
                let numbers = value.iter();
                match fun {
                    RelationalFunction::All => u32::from(numbers.copied().all(|x| x != 0)).into(),
                    RelationalFunction::Any => u32::from(numbers.copied().any(|x| x != 0)).into(),
                    RelationalFunction::IsNan => numbers
                        .map(|x| u32::from(f32::from_bits(*x).is_nan()))
                        .collect(),
                    RelationalFunction::IsInf => numbers
                        .map(|x| u32::from(f32::from_bits(*x).is_infinite()))
                        .collect(),
                }
            }
            Expression::Math {
                fun,
                arg,
                arg1,
                arg2,
                arg3,
            } => {
                let first = self.value(call, *arg)?;
                let mut others = [const { Bits::Few(0, [0; 4]) }; 3];
                for (other, given) in others.iter_mut().zip([arg1, arg2, arg3]) {
                    if let Some(given) = given {
                        *other = self.value(call, *given)?;
                    }
                }
                let [second, third, fourth] = &others;
                let shape = shape(ty(*arg)).unwrap_or_default();
                math::call(*fun, kind(*arg)?, shape, [&first, second, third, fourth])
                    .ok_or(Stop::Unknown)?
            }
            Expression::As { expr, target } => {
                math::convert(kind(*expr)?, target.kind, &self.value(call, *expr)?)
            }
            Expression::Bitcast { expr, .. } => self.value(call, *expr)?,
            _ => return Err(Stop::Unknown),
        })
    }

    /// One part of a value, or a pointer to it if the value is one.
    fn part(&mut self, call: &mut Call<'a>, of: Handle<Expression>, index: u32) -> Result<Bits> {
        let whole = self.value(call, of)?;
        let ty = call.info[of].ty.inner_with(&self.module.types);
        // Past the end is the last one, so nothing else can be read or changed.
        let even = |count: usize, size: usize| ((index as usize).min(count - 1) * size, size);
        let (from, size) = match self.behind(ty) {
            TypeInner::Vector { size, .. } => even(*size as usize, 1),
            TypeInner::ValuePointer {
                size: Some(size), ..
            } => even(*size as usize, 1),
            TypeInner::Matrix { columns, rows, .. } => even(*columns as usize, *rows as usize),
            TypeInner::Array {
                base,
                size: ArraySize::Constant(count),
                ..
            } => even(count.get() as usize, self.sizes[base.index()]),
            TypeInner::Struct { members, .. } => {
                let size = |at: usize| self.sizes[members[at].ty.index()];
                let index = index as usize;
                ((0..index).map(size).sum(), size(index))
            }
            _ => return Err(Stop::Unknown),
        };
        Ok(match ty.pointer_space() {
            Some(_) => (whole[0] + from as u32).into(),
            None => whole[from..from + size].into(),
        })
    }

    /// A value that stands outside of all functions.
    pub(super) fn constant(&self, expression: Handle<Expression>) -> Result<Bits> {
        Ok(match &self.module.global_expressions[expression] {
            Expression::Literal(literal) => number(literal)?,
            Expression::Constant(constant) => self.constants[constant.index()].clone(),
            Expression::ZeroValue(ty) => Bits::zeros(self.sizes[ty.index()]),
            Expression::Compose { components, .. } => {
                let mut whole = Vec::with_capacity(components.len());
                for part in components {
                    whole.extend_from_slice(&self.constant(*part)?);
                }
                whole.into_iter().collect()
            }
            Expression::Splat { size, value } => {
                let value = self.constant(*value)?[0];
                std::iter::repeat_n(value, *size as usize).collect()
            }
            _ => return Err(Stop::Unknown),
        })
    }
}

fn number(literal: &Literal) -> Result<Bits> {
    Ok(match *literal {
        Literal::F32(number) => number.to_bits(),
        Literal::U32(number) => number,
        Literal::I32(number) => number as u32,
        Literal::Bool(is_true) => is_true.into(),
        Literal::AbstractInt(number) => number as u32,
        Literal::AbstractFloat(number) => (number as f32).to_bits(),
        _ => return Err(Stop::Unknown),
    }
    .into())
}

/// The columns and rows of a matrix.
fn shape(ty: &TypeInner) -> Option<math::Shape> {
    match ty {
        TypeInner::Matrix { columns, rows, .. } => Some([*columns as usize, *rows as usize]),
        _ => None,
    }
}

/// If a matrix is multiplied with more than a number: the shape on the left,
/// and how many columns there are on the right.
fn product(left: &TypeInner, right: &TypeInner) -> Option<(math::Shape, usize)> {
    let size = |ty: &TypeInner| match ty {
        TypeInner::Vector { size, .. } => Some(*size as usize),
        _ => None,
    };
    match (shape(left), shape(right)) {
        (Some(left), Some([across, _])) => Some((left, across)),
        (Some(left), None) => size(right).map(|_| (left, 1)),
        (None, Some([across, _])) => size(left).map(|long| ([long, 1], across)),
        (None, None) => None,
    }
}
