/// Where a thing stands in what holds it: moved, scaled, turned or slanted.
///
/// The point `[x, y]` of the thing lands on `[a x + b y + c, d x + e y + f]`,
/// where `across` is `[a, b, c]` and `down` is `[d, e, f]`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub across: [f32; 3],
    pub down: [f32; 3],
}

impl Place {
    /// The thing uses the units of what holds it, from the same corner.
    pub const HERE: Self = Self {
        across: [1., 0., 0.],
        down: [0., 1., 0.],
    };
}

impl Default for Place {
    fn default() -> Self {
        Self::HERE
    }
}
