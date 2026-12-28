//! Resolved paints. A tile is finished on its own grid. Only the shape
//! reading it sees its translation, repetition and opacity.
use super::{Compiler, Frame, place, reconstruction};
use anyhow::{Context, Result};
use nothing_picture::{
    Color, ColorSpace, Edge, Fill, Gradient, ImagePaint, ImageSource, Picture, Ramp, Sampling,
    Spread, Stop,
};
use usvg::{Opacity, Paint, Transform};

fn color(value: usvg::Color, opacity: Opacity) -> Color {
    let [red, green, blue, alpha] =
        [value.red, value.green, value.blue, opacity.to_u8()].map(|v| f32::from(v) / 255.);
    Color {
        red,
        green,
        blue,
        alpha,
    }
}

impl Compiler<'_> {
    pub(super) fn paint(&mut self, paint: &Paint, opacity: Opacity, frame: Frame) -> Result<Fill> {
        let (base, ramp): (&usvg::BaseGradient, _) = match paint {
            Paint::Color(c) => return Ok(Fill::Color(color(*c, opacity))),
            Paint::LinearGradient(g) => (
                g,
                Ramp::Linear {
                    from: [g.x1(), g.y1()],
                    to: [g.x2(), g.y2()],
                },
            ),
            Paint::RadialGradient(g) => {
                let center = [g.cx(), g.cy()];
                let focus = [g.fx(), g.fy()];
                let radius = g.r().get();
                let start_radius = g.fr().get();
                let ramp = if focus == center && start_radius == 0. {
                    Ramp::Radial { center, radius }
                } else {
                    Ramp::TwoCircle {
                        center,
                        radius,
                        focus,
                        start_radius,
                    }
                };
                (g, ramp)
            }
            Paint::Pattern(tile) => return self.pattern(tile, opacity, frame),
        };
        let key = (std::ptr::from_ref(base).addr(), opacity.get().to_bits());
        if let Some(gradient) = self.cache.gradients.get(&key) {
            return Ok(Fill::Gradient(gradient.clone()));
        }
        let stops = base
            .stops()
            .iter()
            .map(|stop| Stop {
                at: stop.offset().get(),
                color: color(stop.color(), stop.opacity() * opacity),
            })
            .collect();
        let mut gradient = Gradient::new(ramp, stops).context("invalid resolved SVG gradient")?;
        gradient.place = place(base.transform());
        gradient.spread = match base.spread_method() {
            usvg::SpreadMethod::Pad => Spread::Pad,
            usvg::SpreadMethod::Repeat => Spread::Repeat,
            usvg::SpreadMethod::Reflect => Spread::Reflect,
        };
        gradient.space = match base.color_interpolation() {
            usvg::ColorInterpolation::SRGB => ColorSpace::Srgb,
            usvg::ColorInterpolation::LinearRGB => ColorSpace::Linear,
        };
        self.cache.gradients.insert(key, gradient.clone());
        Ok(Fill::Gradient(gradient))
    }

    fn pattern(&mut self, pattern: &usvg::Pattern, opacity: Opacity, frame: Frame) -> Result<Fill> {
        let rect = pattern.rect();
        let transform = frame.transform.pre_concat(pattern.transform());
        let (sx, sy) = transform.get_scale();
        let size = [
            (rect.width() * sx).round() as u32,
            (rect.height() * sy).round() as u32,
        ];
        if size.contains(&0) {
            // The reference has no tile if either axis rounds to zero.
            return Ok(Fill::Color(Color {
                red: 0.,
                green: 0.,
                blue: 0.,
                alpha: 0.,
            }));
        }
        let (x, y) = (
            size[0] as f32 / rect.width(),
            size[1] as f32 / rect.height(),
        );
        let key = (std::ptr::from_ref(pattern).addr(), size);
        let source = if let Some(tile) = self.tiles.get(&key) {
            tile.clone()
        } else {
            self.reserve(size)?;
            let at = Frame {
                size,
                transform: Transform::from_scale(x, y),
                ..frame.nested()?
            };
            let items = self.nodes(pattern.root(), at, false)?;
            let tile = ImageSource::from(Picture::of(size, items));
            self.tiles.insert(key, tile.clone());
            tile
        };
        let tile = pattern
            .transform()
            .pre_translate(rect.x(), rect.y())
            .pre_scale(1. / x, 1. / y);
        let sampling = reconstruction(frame.transform.pre_concat(tile), Sampling::Bicubic);
        Ok(Fill::Image(ImagePaint {
            source,
            place: place(tile),
            sampling,
            edge: Edge::Repeat,
            opacity: opacity.get(),
        }))
    }
}
