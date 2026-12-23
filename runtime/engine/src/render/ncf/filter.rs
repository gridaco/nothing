//! Blurs and shadows that a scene asks for.
use super::{Element, elements, geometry, moment::Moment};
use anyhow::{Context, Result, bail};
use nothing_format::ncf;
use nothing_picture::{BoxShadow, Effect, Shadow};

/// The steps of a source filter that change anything.
pub(super) fn effects(ctx: &Moment<'_>, filter: Element<'_, '_>) -> Result<Vec<Effect>> {
    let mut effects = Vec::new();
    for node in elements(filter) {
        let sigma = ctx.scalar(node, "sigma", 0.)?;
        let step = || -> Result<_> {
            Ok(match node.tag_name().name() {
                "blur" => (sigma != 0.).then_some(Effect::Blur { sigma }),
                "drop-shadow" => shadow(ctx, node, sigma)?.map(Effect::DropShadow),
                "inner-shadow" => shadow(ctx, node, sigma)?.map(Effect::InnerShadow),
                name => bail!("unsupported source filter {name}"),
            })
        };
        effects.extend(step().with_context(|| ncf::location(ctx.file.doc.path(), node))?);
    }
    Ok(effects)
}

/// A sampled shadow, unless its color can't be seen.
fn shadow(ctx: &Moment<'_>, node: Element<'_, '_>, sigma: f32) -> Result<Option<Shadow>> {
    let shadow = Shadow {
        sigma,
        offset: [ctx.scalar(node, "dx", 0.)?, ctx.scalar(node, "dy", 0.)?],
        color: ctx.color(node, "color")?,
    };
    Ok((shadow.color.alpha != 0.).then_some(shadow))
}

/// The outer or the inset shadows of a box, in file order.
pub(super) fn box_shadows(
    ctx: &Moment<'_>,
    owner: Element<'_, '_>,
    rect: Element<'_, '_>,
    geometry: &geometry::Geometry<'_, '_>,
    inset: bool,
) -> Result<Vec<BoxShadow>> {
    let mut shadows = Vec::new();
    for node in elements(owner).filter(|node| node.has_tag_name("box-shadow")) {
        let inside = ctx
            .sample
            .discrete(node, "inset", "false", |raw| Ok(raw.parse::<bool>()?))?;
        if inside != inset || geometry.region.path.is_empty() {
            continue;
        }
        let (bounds, corners) = geometry::rectangle(ctx, rect)?;
        let sigma = ctx.scalar(node, "sigma", 0.)?;
        let Some(shadow) = shadow(ctx, node, sigma)? else {
            continue;
        };
        let spread = ctx.scalar(node, "spread", 0.)? * if inset { -1. } else { 1. };
        let caster = bounds.with_outset((spread, spread));
        let radii = corners.map(|r| if r == 0. { 0. } else { (r + spread).max(0.) });
        shadows.push(BoxShadow {
            edge: geometry.region.outline(),
            caster: (!caster.is_empty())
                .then(|| geometry::rounded_box(caster, geometry::fit_radii(caster, radii))),
            shadow,
            inset,
        });
    }
    Ok(shadows)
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
