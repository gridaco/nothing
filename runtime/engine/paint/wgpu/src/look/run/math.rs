//! What the operators and functions of WGSL do with numbers.
//!
//! Where WGSL leaves a result open, such as for a division by zero, this gives
//! what most cards do.
use super::bits::Bits;
use std::iter::zip;
use wgpu::naga::{BinaryOperator, MathFunction, ScalarKind, UnaryOperator};

fn f(bits: u32) -> f32 {
    f32::from_bits(bits)
}

/// Number by number. One number goes with every number of a vector.
fn each<const N: usize>(values: [&[u32]; N], work: impl Fn([u32; N]) -> u32) -> Bits {
    let count = values.iter().map(|value| value.len()).max().unwrap_or(0);
    let pick = |value: &[u32], at| {
        if value.len() == 1 {
            value[0]
        } else {
            value[at]
        }
    };
    (0..count)
        .map(|at| work(values.map(|value| pick(value, at))))
        .collect()
}

pub(super) fn unary(operator: UnaryOperator, kind: ScalarKind, value: &[u32]) -> Bits {
    each([value], |[x]| match operator {
        UnaryOperator::Negate if kind == ScalarKind::Float => (-f(x)).to_bits(),
        UnaryOperator::Negate => x.wrapping_neg(),
        UnaryOperator::LogicalNot => x ^ 1,
        UnaryOperator::BitwiseNot => !x,
    })
}

/// An operator between two values of a kind, unless one is a matrix that is
/// multiplied with a vector or another matrix.
pub(super) fn binary(
    operator: BinaryOperator,
    kind: ScalarKind,
    left: &[u32],
    right: &[u32],
) -> Bits {
    use BinaryOperator as Op;
    let compared = |[a, b]: [u32; 2]| match kind {
        ScalarKind::Float => f(a).partial_cmp(&f(b)),
        ScalarKind::Sint => Some((a as i32).cmp(&(b as i32))),
        _ => Some(a.cmp(&b)),
    };
    each([left, right], |[a, b]| {
        let order = compared([a, b]);
        let is = |wanted: bool| u32::from(wanted);
        match operator {
            Op::Equal => is(order.is_some_and(|order| order.is_eq())),
            Op::NotEqual => is(!order.is_some_and(|order| order.is_eq())),
            Op::Less => is(order.is_some_and(|order| order.is_lt())),
            Op::LessEqual => is(order.is_some_and(|order| order.is_le())),
            Op::Greater => is(order.is_some_and(|order| order.is_gt())),
            Op::GreaterEqual => is(order.is_some_and(|order| order.is_ge())),
            Op::And | Op::LogicalAnd => a & b,
            Op::InclusiveOr | Op::LogicalOr => a | b,
            Op::ExclusiveOr => a ^ b,
            Op::ShiftLeft => a.wrapping_shl(b),
            Op::ShiftRight if kind == ScalarKind::Sint => (a as i32).wrapping_shr(b) as u32,
            Op::ShiftRight => a.wrapping_shr(b),
            _ if kind == ScalarKind::Float => {
                let (a, b) = (f(a), f(b));
                let result = match operator {
                    Op::Add => a + b,
                    Op::Subtract => a - b,
                    Op::Multiply => a * b,
                    Op::Divide => a / b,
                    _ => a % b,
                };
                result.to_bits()
            }
            Op::Add => a.wrapping_add(b),
            Op::Subtract => a.wrapping_sub(b),
            Op::Multiply => a.wrapping_mul(b),
            // WGSL says what a whole number divided by zero gives.
            Op::Divide if b == 0 => a,
            Op::Divide if kind == ScalarKind::Sint => (a as i32).wrapping_div(b as i32) as u32,
            Op::Divide => a / b,
            Op::Modulo if b == 0 => 0,
            Op::Modulo if kind == ScalarKind::Sint => (a as i32).wrapping_rem(b as i32) as u32,
            Op::Modulo => a % b,
        }
    })
}

/// Number by number, the second one where it is true and the third where not.
pub(super) fn select(condition: &[u32], accept: &[u32], reject: &[u32]) -> Bits {
    each([condition, accept, reject], |[is_true, yes, no]| {
        if is_true != 0 { yes } else { no }
    })
}

/// Like most cards, not a number becomes the lower end.
fn limited(x: f32, low: f32, high: f32) -> f32 {
    x.max(low).min(high)
}

/// Columns and rows.
pub(super) type Shape = [usize; 2];

/// Two matrices multiplied. A vector on the left is a matrix of one row, one on
/// the right a matrix of one column.
pub(super) fn product(left: &[u32], by: Shape, right: &[u32], across: usize) -> Bits {
    let [between, rows] = by;
    let at = |column: usize, row: usize| -> u32 {
        let sum: f32 = (0..between)
            .map(|k| f(left[k * rows + row]) * f(right[column * between + k]))
            .sum();
        sum.to_bits()
    };
    (0..across)
        .flat_map(|column| (0..rows).map(move |row| (column, row)))
        .map(|(column, row)| at(column, row))
        .collect()
}

/// A number, or each of a vector, as another kind of number.
pub(super) fn convert(from: ScalarKind, to: ScalarKind, value: &[u32]) -> Bits {
    use ScalarKind::{Bool, Float, Sint, Uint};
    each([value], |[x]| match (from, to) {
        (Float, Sint) => f(x) as i32 as u32,
        (Float, Uint) => f(x) as u32,
        (Float, Bool) => u32::from(f(x) != 0.),
        (Sint, Float) => (x as i32 as f32).to_bits(),
        (Uint | Bool, Float) => (x as f32).to_bits(),
        (Sint | Uint, Bool) => u32::from(x != 0),
        _ => x,
    })
}

/// A function of WGSL. The kind and the shape are those of its first input.
pub(super) fn call(
    function: MathFunction,
    kind: ScalarKind,
    [columns, rows]: Shape,
    inputs: [&[u32]; 4],
) -> Option<Bits> {
    use MathFunction as Fun;
    let [a, b, c, d] = inputs;
    let one = |work: fn(f32) -> f32| each([a], |[x]| work(f(x)).to_bits());
    let two = |work: fn(f32, f32) -> f32| each([a, b], |[x, y]| work(f(x), f(y)).to_bits());
    let three = |work: fn(f32, f32, f32) -> f32| {
        each([a, b, c], |[x, y, z]| work(f(x), f(y), f(z)).to_bits())
    };
    let numbers = |list: &[f32]| Some(Bits::from(list));
    let is_float = kind == ScalarKind::Float;
    let is_signed = kind == ScalarKind::Sint;
    let less = |x: u32, y: u32| {
        if is_signed {
            (x as i32) < y as i32
        } else {
            x < y
        }
    };
    let smaller = |x, y| if less(y, x) { y } else { x };
    let larger = |x, y| if less(x, y) { y } else { x };
    Some(match function {
        Fun::Abs if is_float => one(f32::abs),
        Fun::Abs if is_signed => each([a], |[x]| (x as i32).wrapping_abs() as u32),
        Fun::Abs => a.into(),
        Fun::Min if is_float => two(f32::min),
        Fun::Min => each([a, b], |[x, y]| smaller(x, y)),
        Fun::Max if is_float => two(f32::max),
        Fun::Max => each([a, b], |[x, y]| larger(x, y)),
        Fun::Clamp if is_float => three(limited),
        Fun::Clamp => each([a, b, c], |[x, low, high]| smaller(larger(x, low), high)),
        Fun::Saturate => one(|x| limited(x, 0., 1.)),
        Fun::Sign if is_float => one(|x| {
            if x == 0. || x.is_nan() {
                0.
            } else {
                x.signum()
            }
        }),
        Fun::Sign => each([a], |[x]| (x as i32).signum() as u32),
        Fun::Cos => one(f32::cos),
        Fun::Cosh => one(f32::cosh),
        Fun::Sin => one(f32::sin),
        Fun::Sinh => one(f32::sinh),
        Fun::Tan => one(f32::tan),
        Fun::Tanh => one(f32::tanh),
        Fun::Acos => one(f32::acos),
        Fun::Asin => one(f32::asin),
        Fun::Atan => one(f32::atan),
        Fun::Atan2 => two(f32::atan2),
        Fun::Asinh => one(f32::asinh),
        Fun::Acosh => one(f32::acosh),
        Fun::Atanh => one(f32::atanh),
        Fun::Radians => one(f32::to_radians),
        Fun::Degrees => one(f32::to_degrees),
        Fun::Ceil => one(f32::ceil),
        Fun::Floor => one(f32::floor),
        Fun::Round => one(f32::round_ties_even),
        Fun::Fract => one(|x| x - x.floor()),
        Fun::Trunc => one(f32::trunc),
        Fun::Modf => {
            let whole = one(f32::trunc);
            let rest = two_of(a, &whole, |x, whole| x - whole);
            rest.iter().chain(whole.iter()).copied().collect()
        }
        Fun::Frexp => {
            let rest = each([a], |[x]| split(f(x)).0.to_bits());
            let power = each([a], |[x]| split(f(x)).1 as u32);
            rest.iter().chain(power.iter()).copied().collect()
        }
        Fun::Ldexp => each([a, b], |[x, power]| {
            {
                let power = (power as i32).clamp(-400, 400);
                (f64::from(f(x)) * 2f64.powi(power)) as f32
            }
            .to_bits()
        }),
        Fun::Exp => one(f32::exp),
        Fun::Exp2 => one(f32::exp2),
        Fun::Log => one(f32::ln),
        Fun::Log2 => one(f32::log2),
        Fun::Pow => two(f32::powf),
        Fun::Sqrt => one(f32::sqrt),
        Fun::InverseSqrt => one(|x| 1. / x.sqrt()),
        Fun::Fma => three(|x, y, z| x * y + z),
        Fun::Mix => three(|x, y, share| x * (1. - share) + y * share),
        Fun::Step => two(|edge, x| if edge <= x { 1. } else { 0. }),
        Fun::SmoothStep => three(|low, high, x| {
            let t = limited((x - low) / (high - low), 0., 1.);
            t * t * (3. - 2. * t)
        }),
        Fun::Dot if is_float => return numbers(&[dot(a, b)]),
        Fun::Dot => {
            let products = zip(a, b).map(|(x, y)| x.wrapping_mul(*y));
            products.fold(0, u32::wrapping_add).into()
        }
        Fun::Length => return numbers(&[length(a)]),
        Fun::Distance => return numbers(&[length(&two(|x, y| x - y))]),
        Fun::Normalize => {
            let long = length(a);
            each([a], |[x]| (f(x) / long).to_bits())
        }
        Fun::Cross => {
            let turn = |i: usize, j: usize| f(a[i]) * f(b[j]) - f(a[j]) * f(b[i]);
            return numbers(&[turn(1, 2), turn(2, 0), turn(0, 1)]);
        }
        Fun::FaceForward if dot(c, b) < 0. => a.into(),
        Fun::FaceForward => one(|x| -x),
        Fun::Reflect => {
            let along = 2. * dot(b, a);
            each([a, b], |[x, n]| (f(x) - along * f(n)).to_bits())
        }
        Fun::Refract => {
            let (along, eta) = (dot(b, a), f(c[0]));
            let rest = 1. - eta * eta * (1. - along * along);
            each([a, b], |[x, n]| {
                if rest < 0. {
                    0.
                } else {
                    eta * f(x) - (eta * along + rest.sqrt()) * f(n)
                }
                .to_bits()
            })
        }
        Fun::Transpose => (0..rows)
            .flat_map(|row| (0..columns).map(move |column| a[column * rows + row]))
            .collect(),
        Fun::Determinant => {
            let whole: Vec<_> = a.iter().map(|x| f(*x)).collect();
            return numbers(&[determinant(&whole, rows)]);
        }
        Fun::CountTrailingZeros => each([a], |[x]| x.trailing_zeros()),
        Fun::CountLeadingZeros => each([a], |[x]| x.leading_zeros()),
        Fun::CountOneBits => each([a], |[x]| x.count_ones()),
        Fun::ReverseBits => each([a], |[x]| x.reverse_bits()),
        Fun::FirstTrailingBit => each([a], |[x]| match x {
            0 => u32::MAX,
            _ => x.trailing_zeros(),
        }),
        Fun::FirstLeadingBit => each([a], |[x]| {
            // The highest bit that isn't the sign.
            let x = if is_signed && (x as i32) < 0 { !x } else { x };
            31u32.wrapping_sub(x.leading_zeros())
        }),
        Fun::ExtractBits => {
            let (from, count) = field(b[0], c[0]);
            each([a], |[x]| match 32 - count {
                32 => 0,
                left if is_signed => (((x << (left - from)) as i32) >> left) as u32,
                left => (x << (left - from)) >> left,
            })
        }
        Fun::InsertBits => {
            let (from, count) = field(c[0], d[0]);
            let mask = match count {
                0 => 0,
                _ => (u32::MAX >> (32 - count)) << from,
            };
            each([a, b], |[x, new]| {
                x & !mask | new.checked_shl(from).unwrap_or(0) & mask
            })
        }
        _ => return packed(function, a, b),
    })
}

fn two_of(a: &[u32], b: &[u32], work: fn(f32, f32) -> f32) -> Bits {
    each([a, b], |[x, y]| work(f(x), f(y)).to_bits())
}

fn dot(a: &[u32], b: &[u32]) -> f32 {
    zip(a, b).map(|(x, y)| f(*x) * f(*y)).sum()
}

fn length(a: &[u32]) -> f32 {
    dot(a, a).sqrt()
}

/// A matrix of `size` columns and rows.
fn determinant(matrix: &[f32], size: usize) -> f32 {
    if size == 1 {
        return matrix[0];
    }
    let without = |column: usize| -> Vec<f32> {
        let others = (0..size).filter(|other| *other != column);
        others
            .flat_map(|other| matrix[other * size + 1..(other + 1) * size].to_vec())
            .collect()
    };
    let part = |column: usize| {
        let sign = if column.is_multiple_of(2) { 1. } else { -1. };
        sign * matrix[column * size] * determinant(&without(column), size - 1)
    };
    (0..size).map(part).sum()
}

/// A number from a half to one, and the power of two that it is multiplied by.
fn split(x: f32) -> (f32, i32) {
    if x == 0. || !x.is_finite() {
        return (x, 0);
    }
    let mut rest = f64::from(x);
    let mut power = 0;
    while rest.abs() >= 1. {
        rest /= 2.;
        power += 1;
    }
    while rest.abs() < 0.5 {
        rest *= 2.;
        power -= 1;
    }
    (rest as f32, power)
}

/// The bits that a function about bits means, as far as there are any.
fn field(from: u32, count: u32) -> (u32, u32) {
    let from = from.min(32);
    (from, count.min(32 - from))
}

/// The functions that put several small numbers into one, and get them out.
fn packed(function: MathFunction, a: &[u32], b: &[u32]) -> Option<Bits> {
    use MathFunction as Fun;
    let pack = |width: usize, work: &dyn Fn(u32) -> u32| -> Bits {
        let mask = u32::MAX >> (32 - width);
        let parts = a.iter().enumerate();
        let joined = parts.fold(0, |sum, (at, x)| sum | (work(*x) & mask) << (at * width));
        joined.into()
    };
    let unpack = |width: usize, work: &dyn Fn(i32) -> u32| -> Bits {
        let parts = 0..32 / width;
        // With its sign. Whoever doesn't want one takes it away.
        let part = |at: usize| (a[0] << (32 - width - at * width)) as i32 >> (32 - width);
        parts.map(|at| work(part(at))).collect()
    };
    let signed = |most: f32| move |x| (limited(f(x), -1., 1.) * most).round() as i32 as u32;
    let unsigned = |most: f32| move |x| (limited(f(x), 0., 1.) * most).round() as u32;
    let from_signed = |most: f32| move |x: i32| (x as f32 / most).max(-1.).to_bits();
    let from_unsigned = |mask: i32| move |x: i32| ((x & mask) as f32 / mask as f32).to_bits();
    let bytes = |x: u32| x.to_le_bytes();
    Some(match function {
        Fun::Pack4x8snorm => pack(8, &signed(127.)),
        Fun::Pack4x8unorm => pack(8, &unsigned(255.)),
        Fun::Pack2x16snorm => pack(16, &signed(32767.)),
        Fun::Pack2x16unorm => pack(16, &unsigned(65535.)),
        Fun::Pack2x16float => pack(16, &|x| u32::from(to_half(f(x)))),
        Fun::Pack4xI8 | Fun::Pack4xU8 => pack(8, &|x| x),
        Fun::Pack4xI8Clamp => pack(8, &|x| (x as i32).clamp(-128, 127) as u32),
        Fun::Pack4xU8Clamp => pack(8, &|x| x.min(255)),
        Fun::Unpack4x8snorm => unpack(8, &from_signed(127.)),
        Fun::Unpack4x8unorm => unpack(8, &from_unsigned(0xff)),
        Fun::Unpack2x16snorm => unpack(16, &from_signed(32767.)),
        Fun::Unpack2x16unorm => unpack(16, &from_unsigned(0xffff)),
        Fun::Unpack2x16float => unpack(16, &|x| from_half(x as u16).to_bits()),
        Fun::Unpack4xI8 => unpack(8, &|x| x as u32),
        Fun::Unpack4xU8 => unpack(8, &|x| x as u32 & 0xff),
        Fun::QuantizeToF16 => each([a], |[x]| from_half(to_half(f(x))).to_bits()),
        Fun::Dot4U8Packed => {
            let products = zip(bytes(a[0]), bytes(b[0]));
            products
                .map(|(x, y)| u32::from(x) * u32::from(y))
                .sum::<u32>()
                .into()
        }
        Fun::Dot4I8Packed => {
            let products = zip(bytes(a[0]), bytes(b[0]));
            let products = products.map(|(x, y)| i32::from(x as i8) * i32::from(y as i8));
            (products.sum::<i32>() as u32).into()
        }
        _ => return None,
    })
}

/// The closest number that has 16 bits.
fn to_half(x: f32) -> u16 {
    let sign = (x.to_bits() >> 16) as u16 & 0x8000;
    let size = x.abs();
    let bits = if x.is_nan() {
        0x7e00
    } else if size >= 65520. {
        0x7c00
    } else if size < 2f32.powi(-14) {
        (size * 2f32.powi(24)).round_ties_even() as u16
    } else {
        let power = (size.to_bits() >> 23) as i32 - 127;
        let rest = (size / 2f32.powi(power) - 1.) * 1024.;
        // A rest that is rounded up to a whole goes on into the power.
        ((power + 15) as u16 * 1024) + rest.round_ties_even() as u16
    };
    sign | bits
}

fn from_half(bits: u16) -> f32 {
    let rest = f32::from(bits & 0x3ff);
    let size = match bits >> 10 & 0x1f {
        0 => rest * 2f32.powi(-24),
        31 if rest == 0. => f32::INFINITY,
        31 => f32::NAN,
        power => (1. + rest / 1024.) * 2f32.powi(i32::from(power) - 15),
    };
    if bits & 0x8000 == 0 { size } else { -size }
}
