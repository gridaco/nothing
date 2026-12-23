//! The box a drawable and everything in it covers.
use super::{
    Element, attach, elements, geometry, is_drawable,
    moment::{DrawableScope, PictureContext},
    place::transform,
    view_rect,
};
use anyhow::{Result, ensure};
use nothing_format::ncf::UnqualifiedAttributes;
use skia_safe::{M44, Rect};
use std::rc::Rc;

pub(super) fn drawable_bounds(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
) -> Result<Option<Rect>> {
    drawable_bounds_for(ctx, node, None)
}

pub(super) fn drawable_bounds_for(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
    device: Option<M44>,
) -> Result<Option<Rect>> {
    // A child's local rectangle must include its descendants before it is
    // mapped back into its parent. Keep unfinished unions on the heap.
    let mut parents = Vec::new();
    let mut current = (node, device, DrawableScope::default());
    loop {
        let (node, mut device, mut scope) = current;
        let sampled = scope.context(ctx);
        let (mut bounds, host) = own_bounds(&sampled, node, device.as_ref())?;
        if let Some(host) = host {
            scope.host = Some(Rc::new(host));
        }
        let mut children = elements(node).filter(|&child| is_drawable(child));
        loop {
            if let Some(child) = children.next() {
                let sampled = scope.context(ctx);
                let mut inner = scope.clone();
                if child.has_tag_name("sequence") {
                    let Some(source) = sampled.placement_time(child)? else {
                        continue;
                    };
                    inner.time = Some(Rc::new(source));
                }
                let Some(pose) = transform(&sampled, child)? else {
                    continue;
                };
                if sampled.scalar(child, "opacity", 1.)? == 0. {
                    continue;
                }
                let child_device = device
                    .as_ref()
                    .map(|device| M44::concat(device, &M44::from(&pose)));
                parents.push((bounds, children, scope, device, pose));
                current = (child, child_device, inner);
                break;
            }
            let Some((mut parent, siblings, outer, parent_device, pose)) = parents.pop() else {
                return Ok((!bounds.is_empty()).then_some(bounds));
            };
            if !bounds.is_empty() {
                parent.join(if parent_device.is_some() {
                    bounds
                } else {
                    pose.map_rect(bounds).0
                });
            }
            bounds = parent;
            children = siblings;
            scope = outer;
            device = parent_device;
        }
    }
}

fn own_bounds(
    ctx: &PictureContext<'_>,
    node: Element<'_, '_>,
    device: Option<&M44>,
) -> Result<(Rect, Option<attach::Host>)> {
    let mut bounds = Rect::default();
    let geometry = node
        .has_tag_name("shape")
        .then(|| geometry::resolve(ctx, geometry::element(node)?, false))
        .transpose()?;
    if let Some(geometry) = &geometry {
        bounds = if device.is_some() {
            geometry.paint_bounds
        } else {
            geometry
                .host_bounds
                .unwrap_or_else(|| geometry.path.compute_tight_bounds())
        };
        for stroke in elements(node).filter(|n| n.has_tag_name("stroke")) {
            bounds.join(geometry::stroke(ctx, stroke, geometry)?.compute_tight_bounds());
        }
    }
    if let Some(href) = node.unqualified_attribute("href") {
        if let Some(file) = ctx.file.references.get(href) {
            bounds.join(view_rect(file.viewport.unwrap_or(ctx.viewport))?);
        } else if let Some(picture) = ctx.file.media.get(href)
            && let Some(size) = picture.size_at(ctx.sample.time)?
        {
            bounds.join(view_rect(size.map(f64::from))?);
        }
    }
    if let Some(device) = device {
        ensure!(bounds.is_finite(), "nonfinite painted bounds");
        if !bounds.is_empty() {
            // Canvas concatenates its matrices before drawing geometry. Mapping
            // rectangles one ancestor at a time can round away visible detail.
            bounds = device.to_m33().map_rect(bounds).0;
            ensure!(
                bounds.is_finite() && !bounds.is_empty(),
                "invalid painted bounds"
            );
        }
    }
    Ok((bounds, geometry.as_ref().map(attach::Host::shape)))
}
