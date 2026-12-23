use crate::Items;

/// Planes in space, as a camera sees them.
///
/// Space is measured in scene units, with x to the right, y down and z toward
/// the viewer. What a ray through the lens meets nearer to the camera covers
/// what it meets farther away, so planes can cross. Of two planes at the same
/// distance the later one covers the earlier one. All distances run straight
/// ahead, the way the camera looks.
#[derive(Clone, Debug, PartialEq)]
pub struct Space {
    pub lens: Lens,
    /// Every plane in front of the camera, in file order.
    pub planes: Vec<Plane>,
}

/// Where the camera is and how its lens draws. Unturned it looks straight at
/// the scene, against z.
///
/// What is `x` to the side and `d` ahead lands `x / d * focal_length_mm /
/// sensor_width_mm` of the scene's width beside its middle. Up and down go by
/// the same measure. Light reaches a pixel through the whole opening, a disk
/// with the radius `focal_length_mm / (2000 * meters_per_unit * f_stop)` in
/// scene units, and all its rays meet at `focus_distance`. What one ray meets
/// mixes as stored colors, like anything else. The rays are averaged as light.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lens {
    /// In scene units.
    pub position: [f64; 3],
    /// Degrees about x, then y, then z, turned like a [`Plane`].
    pub rotation: [f64; 3],
    pub focal_length_mm: f64,
    pub sensor_width_mm: f64,
    /// Zero draws everything sharp.
    pub f_stop: f64,
    /// How far away things are sharp, in scene units.
    pub focus_distance: f64,
    pub meters_per_unit: f64,
    /// Nothing nearer is seen, in scene units.
    pub near: f64,
    /// Nothing farther is seen, in scene units.
    pub far: f64,
}

/// A flat sheet of artwork that stands in space.
#[derive(Clone, Debug, PartialEq)]
pub struct Plane {
    /// Where the plane's own zero point stands, in scene units.
    pub position: [f64; 3],
    /// Degrees about x, then y, then z. A small turn about x brings the lower
    /// edge nearer, about y it takes the right edge away, and about z it goes
    /// clockwise.
    pub rotation: [f64; 3],
    pub sheet: Sheet,
    /// In the plane's units, which are as long as scene units.
    pub items: Items,
}

/// The part of a plane that the camera can see, and how finely it has to be
/// painted to look sharp from there. Past its edge it is see-through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sheet {
    /// Its top left corner, in the plane's units.
    pub origin: [f64; 2],
    pub pixels_per_unit: f64,
    /// Pixels across and down. Zero when none of the plane's artwork can be
    /// seen. The plane then holds nothing.
    pub size: [u32; 2],
}
