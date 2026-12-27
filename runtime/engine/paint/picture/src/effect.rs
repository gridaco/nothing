use crate::{Bounds, Color, Outline, Shared};
use std::path::PathBuf;

/// One step that changes the image of a merged group. It works on light, on
/// what the step before it left. The image has no edge: what stands out of
/// sight counts too, and where nothing stands it is see-through. Lengths are
/// in the group's units, so a blur is turned and stretched with the group.
///
/// The camera of a [`Scene`](crate::Scene) can have some as well. That image
/// has an edge.
#[derive(Clone, Debug, PartialEq)]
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
    /// Says the color of each point anew.
    Look(Look),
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

/// A step that somebody wrote, with what the scene says about it.
///
/// The function of its shader gets a point and the color there. It can look up
/// others with `source`. Between two pixels that goes on evenly from the nearer
/// one, by the smaller of the changes to both sides, in stored colors. So it
/// never gives a color that lies beyond those around it. Points are in the
/// group's units, and colors are light, multiplied by their alpha. What it gives
/// is limited: alpha from 0 to 1, the others from 0 to that, and 0 for what is
/// not a number. Its hard edges cover the share of a pixel that lies on their
/// side, like those of a shape.
///
/// It paints only inside of a box. That is the smallest one along the group's
/// axes that holds everything painted before, also what is out of sight or
/// see-through. On a camera it is the scene. The function finds the box under
/// `bounds`, without what the step itself reaches past it.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub shader: Shared<Shader>,
    /// One for each control, in the order in which the function has them.
    pub values: Vec<Value>,
    /// How much farther than that box it paints, on each side.
    pub reach: f32,
    pub(crate) around: Within,
}

/// The box of a [`Look`], if it has one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Within {
    /// Nothing was painted before it, so it has none.
    Nowhere,
    /// In the group's units.
    Box(Bounds),
    /// All that its camera shows.
    Everywhere,
}

impl Look {
    pub fn new(shader: Shared<Shader>, values: Vec<Value>, reach: f32) -> Self {
        Self {
            shader,
            values,
            reach,
            around: Within::Everywhere,
        }
    }

    /// The box around what it gets. In a group that is known once the group is
    /// closed.
    pub fn around(&self) -> Within {
        self.around
    }

    /// Where it paints: in that box and as far past it as it reaches.
    pub fn within(&self) -> Within {
        match self.around {
            Within::Box(bounds) => Within::Box(bounds.wider(f64::from(self.reach))),
            around => around,
        }
    }
}

/// A file in which somebody wrote a step of their own, in WGSL. It declares a
/// function `effect` that says which color belongs at a point.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Shader {
    /// How people know the file. It stands in front of every mistake in it.
    pub file: PathBuf,
    pub text: String,
}

/// What the scene gives a [`Shader`] for one of its controls. Those are the
/// inputs of `effect` after the point and the color there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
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
/// That image ends at the edges of the scene, and past them its outermost
/// colors go on. What really stands there never counts, not even for glass that
/// lies past them itself and shows through the effects around it. On a plane
/// the image has no end.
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
