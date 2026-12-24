use crate::{Color, Outline, Shared};
use std::path::PathBuf;

/// One step that changes the image of a merged group. It works on light, on
/// what the step before it left. The image has no edge: what stands out of
/// sight counts too, and where nothing stands it is see-through. Lengths are
/// in the group's units, so a blur is turned and stretched with the group.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// Softens the image. `sigma` is the standard deviation of a Gaussian.
    Blur { sigma: f32 },
    /// Lays the image's shadow under it: its alpha, softened and moved, in
    /// the shadow's color.
    DropShadow(Shadow),
    /// Shades the image along its inside edges, as if it were a hole and what
    /// is around it cast the shadow. With the image's alpha `a`, the same
    /// alpha softened and moved `b`, and `q = color.alpha * (1 - b)`, each
    /// channel becomes `(1 - q) * channel + q * a * color`, and `a` stays.
    InnerShadow(Shadow),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// How soft it is, as the standard deviation of a Gaussian.
    pub sigma: f32,
    /// How far it falls to the right and down.
    pub offset: [f32; 2],
    /// Stored like any color. An [`Effect`] turns it into light first.
    pub color: Color,
}

/// A file in which somebody wrote a step of their own, in WGSL. It declares a
/// function `effect` that says which color belongs at a point.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shader {
    /// How people know the file. It stands in front of every mistake in it.
    pub file: PathBuf,
    pub text: String,
}

/// What the scene gives a [`Shader`] for one of its controls. Those are the
/// inputs of `effect` after the point and the color there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Input {
    Number(f32),
    Color(Color),
}

/// A Gaussian reads so many deviations far, that of an [`Effect`] as well as
/// that of glass. Next to nothing is left of it past that.
pub const GAUSSIAN_DEVIATIONS: f64 = 3.;

/// How a group softens what is painted below it. The blur works on light.
///
/// It reads all that is painted so far on the image the group stands on: the
/// one of the nearest merged group or mask around it, which is see-through at
/// first, or else the one of its scene, which begins with the background.
///
/// That image ends at the edges of the scene, and past its end its outermost
/// colors go on. Inside a group with effects, in the same scene, it goes on
/// past those edges as far as the effects read, and what really stands there
/// counts. A shadow reads as far away as it falls, and a Gaussian
/// [`GAUSSIAN_DEVIATIONS`] farther. On a plane the image has no end.
#[derive(Clone, Debug, PartialEq)]
pub struct Behind {
    /// The standard deviation of the Gaussian, in the group's units. It is
    /// turned and stretched with the group.
    pub sigma: f32,
    /// Only what is below this outline is softened, in the group's units.
    /// Along its edge, sharp and softened mix as light. Without one the
    /// group's mask and clip are the only limits.
    pub within: Option<Shared<Outline>>,
}

/// The shadow of a box, in the units of what holds it. The box itself is not
/// painted with it. It is one color, and only how much of it shows is softened.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxShadow {
    /// The edge of the box. An outer shadow shows only outside it, an inset
    /// one only inside it.
    pub edge: Shared<Outline>,
    /// The box after its shadow was spread. It casts an outer shadow. An
    /// inset one is cast by everything around it. `None` when the spread left
    /// nothing of it.
    pub caster: Option<Outline>,
    pub shadow: Shadow,
    pub inset: bool,
}
