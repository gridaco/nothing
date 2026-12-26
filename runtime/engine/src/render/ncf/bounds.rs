//! The box a drawable and everything in it covers.
use super::{
    Element, attach, elements, geometry, is_drawable,
    moment::{DrawableScope, Moment, Present},
    outline, stroke, view_box,
};
use anyhow::Result;
use nothing_format::ncf::UnqualifiedAttributes;
use nothing_picture::Bounds;
use std::rc::Rc;

pub(super) fn drawable_bounds(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<Option<Bounds>> {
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
                let Some(Present { place, source, .. }) = scope.context(ctx).visible(child)? else {
                    continue;
                };
                let mut inner = scope.clone();
                if let Some(source) = source {
                    inner.time = Some(Rc::new(source));
                }
                parents.push((bounds, children, scope, place));
                current = (child, inner);
                break;
            }
            let Some((parent, siblings, outer, place)) = parents.pop() else {
                return Ok((!bounds.is_empty()).then_some(bounds));
            };
            bounds = parent.with(place.around(&bounds));
            children = siblings;
            scope = outer;
        }
    }
}

fn own_bounds(ctx: &Moment<'_>, node: Element<'_, '_>) -> Result<(Bounds, Option<attach::Host>)> {
    let mut bounds = Bounds::NOTHING;
    let geometry = node
        .has_tag_name("shape")
        .then(|| geometry::resolve(ctx, geometry::element(node)?, false))
        .transpose()?;
    if let Some(geometry) = &geometry {
        let around = |path: &skia_safe::Path| outline::bounds(path.compute_tight_bounds());
        let own = geometry.host_bounds;
        bounds = bounds.with(own.unwrap_or_else(|| around(&geometry.region.path)));
        for stroke in elements(node).filter(|n| n.has_tag_name("stroke")) {
            bounds = bounds.with(around(&stroke::region(ctx, stroke, geometry)?.path));
        }
    }
    if let Some(href) = node.unqualified_attribute("href") {
        if let Some(file) = ctx.file.references.get(href) {
            bounds = bounds.with(view_box(file.viewport.unwrap_or(ctx.viewport))?);
        } else if let Some(picture) = ctx.file.media.get(href)
            && let Some(size) = picture.size_at(ctx.sample.time)?
        {
            bounds = bounds.with(view_box(size.map(f64::from))?);
        }
    }
    Ok((bounds, geometry.as_ref().map(attach::Host::shape)))
}
