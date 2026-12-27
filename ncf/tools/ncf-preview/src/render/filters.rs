//! Lower ordered source-image filters to an SVG filter graph.
use crate::xml::UnqualifiedAttributes;
use std::{collections::HashMap, fmt::Write};

use kurbo::{Affine, Rect, Shape, Vec2};
use roxmltree::{Document, Node};

use super::Context;
use crate::graphics;

#[derive(Clone, Copy)]
enum ShadowKind {
    Drop,
    Inner,
}

enum Operation {
    Blur(f64),
    Shadow {
        kind: ShadowKind,
        sigma: f64,
        dx: f64,
        dy: f64,
        color: [f64; 4],
    },
}

pub(super) fn render(ctx: &mut Context, filter: Node, source: String) -> Result<String, String> {
    let mut operations = Vec::new();
    for node in filter.children().filter(Node::is_element) {
        let kind = super::tag(node);
        if kind == "shader" {
            ctx.report(
                node,
                "an SVG cannot hold a shader. --best-effort leaves it out",
            )?;
            continue;
        }
        let sigma = ctx.scalar(node, "sigma", 0.0)?;
        operations.push(match kind {
            "blur" => Operation::Blur(sigma),
            "drop-shadow" | "inner-shadow" => Operation::Shadow {
                kind: if kind == "inner-shadow" {
                    ShadowKind::Inner
                } else {
                    ShadowKind::Drop
                },
                sigma,
                dx: ctx.scalar(node, "dx", 0.0)?,
                dy: ctx.scalar(node, "dy", 0.0)?,
                color: ctx.color(node, "color")?,
            },
            _ => return Err(ctx.error(node, "expected a filter operation")),
        });
    }
    if operations.iter().all(|operation| match operation {
        Operation::Blur(sigma) => *sigma == 0.0,
        Operation::Shadow { color, .. } => color[3] == 0.0,
    }) {
        return Ok(source);
    }

    let Some(mut bounds) = source_bounds(&source).map_err(|message| ctx.error(filter, &message))?
    else {
        return Ok(source);
    };
    // Include antialiased pixels at the original source boundary.
    bounds = bounds.inflate(1.0, 1.0);
    // Keep intermediate output inside the filter region even if a later
    // operation shifts the shadow back toward the original source.
    let mut region = bounds;
    for operation in &operations {
        match *operation {
            Operation::Blur(sigma) => bounds = blur_bounds(bounds, sigma),
            Operation::Shadow {
                kind,
                sigma,
                dx,
                dy,
                color,
            } if color[3] != 0.0 => {
                let blurred = blur_bounds(bounds, sigma);
                region = region.union(blurred);
                if matches!(kind, ShadowKind::Drop) {
                    bounds = bounds.union(blurred + Vec2::new(dx, dy));
                }
            }
            Operation::Shadow { .. } => {}
        }
        region = region.union(bounds);
    }
    if !region.is_finite() || !region.width().is_finite() || !region.height().is_finite() {
        return Err(ctx.error(filter, "filter region exceeds the numeric range"));
    }

    let area = region_attributes(region);
    let id = ctx.id();
    let mut svg = format!(
        r#"<defs><filter id="{id}" filterUnits="userSpaceOnUse" primitiveUnits="userSpaceOnUse" color-interpolation-filters="linearRGB" {area}>"#
    );
    let mut input = "SourceGraphic".to_owned();
    for (index, operation) in operations.into_iter().enumerate() {
        let result = format!("f{index}");
        match operation {
            Operation::Blur(sigma) if sigma != 0.0 => {
                svg.push_str(&gaussian(&input, &result, sigma, &area));
            }
            Operation::Shadow {
                kind,
                sigma,
                dx,
                dy,
                color,
            } if color[3] != 0.0 => {
                let blurred = format!("{result}-blur");
                let alpha_input = if sigma == 0.0 {
                    &input
                } else {
                    svg.push_str(&gaussian(&input, &blurred, sigma, &area));
                    &blurred
                };
                let operator = match kind {
                    ShadowKind::Drop => "in",
                    ShadowKind::Inner => "out",
                };
                write!(
                    svg,
                    r#"<feOffset in="{alpha_input}" dx="{dx}" dy="{dy}" result="{result}-offset" {area}/><feFlood flood-color="{}" flood-opacity="{}" result="{result}-color" {area}/><feComposite in="{result}-color" in2="{result}-offset" operator="{operator}" result="{result}-shadow" {area}/>"#,
                    graphics::color_css(color),
                    color[3]
                )
                .unwrap();
                match kind {
                    ShadowKind::Drop => write!(
                        svg,
                        r#"<feMerge result="{result}" {area}><feMergeNode in="{result}-shadow"/><feMergeNode in="{input}"/></feMerge>"#,
                    ),
                    // The flood minus the shifted alpha gives tint coverage.
                    // Source-atop applies that tint while preserving input alpha.
                    ShadowKind::Inner => write!(
                        svg,
                        r#"<feComposite in="{result}-shadow" in2="{input}" operator="atop" result="{result}" {area}/>"#,
                    ),
                }
                .unwrap();
            }
            _ => continue,
        }
        input = result;
    }
    write!(
        svg,
        r#"</filter></defs><g filter="url(#{id})">{source}</g>"#
    )
    .unwrap();
    Ok(svg)
}

pub(crate) fn blur_bounds(bounds: Rect, sigma: f64) -> Rect {
    // Five standard deviations leave less than one 8-bit alpha step outside
    // the region, including for an opaque edge.
    let padding = 5.0 * sigma;
    bounds.inflate(padding, padding)
}

pub(crate) fn region_attributes(bounds: Rect) -> String {
    format!(
        r#"x="{}" y="{}" width="{}" height="{}""#,
        bounds.x0,
        bounds.y0,
        bounds.width(),
        bounds.height()
    )
}

pub(crate) fn gaussian(input: &str, result: &str, sigma: f64, area: &str) -> String {
    format!(
        r#"<feGaussianBlur in="{input}" stdDeviation="{sigma}" edgeMode="none" result="{result}" {area}/>"#
    )
}

pub(crate) fn source_bounds(source: &str) -> Result<Option<Rect>, String> {
    let wrapped = format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{source}</svg>"#);
    let doc = Document::parse(&wrapped).map_err(|error| error.to_string())?;
    let filters: HashMap<_, _> = doc
        .descendants()
        .filter(|node| node.has_tag_name("filter"))
        .filter_map(|node| Some((node.unqualified_attribute("id")?, rectangle(node))))
        .collect();
    children_bounds(doc.root_element(), &filters, Affine::IDENTITY)
}

fn number(node: Node, name: &str, default: f64) -> f64 {
    node.unqualified_attribute(name)
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn rectangle(node: Node) -> Rect {
    Rect::from_origin_size(
        (number(node, "x", 0.0), number(node, "y", 0.0)),
        (number(node, "width", 0.0), number(node, "height", 0.0)),
    )
}

fn children_bounds(
    parent: Node,
    filters: &HashMap<&str, Rect>,
    transform: Affine,
) -> Result<Option<Rect>, String> {
    let mut bounds: Option<Rect> = None;
    let mut stack = vec![(parent.children().filter(Node::is_element), transform)];
    while let Some((children, parent_transform)) = stack.last_mut() {
        let Some(child) = children.next() else {
            stack.pop();
            continue;
        };
        let local = match child.unqualified_attribute("transform") {
            Some(value) => {
                let matrix = value
                    .parse::<svgtypes::Transform>()
                    .map_err(|error| error.to_string())?;
                Affine::new([matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f])
            }
            None => Affine::IDENTITY,
        };
        let transform = *parent_transform * local;
        let filtered = child
            .unqualified_attribute("filter")
            .and_then(|value| value.strip_prefix("url(#")?.strip_suffix(')'))
            .and_then(|id| filters.get(id))
            .map(|region| transform.transform_rect_bbox(*region));
        let contribution = if filtered.is_some() {
            filtered
        } else {
            match super::tag(child) {
                "g" => {
                    stack.push((child.children().filter(Node::is_element), transform));
                    continue;
                }
                // Nested sequence SVGs clip their content to their viewport.
                "rect" | "image" | "svg" => Some(transform.transform_rect_bbox(rectangle(child))),
                "path" => path_bounds(child, transform)?,
                _ => None,
            }
        };
        if let Some(rect) = contribution {
            bounds = Some(bounds.map_or(rect, |bounds| bounds.union(rect)));
        }
    }
    Ok(bounds)
}

fn path_bounds(node: Node, transform: Affine) -> Result<Option<Rect>, String> {
    let Some(data) = node
        .unqualified_attribute("d")
        .filter(|data| !data.trim().is_empty())
    else {
        return Ok(None);
    };
    let path = graphics::path::curve(data)?;
    let mut bounds = path.bounding_box();
    let width = number(node, "stroke-width", 0.0);
    if width > 0.0 {
        let join = match node.unqualified_attribute("stroke-linejoin") {
            Some("miter") => number(node, "stroke-miterlimit", 4.0),
            _ => 1.0,
        };
        let cap = match node.unqualified_attribute("stroke-linecap") {
            Some("square") => std::f64::consts::SQRT_2,
            _ => 1.0,
        };
        let padding = width * 0.5 * join.max(cap);
        bounds = bounds.inflate(padding, padding);
    }
    Ok(Some(transform.transform_rect_bbox(bounds)))
}
