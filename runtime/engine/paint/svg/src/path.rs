//! A fill and its stroke have distinct outlines. Their order is part of
//! the drawing, while element opacity belongs to their enclosing group.
use super::{Compiler, Frame, draw};
use anyhow::{Context, Result};
use nothing_picture::{Cap, Color, Fill, Items, Join, Outline, Pen, Rule, Shape, Shared, Stroke};
use usvg::{PaintOrder, tiny_skia_path::PathSegment};

#[derive(Clone)]
pub(super) struct Geometry {
    fill: Option<Shared<Outline>>,
    stroke: Option<Shared<Outline>>,
}

fn geometry(path: &usvg::Path, budget: usize) -> Result<Geometry> {
    let mut pen = Pen::default();
    let point = |p: usvg::tiny_skia_path::Point| [p.x, p.y].map(f64::from);
    for segment in path.data().segments() {
        match segment {
            PathSegment::MoveTo(p) => pen.start(point(p)),
            PathSegment::LineTo(p) => pen.line(point(p)),
            PathSegment::QuadTo(a, p) => pen.quad(point(a), point(p)),
            PathSegment::CubicTo(a, b, p) => pen.cubic(point(a), point(b), point(p)),
            PathSegment::Close => pen.close(),
        }
    }
    let rule = match path.fill().map(usvg::Fill::rule) {
        Some(usvg::FillRule::EvenOdd) => Rule::EvenOdd,
        Some(usvg::FillRule::NonZero) | None => Rule::NonZero,
    };
    let outline = Outline::Trace(pen.finish(rule));
    let stroke = if let Some(style) = path.stroke() {
        let stroke = Stroke {
            width: style.width().get().into(),
            limit: style.miterlimit().get().into(),
            cap: match style.linecap() {
                usvg::LineCap::Butt => Cap::Butt,
                usvg::LineCap::Round => Cap::Round,
                usvg::LineCap::Square => Cap::Square,
            },
            join: match style.linejoin() {
                usvg::LineJoin::Miter => Join::Miter,
                usvg::LineJoin::MiterClip => Join::MiterClip,
                usvg::LineJoin::Bevel => Join::Bevel,
                usvg::LineJoin::Round => Join::Round,
            },
        };
        // Percentages and pathLength can overflow during resolution. An
        // invalid dash or offset leaves an ordinary continuous stroke in
        // the 0.51 reader. A valid but excessive repeat count is an error.
        let pattern = style.dasharray().filter(|values| {
            let period = values.iter().sum::<f32>();
            style.dashoffset().is_finite() && period.is_finite() && period > 0.
        });
        let shape = if let Some(dash) = pattern {
            // The tree has already applied any pathLength adjustment.
            let runs = outline
                .dashed(dash, style.dashoffset(), budget)
                .context("SVG dash count exceeds the drawing budget")?;
            Outline::Trace(stroke.along(&runs))
        } else {
            outline.stroked(&stroke)
        };
        Some(Shared::new(shape))
    } else {
        None
    };
    let bounds = path.data().bounds();
    let filled = path.fill().is_some() && bounds.width() > 0. && bounds.height() > 0.;
    Ok(Geometry {
        fill: filled.then(|| Shared::new(outline)),
        stroke,
    })
}

impl Compiler<'_> {
    pub(super) fn path(
        &mut self,
        path: &usvg::Path,
        frame: Frame,
        clipping: bool,
        items: &mut Items,
    ) -> Result<()> {
        if !path.is_visible() {
            return Ok(());
        }
        let id = std::ptr::from_ref(path).addr();
        let geometry = if let Some(geometry) = self.cache.paths.get(&id) {
            geometry.clone()
        } else {
            let geometry = geometry(path, self.remaining)?;
            self.cache.paths.insert(id, geometry.clone());
            geometry
        };
        let order = match path.paint_order() {
            PaintOrder::FillAndStroke => [false, true],
            PaintOrder::StrokeAndFill => [true, false],
        };
        for stroke in order {
            let (outline, paint, opacity) = if stroke {
                let (Some(outline), Some(style)) = (&geometry.stroke, path.stroke()) else {
                    continue;
                };
                if clipping {
                    continue;
                }
                (outline, style.paint(), style.opacity())
            } else {
                let (Some(outline), Some(style)) = (&geometry.fill, path.fill()) else {
                    continue;
                };
                (outline, style.paint(), style.opacity())
            };
            if let Outline::Trace(trace) = &**outline {
                self.charge(trace.verbs().len())?;
            }
            let fill = if clipping {
                Fill::Color(Color {
                    red: 1.,
                    green: 1.,
                    blue: 1.,
                    alpha: 1.,
                })
            } else {
                self.paint(paint, opacity, frame)?
            };
            let shape = if path.rendering_mode().use_shape_antialiasing() {
                Shape::Outline(outline.clone())
            } else {
                Shape::Crisp(outline.clone())
            };
            draw(items, frame.transform, shape, fill);
        }
        Ok(())
    }
}
