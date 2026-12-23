//! How what is being described lands on pixels.
use super::view_rect;
use crate::MAX_SURFACE_DIMENSION;
use anyhow::Result;
use nothing_picture::Effect;
use skia_safe::{IRect, M44, Matrix, Rect, RoundOut};

/// From the units a thing is written in to the pixels it is painted on. A
/// scene needs it only to be sharp enough and to bound work: how finely a
/// brush is cut, how large an SVG is drawn, how much of a mark can show.
#[derive(Clone)]
pub(super) struct PixelGrid {
    /// Multiplied one place after the other, as a painter does. Joining two
    /// places first would round differently.
    to_pixels: M44,
    /// The pixels on which anything that stands here can show.
    visible: IRect,
}

impl PixelGrid {
    /// The pixels of a whole image. `scale` is how many a unit takes.
    pub(super) fn new(size: [u32; 2], scale: [f32; 2]) -> Self {
        let [width, height] = size.map(|side| side as i32);
        Self {
            to_pixels: M44::scale(scale[0], scale[1], 1.),
            visible: IRect::from_wh(width, height),
        }
    }

    /// The pixels of a scene that stands here and that Skia paints by itself.
    /// It gives such a scene whole pixels of its own, and brushes are cut to
    /// fit those. This goes when that painter goes.
    pub(super) fn alone(&self, extent: [f64; 2]) -> Result<Self> {
        let edges = view_rect(extent)?;
        let size = own_size(extent, self.units());
        let scale = [
            size[0] as f32 / edges.width(),
            size[1] as f32 / edges.height(),
        ];
        Ok(Self::new(size, scale))
    }

    /// Use the units of a thing that stands here.
    pub(super) fn stand(&mut self, place: &Matrix) {
        self.to_pixels.pre_concat(&M44::from(place));
    }

    /// Nothing shows past these edges.
    pub(super) fn clip(&mut self, edges: Rect) {
        let edges: IRect = self.matrix().map_rect(edges).0.round_out();
        self.visible = IRect::intersect(&self.visible, &edges).unwrap_or_default();
    }

    /// Nothing that stands here shows.
    pub(super) fn hide(&mut self) {
        self.visible = IRect::default();
    }

    /// Effects show pixels around the ones they read.
    pub(super) fn reach(&mut self, effects: &[Effect]) {
        // A Gaussian reads next to nothing past this many deviations.
        const SUPPORT: f32 = 3.;
        if self.visible.is_empty() {
            return;
        }
        let matrix = self.matrix();
        for effect in effects.iter().rev() {
            let (sigma, [dx, dy], read_in_place) = match effect {
                Effect::Blur { sigma } => (*sigma, [0.; 2], false),
                Effect::DropShadow(shadow) | Effect::InnerShadow(shadow) => {
                    (shadow.sigma, shadow.offset, true)
                }
            };
            let support = SUPPORT * sigma;
            let spread = Rect::new(-support, -support, support, support).with_offset((-dx, -dy));
            let spread = matrix.map_rect(spread).0;
            let shift = matrix.map_origin();
            let mut read = Rect::from_irect(self.visible);
            read.left += spread.left - shift.x;
            read.top += spread.top - shift.y;
            read.right += spread.right - shift.x;
            read.bottom += spread.bottom - shift.y;
            let read: IRect = read.round_out();
            self.visible = if read_in_place {
                IRect::join(&self.visible, &read)
            } else {
                read
            };
        }
    }

    pub(super) fn matrix(&self) -> Matrix {
        self.to_pixels.to_m33()
    }

    pub(super) fn visible(&self) -> IRect {
        self.visible
    }

    /// How many pixels a unit takes, across and down.
    pub(super) fn units(&self) -> [f32; 2] {
        let matrix = self.matrix();
        [(1., 0.), (0., 1.)].map(|axis| matrix.map_vector(axis).length())
    }

    /// How many pixels a unit takes where it is longest.
    pub(super) fn density(&self) -> f32 {
        self.matrix().max_scale()
    }

    /// How long a pixel is in units. Even a single magnified axis can expose
    /// facets. The fit stays isotropic, so that a shear or a stretch never
    /// changes the ratios along an outline.
    pub(super) fn pixel(&self) -> f32 {
        let density = self.density();
        if density.is_finite() && density > 0. {
            1. / density
        } else {
            1.
        }
    }
}

/// The whole pixels that a scene gets when it is painted by itself, where a
/// unit takes so many.
pub(super) fn own_size(extent: [f64; 2], units: [f32; 2]) -> [u32; 2] {
    std::array::from_fn(|axis| {
        (extent[axis] * f64::from(units[axis]))
            .ceil()
            .clamp(1., f64::from(MAX_SURFACE_DIMENSION)) as u32
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nothing_picture::{Color, Shadow};

    #[test]
    fn effects_can_bring_in_what_stands_outside_the_picture() {
        let black = Color {
            red: 0.,
            green: 0.,
            blue: 0.,
            alpha: 1.,
        };
        let shadow = |dx| {
            Effect::DropShadow(Shadow {
                sigma: 1.,
                offset: [dx, 0.],
                color: black,
            })
        };
        let visible = |effects: &[Effect]| {
            let mut pixels = PixelGrid::new([20, 10], [2., 1.]);
            pixels.stand(&Matrix::translate((5., 5.)));
            pixels.reach(effects);
            pixels.visible()
        };
        assert_eq!(visible(&[]), IRect::new(0, 0, 20, 10));
        // Three units are six pixels across and three down.
        assert_eq!(
            visible(&[Effect::Blur { sigma: 1. }]),
            IRect::new(-6, -3, 26, 13)
        );
        // What casts the shadow stands ten units to the left of it.
        assert_eq!(visible(&[shadow(10.)]), IRect::new(-26, -3, 20, 13));
        assert_eq!(
            visible(&[shadow(10.), Effect::Blur { sigma: 1. }]),
            IRect::new(-32, -6, 26, 16)
        );
    }

    #[test]
    fn edges_that_miss_the_picture_leave_nothing_to_show() {
        let mut pixels = PixelGrid::new([20, 10], [1.; 2]);
        pixels.stand(&Matrix::translate((15.5, 0.)));
        pixels.clip(Rect::from_wh(100., 4.5));
        assert_eq!(pixels.visible(), IRect::new(15, 0, 20, 5));
        pixels.stand(&Matrix::translate((10., 0.)));
        pixels.clip(Rect::from_wh(4., 4.));
        assert!(pixels.visible().is_empty());
        // Nothing is left for an effect to bring in.
        pixels.reach(&[Effect::Blur { sigma: 9. }]);
        assert!(pixels.visible().is_empty());
    }
}
