use crate::{Color, Outline, Shared};

/// One step that changes a group's finished picture. It works on light, not
/// on stored colors, and counts what is past the picture's edge as
/// see-through. Lengths are in the group's units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// Softens the picture. `sigma` is the standard deviation of a Gaussian.
    Blur { sigma: f32 },
    /// Lays the picture's shadow under it.
    DropShadow(Shadow),
    /// Shades the picture along its inside edges, as if it were a hole and
    /// what is around it cast the shadow. The picture's alpha stays.
    InnerShadow(Shadow),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    /// How soft it is, as the standard deviation of a Gaussian.
    pub sigma: f32,
    /// How far it falls to the right and down.
    pub offset: [f32; 2],
    pub color: Color,
}

/// How a group softens what is painted below it. The blur works on light.
///
/// It reads all that is painted so far on the image the group stands on: the
/// one of the nearest merged group or mask around it, which is see-through at
/// first, or else the one of its scene, which begins with the background. Past
/// the scene's extent the outermost colors go on. A plane has no such edge.
#[derive(Clone, Debug, PartialEq)]
pub struct Behind {
    /// The standard deviation of the Gaussian, in the group's units.
    pub sigma: f32,
    /// Only what is below this outline is softened, in the group's units.
    /// Without one the group's mask and clip are the only limits.
    pub within: Option<Shared<Outline>>,
}

/// The shadow of a box, in the units of what holds it. The box itself is not
/// painted with it.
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
