//! Runs an author's functions on the processor, one point at a time.
//!
//! `reach` is asked while a scene is described. That has no device, and it has
//! to give the same answer on every computer.
mod bits;
mod expressions;
mod math;

pub(super) use bits::Bits;
use wgpu::naga::{
    ArraySize, Block, Function, GlobalVariable, Handle, Module, Statement, SwitchValue, TypeInner,
    valid::{FunctionInfo, ModuleInfo},
};

/// So much for one point is a mistake. A statement counts one, and so does each
/// expression and each number that it gives, that is stored or that a variable
/// begins with.
const MOST_STEPS: u32 = 1 << 20;

/// And so many numbers in one value, or in all constants outside of functions.
const MOST_NUMBERS: usize = 1 << 16;

/// And so many calls and blocks inside of each other. Each takes up to 1 KB of
/// our own stack.
const MOST_DEEP: usize = 400;

/// To make room for so many expressions of a function takes as long as a step.
const ROOMS: usize = 16;

/// Why a function has no answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    /// It takes more than [`MOST_STEPS`].
    TooLong,
    /// Its values have more than [`MOST_NUMBERS`].
    TooLarge,
    /// It goes deeper than [`MOST_DEEP`].
    TooDeep,
    /// It has something that only a whole pass has. [`super::read`] refuses
    /// what is known today.
    Unknown,
}

type Result<T, E = Stop> = std::result::Result<T, E>;

/// The answer to `source`.
pub(super) type Picture<'a> = &'a mut dyn FnMut([f32; 2]) -> [f32; 4];

/// A module that is ready to run.
pub(super) struct Runner<'a> {
    module: &'a Module,
    info: &'a ModuleInfo,
    /// How many numbers a value of each type has.
    sizes: Vec<usize>,
    constants: Vec<Bits>,
    /// Where each variable outside of a function begins.
    globals: Vec<u32>,
    /// All variables, those of a function behind those of its caller.
    memory: Vec<u32>,
    /// How many calls and blocks are open.
    deep: usize,
    steps: u32,
}

/// One call of a function.
struct Call<'a> {
    function: &'a Function,
    info: &'a FunctionInfo,
    inputs: Vec<Bits>,
    /// Where each of its variables begins.
    variables: Vec<u32>,
    /// What the expressions gave the last time.
    results: Vec<Option<Bits>>,
}

/// Where to go on after a statement.
enum Then {
    Next,
    Break,
    Continue,
    Return(Bits),
}

impl<'a> Runner<'a> {
    pub fn new(module: &'a Module, info: &'a ModuleInfo) -> Result<Self> {
        let mut runner = Self {
            module,
            info,
            sizes: Vec::with_capacity(module.types.len()),
            constants: Vec::with_capacity(module.constants.len()),
            globals: Vec::with_capacity(module.global_variables.len()),
            memory: Vec::new(),
            deep: 0,
            steps: 0,
        };
        // Each stands behind those that it is made of.
        for (_, ty) in module.types.iter() {
            let size = runner.size(&ty.inner);
            if size > MOST_NUMBERS {
                return Err(Stop::TooLarge);
            }
            runner.sizes.push(size);
        }
        let mut numbers = 0;
        for (_, constant) in module.constants.iter() {
            let value = runner.constant(constant.init)?;
            numbers += value.len();
            if numbers > MOST_NUMBERS {
                return Err(Stop::TooLarge);
            }
            runner.constants.push(value);
        }
        Ok(runner)
    }

    /// What the last run has left in a variable outside of functions.
    pub fn variable(&self, variable: Handle<GlobalVariable>) -> u32 {
        self.memory[self.globals[variable.index()] as usize]
    }

    /// Run a function once. Its variables, also those outside of functions,
    /// begin anew each time.
    pub fn run(
        &mut self,
        function: Handle<Function>,
        inputs: Vec<Bits>,
        picture: Picture,
    ) -> Result<Bits> {
        (self.deep, self.steps) = (0, 0);
        self.memory.clear();
        self.globals.clear();
        for (_, variable) in self.module.global_variables.iter() {
            let value = match variable.init {
                Some(init) => self.constant(init)?,
                None => Bits::zeros(self.sizes[variable.ty.index()]),
            };
            self.globals.push(self.memory.len() as u32);
            self.memory.extend_from_slice(&value);
        }
        self.call(function, inputs, picture)
    }

    fn call(
        &mut self,
        function: Handle<Function>,
        inputs: Vec<Bits>,
        picture: Picture,
    ) -> Result<Bits> {
        let info = &self.info[function];
        let function = &self.module.functions[function];
        if function.name.as_deref() == Some("source") {
            let at = &inputs[0];
            let color = picture([f32::from_bits(at[0]), f32::from_bits(at[1])]);
            return Ok(color.as_slice().into());
        }
        self.step(function.expressions.len() / ROOMS)?;
        let mut call = Call {
            function,
            info,
            inputs,
            variables: Vec::with_capacity(function.local_variables.len()),
            results: vec![None; function.expressions.len()],
        };
        let before = self.memory.len();
        for (_, variable) in function.local_variables.iter() {
            let value = match variable.init {
                Some(init) => self.value(&mut call, init)?,
                None => Bits::zeros(self.sizes[variable.ty.index()]),
            };
            self.step(value.len())?;
            call.variables.push(self.memory.len() as u32);
            self.memory.extend_from_slice(&value);
        }
        let then = self.block(&mut call, &function.body, picture)?;
        self.memory.truncate(before);
        Ok(match then {
            Then::Return(value) => value,
            _ => Bits::zeros(0),
        })
    }

    fn block(&mut self, call: &mut Call<'a>, block: &'a Block, picture: Picture) -> Result<Then> {
        // A function has at least one, so this counts calls, too.
        self.deep += 1;
        if self.deep > MOST_DEEP {
            return Err(Stop::TooDeep);
        }
        let then = self.statements(call, block, picture)?;
        self.deep -= 1;
        Ok(then)
    }

    fn statements(
        &mut self,
        call: &mut Call<'a>,
        block: &'a Block,
        picture: Picture,
    ) -> Result<Then> {
        for statement in block.iter() {
            self.step(1)?;
            let then = match statement {
                Statement::Emit(range) => {
                    for expression in range.clone() {
                        let value = self.work_out(call, expression)?;
                        self.step(1 + value.len())?;
                        call.results[expression.index()] = Some(value);
                    }
                    Then::Next
                }
                Statement::Block(block) => self.block(call, block, picture)?,
                Statement::If {
                    condition,
                    accept,
                    reject,
                } => {
                    let is_true = self.value(call, *condition)?[0] != 0;
                    let block = if is_true { accept } else { reject };
                    self.block(call, block, picture)?
                }
                Statement::Switch { selector, cases } => {
                    let selector = self.value(call, *selector)?[0];
                    let fits = |value: &SwitchValue| match value {
                        SwitchValue::I32(value) => *value as u32 == selector,
                        SwitchValue::U32(value) => *value == selector,
                        SwitchValue::Default => false,
                    };
                    let case = cases.iter().position(|case| fits(&case.value));
                    let default = || {
                        cases
                            .iter()
                            .position(|case| case.value == SwitchValue::Default)
                    };
                    let mut then = Then::Next;
                    for case in &cases[case.or_else(default).unwrap_or(cases.len())..] {
                        then = self.block(call, &case.body, picture)?;
                        if !case.fall_through || !matches!(then, Then::Next) {
                            break;
                        }
                    }
                    match then {
                        Then::Break => Then::Next,
                        then => then,
                    }
                }
                Statement::Loop {
                    body,
                    continuing,
                    break_if,
                } => loop {
                    self.step(1)?;
                    match self.block(call, body, picture)? {
                        Then::Break => break Then::Next,
                        Then::Return(value) => break Then::Return(value),
                        Then::Next | Then::Continue => {}
                    }
                    self.block(call, continuing, picture)?;
                    if let Some(enough) = break_if
                        && self.value(call, *enough)?[0] != 0
                    {
                        break Then::Next;
                    }
                },
                Statement::Break => Then::Break,
                Statement::Continue => Then::Continue,
                Statement::Return { value } => Then::Return(match value {
                    Some(value) => self.value(call, *value)?,
                    None => Bits::zeros(0),
                }),
                Statement::Store { pointer, value } => {
                    let at = self.value(call, *pointer)?[0] as usize;
                    let value = self.value(call, *value)?;
                    self.step(value.len())?;
                    self.memory[at..at + value.len()].copy_from_slice(&value);
                    Then::Next
                }
                Statement::Call {
                    function,
                    arguments,
                    result,
                } => {
                    let inputs = arguments.iter().map(|input| self.value(call, *input));
                    let inputs = inputs.collect::<Result<_>>()?;
                    let value = self.call(*function, inputs, picture)?;
                    if let Some(result) = result {
                        call.results[result.index()] = Some(value);
                    }
                    Then::Next
                }
                _ => return Err(Stop::Unknown),
            };
            if !matches!(then, Then::Next) {
                return Ok(then);
            }
        }
        Ok(Then::Next)
    }

    fn step(&mut self, count: usize) -> Result<()> {
        self.steps += count as u32;
        if self.steps > MOST_STEPS {
            return Err(Stop::TooLong);
        }
        Ok(())
    }

    /// The type that a pointer points to, or the type itself.
    fn behind(&self, ty: &'a TypeInner) -> &'a TypeInner {
        match ty {
            TypeInner::Pointer { base, .. } => &self.module.types[*base].inner,
            _ => ty,
        }
    }

    /// How many numbers a value of this type has.
    fn size(&self, ty: &TypeInner) -> usize {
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
            } => self.sizes[base.index()].saturating_mul(count.get() as usize),
            TypeInner::Struct { members, .. } => {
                let sizes = members.iter().map(|member| self.sizes[member.ty.index()]);
                sizes.sum()
            }
            _ => 1,
        }
    }
}

#[cfg(test)]
mod tests;
