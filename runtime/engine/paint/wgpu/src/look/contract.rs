//! What an author's shader and the engine agree on: what a file declares, and
//! what it finds there.
//!
//! Everyone else in this folder asks here. Elsewhere, these names only stand in
//! sentences for an author.
use super::run::Bits;
use crate::soften::light;
use nothing_picture::{Bounds, Value};
use wgpu::naga::{Function, FunctionArgument, Handle, Module, Scalar, Type, TypeInner, VectorSize};

/// What a file has to declare: which color belongs at a point. It gets the point,
/// the color there, and a value for each of its controls.
pub(super) const EFFECT: &str = "effect";
pub(super) const EFFECT_FORM: &str = "fn effect(p: vec2f, color: vec4f, ..) -> vec4f";

/// What it can declare: how far it paints past its box. It gets the same values.
pub(super) const REACH: &str = "reach";

/// The inputs of `effect` that are its controls, if it has the right form.
pub(super) fn controls<'a>(
    module: &Module,
    effect: &'a Function,
) -> Option<&'a [FunctionArgument]> {
    let ty = |ty: Handle<Type>| &module.types[ty].inner;
    let is_color = |ty: &TypeInner| Kind::of(ty) == Some(Kind::Color);
    let [point, color, controls @ ..] = &effect.arguments[..] else {
        return None;
    };
    let is_point = matches!(
        ty(point.ty),
        TypeInner::Vector {
            size: VectorSize::Bi,
            scalar: Scalar::F32,
        }
    );
    let result = effect.result.as_ref()?;
    let fits = is_point && is_color(ty(color.ty)) && is_color(ty(result.ty));
    fits.then_some(controls)
}

/// The form of `reach` in a file whose `effect` has these controls.
pub(super) fn reach_form(controls: &[Control]) -> String {
    let inputs = controls.iter();
    let inputs = inputs.map(|control| format!("{}: {}", control.name, control.kind.ty()));
    let inputs: Vec<_> = inputs.collect();
    format!("fn {REACH}({}) -> f32", inputs.join(", "))
}

/// An input of the function `effect` after the point and the color. The scene
/// says what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Control {
    pub name: String,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Number,
    Color,
}

impl Kind {
    pub(super) const ALL: [Self; 2] = [Self::Number, Self::Color];

    /// What an author writes for it.
    pub(super) fn ty(self) -> &'static str {
        match self {
            Self::Number => "f32",
            Self::Color => "vec4f",
        }
    }

    /// Which part of a [`row`] holds it.
    pub(super) fn part(self) -> &'static str {
        match self {
            Self::Number => ".x",
            Self::Color => "",
        }
    }

    /// The kind of an input of this type.
    pub(super) fn of(ty: &TypeInner) -> Option<Self> {
        match ty {
            TypeInner::Scalar(Scalar::F32) => Some(Self::Number),
            TypeInner::Vector {
                size: VectorSize::Quad,
                scalar: Scalar::F32,
            } => Some(Self::Color),
            _ => None,
        }
    }
}

/// What the scene says for a control, as a shader gets it. A color is light,
/// multiplied by its alpha.
pub(super) fn given(value: &Value) -> Bits {
    match value {
        Value::Number(number) => number.to_bits().into(),
        Value::Color(color) => {
            let [red, green, blue, alpha] = light(color);
            let color = [red * alpha, green * alpha, blue * alpha, alpha];
            color.as_slice().into()
        }
    }
}

/// The same in one of the rows of numbers that a device gets.
pub(super) fn row(value: &Value) -> [f32; 4] {
    let mut row = [0.; 4];
    for (place, &number) in row.iter_mut().zip(&*given(value)) {
        *place = f32::from_bits(number);
    }
    row
}

/// What [`Ours::Bounds`] gives for a box: its left and its upper edge, how wide it
/// is and how high. None of these numbers goes on without an end.
pub(super) fn bounds(around: &Bounds) -> [f32; 4] {
    let ([left, top], [width, height]) = (around.min, around.sides());
    [left, top, width, height].map(|number| (number as f32).clamp(f32::MIN, f32::MAX))
}

/// A function of ours that an author can call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ours {
    /// The color of the picture at any point.
    Source,
    /// The box around the picture.
    Bounds,
}

/// What others know about one.
pub(super) struct About {
    /// What an author calls it.
    pub(super) name: &'static str,
    /// What has to be so before anybody can call it. `reach` is asked earlier.
    pub(super) needs: &'static str,
    /// It stands behind an author's text while the library reads that. Only its
    /// form counts, because nobody runs this one.
    text: &'static str,
    /// The function in `look.wgsl` that a device runs in its place. It counts its
    /// own steps, see [`READ`].
    pub(super) stands: &'static str,
    /// So many expressions and statements are in that, with those of all that it
    /// calls. A test sees to it that this is true.
    pub(super) size: u32,
}

impl Ours {
    pub(super) const ALL: [Self; 2] = [Self::Source, Self::Bounds];

    pub(super) fn about(self) -> About {
        match self {
            Self::Source => About {
                name: "source",
                needs: "there is a picture",
                text: "fn source(q: vec2f) -> vec4f { return vec4f(q, q); }\n",
                stands: "nearby",
                size: 1800,
            },
            Self::Bounds => About {
                name: "bounds",
                needs: "the box is known",
                text: "fn bounds() -> vec4f { return vec4f(); }\n",
                stands: "around",
                size: 11,
            },
        }
    }
}

/// To read the picture takes as long as so many steps, see [`super::stop`]. That
/// is three places of an image, so no pixel reads more than 12,288 of them.
pub(super) const READ: u32 = 256;

/// Names of WGSL in the texts of our functions. An author who gave them another
/// meaning would change it there as well.
const TYPES: [&str; 2] = ["vec2f", "vec4f"];

/// Whether a function of ours has this name.
pub(super) fn is_ours(name: &str) -> bool {
    Ours::ALL.iter().any(|ours| ours.about().name == name)
}

/// Whether an author can't declare anything with this name for all functions.
pub(super) fn is_taken(name: &str) -> bool {
    TYPES.contains(&name) || is_ours(name)
}

/// All names that begin like this are ours, also those that nothing has yet. So
/// what we add later never means something else in an author's file.
pub(super) const RESERVED: &str = "nothing_";

/// An author's text with our functions behind it, so that every place in it stays
/// where it is.
pub(super) fn with_ours(text: &str) -> String {
    let ours = Ours::ALL.map(|ours| ours.about().text);
    format!("{text}\n{}", ours.concat())
}

/// Where our functions stand among an author's.
#[derive(Debug, Default)]
pub(super) struct Found(Vec<(Handle<Function>, Ours)>);

impl Found {
    /// Find them after a text was read [`with_ours`].
    pub(super) fn new(module: &Module) -> Self {
        let found = module.functions.iter().filter_map(|(handle, function)| {
            let is_it = |ours: &Ours| function.name.as_deref() == Some(ours.about().name);
            Some((handle, Ours::ALL.into_iter().find(is_it)?))
        });
        Self(found.collect())
    }

    /// Which one of ours a function is, or none.
    pub(super) fn which(&self, function: Handle<Function>) -> Option<Ours> {
        let (_, ours) = self.0.iter().find(|(handle, _)| *handle == function)?;
        Some(*ours)
    }
}
