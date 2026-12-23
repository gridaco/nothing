//! The box a drawable and everything in it covers.
use super::{
    Element, attach, elements, geometry, is_drawable,
    moment::{DrawableScope, Moment, Present},
    stroke, view_rect,
};
use anyhow::Result;
use nothing_format::ncf::UnqualifiedAttributes;
use skia_safe::Rect;
use std::rc::Rc;

pub(super) fn drawable_bounds(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<Option<Rect>> {
    // A child's local rectangle must include its descendants before it is
    // mapped back into its parent. Keep unfinished unions on the heap.
    let mut parents = Vec::new();
    let mut current = (node, DrawableScope::default());
    loop {
        let (node, mut scope) = current;
        let sampled = scope.context(ctx);
        let (mut bounds, host) = own_bounds(&sampled, node)?;
        if let Some(host) = host {
            scope.host = Some(Rc::new(host));
        }
        let mut children = elements(node).filter(|&child| is_drawable(child));
        loop {
            if let Some(child) = children.next() {
                let Some(Present { matrix, source, .. }) = scope.context(ctx).visible(child)?
                else {
                    continue;
                };
                let mut inner = scope.clone();
                if let Some(source) = source {
                    inner.time = Some(Rc::new(source));
                }
                parents.push((bounds, children, scope, matrix));
                current = (child, inner);
                break;
            }
            let Some((mut parent, siblings, outer, matrix)) = parents.pop() else {
                return Ok((!bounds.is_empty()).then_some(bounds));
            };
            if !bounds.is_empty() {
                parent.join(matrix.map_rect(bounds).0);
            }
            bounds = parent;
            children = siblings;
            scope = outer;
        }
    }
}

fn own_bounds(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<(Rect, Option<attach::Host>)> {
    let mut bounds = Rect::default();
    let geometry = node
        .has_tag_name("shape")
        .then(|| geometry::resolve(ctx, geometry::element(node)?, false))
        .transpose()?;
    if let Some(geometry) = &geometry {
        bounds = geometry
            .host_bounds
            .unwrap_or_else(|| geometry.region.path.compute_tight_bounds());
        for stroke in elements(node).filter(|n| n.has_tag_name("stroke")) {
            bounds.join(stroke::region(ctx, stroke, geometry)?.compute_tight_bounds());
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
    Ok((bounds, geometry.as_ref().map(attach::Host::shape)))
}
