//! What fills a shape: colors, gradients and images.
use super::{Element, elements, moment::Moment};
use anyhow::{Context, Result, bail, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::{Blend, Bounds, Color, Fill, Gradient, Ink, Ramp, Stop};

mod image;
pub(super) use image::StillImage;

const NOTHING: Color = Color {
    red: 0.,
    green: 0.,
    blue: 0.,
    alpha: 0.,
};

/// The coats of a fill or a stroke, from the lowest up. Images cover
/// `bounds`. `density` is how many pixels a unit of them takes.
pub(super) fn inks(
    ctx: &Moment<'_>,
    owner: Element<'_, '_>,
    bounds: &Bounds,
    density: f64,
) -> Result<Vec<Ink>> {
    let inks = elements(owner)
        .filter(|node| node.has_tag_name("paint"))
        .map(|paint| {
            Ok(Ink {
                fill: fill(ctx, paint, bounds, density)?,
                blend: blend(ctx, paint)?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    ensure!(
        !inks.is_empty(),
        "{}",
        ctx.error(owner, "expected a paint child")
    );
    Ok(inks)
}

fn blend(ctx: &Moment<'_>, paint: Element<'_, '_>) -> Result<Blend> {
    Ok(match &*ctx.string(paint, "blend-mode", "normal")? {
        "normal" => Blend::Normal,
        "multiply" => Blend::Multiply,
        "screen" => Blend::Screen,
        name => bail!(
            "{}",
            ctx.error(paint, format!("unsupported paint blend mode {name}"))
        ),
    })
}

fn fill(ctx: &Moment<'_>, paint: Element<'_, '_>, bounds: &Bounds, density: f64) -> Result<Fill> {
    let node = elements(paint)
        .find(|n| !n.has_tag_name("animate"))
        .with_context(|| ctx.error(paint, "expected a paint value"))?;
    Ok(match node.tag_name().name() {
        "solid" => Fill::Color(ctx.color(node, "color")?),
        "gradient" => gradient(ctx, node)
            .with_context(|| nothing_format::ncf::location(ctx.file.doc.path(), node))?,
        "image" if bounds.is_empty() => Fill::Color(NOTHING),
        "image" => {
            let href = node
                .unqualified_attribute("href")
                .with_context(|| ctx.error(node, "image needs href"))?;
            let image = ctx
                .file
                .images
                .get(href)
                .with_context(|| ctx.error(node, "missing prepared image paint"))?;
            ensure!(
                ctx.string(node, "preserveAspectRatio", "xMidYMid slice")? == "xMidYMid slice",
                "{}",
                ctx.error(node, "image requires xMidYMid slice")
            );
            let (pixels, place) = image
                .cover(bounds, density.max(1.))
                .with_context(|| ctx.error(node, format!("image {href:?}")))?;
            Fill::Image(nothing_picture::ImagePaint::new(pixels, place))
        }
        name => bail!("{}", ctx.error(node, format!("unsupported paint {name}"))),
    })
}

fn gradient(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<Fill> {
    let mut stops: Vec<Stop> = Vec::new();
    for stop in elements(node).filter(|n| n.has_tag_name("stop")) {
        let offset = ctx.required(stop, "offset")?;
        ensure!(
            (0. ..=1.).contains(&offset),
            "gradient offset must be in [0, 1]"
        );
        stops.push(Stop {
            at: offset.max(stops.last().map_or(0., |stop| stop.at)),
            color: ctx.color(stop, "stop-color")?,
        });
    }
    let point = |x, y| -> Result<[f32; 2]> { Ok([ctx.required(node, x)?, ctx.required(node, y)?]) };
    let kind = ctx.string(node, "type", "")?;
    let ramp = match &*kind {
        "linear" => {
            let (from, to) = (point("x1", "y1")?, point("x2", "y2")?);
            ensure!(from != to, "linear gradient endpoints must differ");
            Ramp::Linear { from, to }
        }
        "radial" => {
            let radius = ctx.required(node, "r")?;
            ensure!(radius > 0., "radial gradient radius must be positive");
            Ramp::Radial {
                center: point("cx", "cy")?,
                radius,
            }
        }
        "sweep" => Ramp::Sweep {
            center: point("cx", "cy")?,
        },
        "diamond" => {
            let radii = point("rx", "ry")?;
            ensure!(
                radii.iter().all(|&radius| radius > 0.),
                "diamond gradient radii must be positive"
            );
            Ramp::Diamond {
                center: point("cx", "cy")?,
                radii,
            }
        }
        _ => bail!("unknown gradient type {kind}"),
    };
    Ok(match stops.as_slice() {
        [] => Fill::Color(NOTHING),
        [single] => Fill::Color(single.color),
        _ => {
            if let Ramp::Linear { from, to } = ramp {
                let length = (to[0] - from[0]).hypot(to[1] - from[1]);
                ensure!(length.is_finite(), "create gradient");
            }
            Fill::Gradient(Gradient::new(ramp, stops).context("create gradient")?)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::super::testing::source;

    #[test]
    fn a_ramp_too_long_to_measure_is_reported_at_its_gradient() -> anyhow::Result<()> {
        let describe = |far: &str| {
            source(&format!(
                r##"<scene width="8" height="8">
  <shape opacity="0.5"><rect width="8" height="8"/><fill><paint>
    <gradient type="linear" x1="-{far}" y1="0" x2="{far}" y2="0">
      <stop offset="0" stop-color="#FF0000FF"/><stop offset="1" stop-color="#00FF00FF"/>
    </gradient></paint></fill></shape></scene>"##
            ))?
            .describe_frame([8, 8], 0)
        };
        describe("1e38")?;
        let error = format!("{:#}", describe("3e38").unwrap_err());
        assert!(
            error.contains("test.nothing:3:5 <gradient>: create gradient"),
            "{error}"
        );
        Ok(())
    }
}
