//! The values that a function works with.
use std::{ops::Deref, rc::Rc};

/// A value of any type, as its numbers one after another without gaps. Each is
/// the 32 bits of an `f32`, `i32` or `u32`, or 0 or 1 for a `bool`. A matrix
/// comes column by column. A pointer is where the value begins in the memory.
#[derive(Clone, Debug)]
pub(in crate::look) enum Bits {
    /// Most values are this small, and there are many of them.
    Few(u8, [u32; 4]),
    Many(Rc<[u32]>),
}

impl Bits {
    pub fn zeros(count: usize) -> Self {
        std::iter::repeat_n(0, count).collect()
    }
}

impl Deref for Bits {
    type Target = [u32];

    fn deref(&self) -> &[u32] {
        match self {
            Self::Few(count, numbers) => &numbers[..usize::from(*count)],
            Self::Many(numbers) => numbers,
        }
    }
}

impl FromIterator<u32> for Bits {
    fn from_iter<T: IntoIterator<Item = u32>>(numbers: T) -> Self {
        let mut numbers = numbers.into_iter();
        let mut few = [0; 4];
        for (count, place) in few.iter_mut().enumerate() {
            match numbers.next() {
                Some(number) => *place = number,
                None => return Self::Few(count as u8, few),
            }
        }
        match numbers.next() {
            Some(fifth) => Self::Many(few.into_iter().chain([fifth]).chain(numbers).collect()),
            None => Self::Few(4, few),
        }
    }
}

impl From<u32> for Bits {
    fn from(number: u32) -> Self {
        Self::Few(1, [number, 0, 0, 0])
    }
}

impl From<&[u32]> for Bits {
    fn from(numbers: &[u32]) -> Self {
        numbers.iter().copied().collect()
    }
}

/// The numbers of an `f32` or a vector of them.
impl From<&[f32]> for Bits {
    fn from(numbers: &[f32]) -> Self {
        numbers.iter().map(|number| number.to_bits()).collect()
    }
}
