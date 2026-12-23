//! NCF source filters operate on an isolated, linear-sRGB picture.
use super::{Element, elements, geometry, moment::PictureContext};
use anyhow::{Context, Result, bail};
use skia_safe::{
    BlendMode, Canvas, Color, Color4f, ColorSpace, ImageFilter, Paint, Path,
    canvas::{SaveLayerFlags, SaveLayerRec},
    color_filters, image_filters,
};

pub(super) fn begin(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    filter: Element<'_, '_>,
) -> Result<Option<usize>> {
    let mut previous = None;
    for node in elements(filter) {
        let sigma = ctx.scalar(node, "sigma", 0.)?;
        let make = || -> Result<_> {
            match node.tag_name().name() {
                "blur" if sigma == 0. => Ok(previous.clone()),
                "blur" => blur(sigma, previous.clone()).map(Some),
                "drop-shadow" | "inner-shadow" => {
                    let shadow = Shadow::sample(ctx, node, sigma)?;
                    if shadow.color.a == 0. {
                        return Ok(previous.clone());
                    }
                    let result = if node.has_tag_name("drop-shadow") {
                        image_filters::drop_shadow(
                            shadow.offset,
                            (sigma, sigma),
                            shadow.color,
                            ColorSpace::new_srgb(),
                            previous.clone(),
                            None,
                        )
                        .context("create drop shadow")?
                    } else {
                        shadow.inner(previous.clone())?
                    };
                    Ok(Some(result))
                }
                name => bail!("unsupported source filter {name}"),
            }
        };
        previous =
            make().with_context(|| nothing_format::ncf::location(ctx.file.doc.path(), node))?;
    }
    let Some(filter) = previous else {
        return Ok(None);
    };
    let mut brush = Paint::default();
    brush.set_image_filter(filter);

    let linear = ColorSpace::new_srgb_linear();
    let encoded = ColorSpace::new_srgb();
    let state = canvas.save_layer(
        &SaveLayerRec::default()
            .flags(SaveLayerFlags::F16_COLOR_TYPE)
            .color_space(&linear)
            .paint(&brush),
    );
    // Shape paints and child pictures assemble in encoded sRGB before the
    // filter's input is converted and its operations run in linear sRGB.
    canvas.save_layer(&SaveLayerRec::default().color_space(&encoded));
    Ok(Some(state))
}

fn blur(sigma: f32, input: Option<ImageFilter>) -> Result<ImageFilter> {
    image_filters::blur((sigma, sigma), None, input, None)
        .context("create transparent-edge Gaussian blur")
}

struct Shadow {
    sigma: f32,
    offset: (f32, f32),
    color: Color4f,
}

impl Shadow {
    fn sample(ctx: &PictureContext<'_>, node: Element<'_, '_>, sigma: f32) -> Result<Self> {
        Ok(Self {
            sigma,
            offset: (ctx.scalar(node, "dx", 0.)?, ctx.scalar(node, "dy", 0.)?),
            color: ctx.color(node, "color")?,
        })
    }

    fn inner(self, input: Option<ImageFilter>) -> Result<ImageFilter> {
        let blurred = if self.sigma == 0. {
            input.clone()
        } else {
            Some(blur(self.sigma, input.clone())?)
        };
        let shifted = if self.offset == (0., 0.) {
            blurred
        } else {
            Some(image_filters::offset(self.offset, blurred, None).context("offset inner shadow")?)
        };
        let Color4f { r, g, b, a } = self.color;
        let tint = color_filters::matrix_row_major(
            &[
                0.,
                0.,
                0.,
                0.,
                to_linear(r),
                0.,
                0.,
                0.,
                0.,
                to_linear(g),
                0.,
                0.,
                0.,
                0.,
                to_linear(b),
                0.,
                0.,
                0.,
                -a,
                a,
            ],
            None,
        );
        let shadow = image_filters::color_filter(tint, shifted, None)
            .context("tint the complement of the shifted source alpha")?;
        // Source-atop maps the tint to the prior image's alpha. Its
        // coverage is unchanged even for a fractional-alpha silhouette.
        image_filters::blend(BlendMode::SrcATop, input, shadow, None)
            .context("compose inner shadow")
    }
}

fn to_linear(s: f32) -> f32 {
    if s <= 0.04045 {
        s / 12.92
    } else {
        ((s + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn box_shadows(
    canvas: &Canvas,
    ctx: &PictureContext<'_>,
    owner: Element<'_, '_>,
    rect: Element<'_, '_>,
    original: &Path,
    inset: bool,
) -> Result<()> {
    for node in elements(owner).filter(|node| node.has_tag_name("box-shadow")) {
        let inside = ctx
            .sample
            .discrete(node, "inset", "false", |raw| Ok(raw.parse::<bool>()?))?;
        if inside != inset || original.is_empty() {
            continue;
        }
        let (bounds, corners) = geometry::rectangle(ctx, rect)?;
        let sigma = ctx.scalar(node, "sigma", 0.)?;
        let shadow = Shadow::sample(ctx, node, sigma)?;
        if shadow.color.a == 0. {
            continue;
        }
        let spread = ctx.scalar(node, "spread", 0.)? * if inset { -1. } else { 1. };
        let caster = bounds.with_outset((spread, spread));
        let radii = corners.map(|r| if r == 0. { 0. } else { (r + spread).max(0.) });
        let caster = if caster.is_empty() {
            Path::new()
        } else {
            geometry::rounded_path(caster, geometry::fit_radii(caster, radii))
        };
        box_shadow(canvas, original, &caster, shadow, inset)
            .with_context(|| nothing_format::ncf::location(ctx.file.doc.path(), node))?;
    }
    Ok(())
}

fn box_shadow(
    canvas: &Canvas,
    original: &Path,
    caster: &Path,
    shadow: Shadow,
    inset: bool,
) -> Result<()> {
    let mut coverage = Paint::default();
    coverage.set_color(Color::WHITE).set_anti_alias(true);
    let mut effect = Paint::default();
    let state = canvas.save_layer(&SaveLayerRec::default());
    let result = (|| -> Result<()> {
        if inset {
            let mut tint = Paint::default();
            tint.set_color4f(shadow.color, None).set_anti_alias(true);
            canvas.draw_path(original, &tint);
            if !caster.is_empty() {
                effect.set_blend_mode(BlendMode::DstOut);
                if shadow.sigma > 0. {
                    effect.set_image_filter(blur(shadow.sigma, None)?);
                }
                let cut = canvas.save_layer(&SaveLayerRec::default().paint(&effect));
                canvas.translate(shadow.offset);
                canvas.draw_path(caster, &coverage);
                canvas.restore_to_count(cut);
            }
        } else if !caster.is_empty() {
            let sigma = shadow.sigma;
            effect.set_image_filter(
                image_filters::drop_shadow_only(
                    shadow.offset,
                    (sigma, sigma),
                    shadow.color,
                    ColorSpace::new_srgb(),
                    None,
                    None,
                )
                .context("create rectangle's outer shadow")?,
            );
            let cast = canvas.save_layer(&SaveLayerRec::default().paint(&effect));
            canvas.draw_path(caster, &coverage);
            canvas.restore_to_count(cast);
            coverage.set_blend_mode(BlendMode::DstOut);
            canvas.draw_path(original, &coverage);
        }
        Ok(())
    })();
    canvas.restore_to_count(state);
    result
}

#[cfg(test)]
mod tests {
    use super::super::testing::*;
    use super::*;
    use crate::graphics::SampleTime;
    use crate::project::FrameRate;
    use std::cell::RefCell;

    #[test]
    fn pass_through_source_filter_isolates_before_its_blur_animates() -> Result<()> {
        let scene = fixture("conformance/blending/source-filter.nothing", &[])?;
        for frame in [0, 1, 4, 0] {
            let raster = scene.paint_frame(
                [64, 32],
                SampleTime::at(frame, None, 0),
                FrameRate(24, 1),
                true,
                &RefCell::default(),
                None,
            )?;
            if frame == 0 {
                assert_eq!(pixel(&raster, 16, 4), [0, 0, 0, 255]);
                assert_eq!(pixel(&raster, 48, 4), [255, 255, 0, 255]);
            }
            assert_eq!(pixel(&raster, 31, 0), [0, 0, 255, 255]);
            assert_eq!(pixel(&raster, 32, 0), [255; 4]);
            let [r, g, b, a] = pixel(&raster, 16, 20);
            assert!(
                r > 200 && r == g && b < 55 && a == 255,
                "{frame}: {r}, {g}, {b}, {a}"
            );
            let edge = pixel(&raster, 16, 13);
            if frame == 0 {
                assert_eq!(edge, [0, 0, 255, 255]);
            } else {
                assert!(edge[0] > 0 && edge[2] < 255, "{frame}: {edge:?}");
            }
        }
        Ok(())
    }

    #[test]
    fn source_filters_feed_forward_before_mask_and_opacity() -> Result<()> {
        let scene = source(
            r##"<scene width="96" height="44">
          <shape opacity="0.5">
            <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="16" width="12" height="12"/>
            <fill><paint><solid color="#55E0B8FF"/></paint></fill>
            <filter>
              <drop-shadow dx="18" color="#FF0000FF"/>
              <drop-shadow dx="24" color="#0000FFFF"/>
            </filter>
            <mask type="geometry"><shape><rect anchor-u="0" anchor-v="0" offset-x="44" offset-y="16" width="12" height="12"/></shape></mask>
          </shape>
        </scene>"##,
        )?;
        let raster = scene.paint_frame(
            [96, 44],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for (x, color) in [(46, [1, 0, 0]), (54, [0, 0, 1])] {
            let [r, g, b, a] = pixel(&raster, x, 20);
            assert!(a.abs_diff(128) <= 1, "{x}: {a}");
            assert_eq!([r, g, b], color.map(|v| v * a));
        }
        for x in [25, 40, 66] {
            assert_eq!(pixel(&raster, x, 20), [0; 4]);
        }
        Ok(())
    }

    #[test]
    fn inner_shadow_preserves_translucent_alpha_and_tints_in_linear_srgb() -> Result<()> {
        let scene = source(
            r##"<scene width="40" height="24"><shape>
          <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="32" height="16"/>
          <fill><paint><solid color="#FFFFFF80"/></paint></fill>
          <filter><inner-shadow dx="6" color="#000000FF"/></filter>
        </shape></scene>"##,
        )?;
        let raster = scene.paint_frame(
            [40, 24],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        assert_eq!(pixel(&raster, 6, 12), [0, 0, 0, 128]);
        let [r, g, b, a] = pixel(&raster, 20, 12);
        assert_eq!([g, b, a], [r, r, 128]);
        assert!(r.abs_diff(94) <= 2, "linear sRGB result was {r}");
        assert_eq!(pixel(&raster, 37, 12), [0; 4]);
        Ok(())
    }

    #[test]
    fn rectangle_shadows_have_independent_casters_and_inset_coverage() -> Result<()> {
        let scene = source(
            r##"<scene width="96" height="44"><shape>
          <rect anchor-u="0" anchor-v="0" offset-x="20" offset-y="16" width="12" height="12"/>
          <box-shadow dx="18" color="#FF0000FF"/>
          <box-shadow dx="24" color="#0000FFFF"/>
          <box-shadow inset="true" spread="2" color="#00FF00FF"/>
        </shape></scene>"##,
        )?;
        let raster = scene.paint_frame(
            [96, 44],
            SampleTime::at(0, None, 0),
            FrameRate(24, 1),
            true,
            &RefCell::default(),
            None,
        )?;
        for (x, expected) in [
            (21, [0, 255, 0, 255]),
            (25, [0; 4]),
            (40, [255, 0, 0, 255]),
            (46, [0, 0, 255, 255]),
            (66, [0; 4]),
        ] {
            assert_eq!(pixel(&raster, x, 20), expected, "{x}");
        }
        Ok(())
    }
}
