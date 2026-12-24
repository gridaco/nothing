//! What each node covers, and what it needs for that: whether it depends on
//! what is below, and whether it takes an image of its own.
use super::{Limit, Node, What, cut, edges, filled, piles};
use crate::{
    cut::Shape,
    effects,
    mark::ends_itself,
    pixels::{Area, Block},
};
use nothing_picture::{Blend, Effect};
use std::ops::Range;

/// Find out what each node covers. `first` is the number of the first one.
pub(super) fn measured(mut nodes: Vec<Node<'_>>, first: usize) -> Vec<Node<'_>> {
    for at in (0..nodes.len()).rev() {
        measure(&mut nodes, first, at);
    }
    nodes
}

/// Find out what a node covers. What stands in it knows already.
fn measure(nodes: &mut [Node<'_>], first: usize, at: usize) {
    let [mask, next] = [nodes[at].mask, nodes[at].next].map(|number| number - first);
    let inside = gather(nodes, first, at + 1..mask);
    let mask = gather(nodes, first, mask..next).area;
    let node = &nodes[at];
    let place = &node.place;
    let on = |shape: &Shape| place.area(&cut(shape).bounds);
    let (mut mixes, mut own, mut once) = (false, false, true);
    let mut softened = Area::NOTHING;
    let area = match &node.what {
        What::Shape { shape, inks, mark } => {
            mixes = inks.first().is_some_and(|ink| ink.blend != Blend::Normal);
            once = inks.len() < 2 || piles(inks, *mark);
            match mark {
                // What is there already has soft edges.
                Some(mark) if ends_itself(mark) => Block::around(on(shape)).area(),
                _ => on(shape),
            }
        }
        What::BoxShadow {
            shadow,
            edge,
            caster,
        } => match caster {
            _ if shadow.inset => on(edge),
            Some(caster) => effects::cast(on(caster), &shadow.shadow, place),
            None => Area::NOTHING,
        },
        What::Footage(frame) => place.area(&super::frame(frame)),
        What::Bent(bent) => place.area(&bent.mesh.bounds()),
        What::Together(group) => {
            let mut painted = inside.area;
            let glass = group.glass.is_some();
            if let Some(glass) = &group.glass {
                // Its image already shows how much of a pixel a shape covers.
                let shape = glass.within.as_ref();
                softened = shape.map_or(node.seen, |shape| {
                    let filled = filled(shape, place);
                    filled.unwrap_or_else(|| Block::around(on(shape))).area()
                });
                painted = painted.with(softened);
            }
            let steps = group.effects;
            for effect in steps {
                painted = effects::leaves(painted, effect, place);
            }
            if !steps.is_empty() {
                // They leave an image of whole pixels.
                painted = Block::around(painted).area();
            }
            let soft = group.clip.is_some() || matches!(group.mask, Some(Limit::Painted(_)));
            let part = group.opacity < 1.;
            mixes = match group.blend {
                Some(blend) => blend != Blend::Normal,
                None => inside.mixes || glass,
            };
            let repeats = !inside.once && steps.is_empty() || glass;
            own = soft
                || group.blend.is_some() && steps.is_empty() && inside.mixes
                || repeats && (part || group.blend.is_some() && mixes);
            once = own || !repeats;
            if let Some(clip) = group.clip.filter(|clip| !clip.inverted) {
                let bents = clip.by.iter().map(|bent| place.area(&bent.mesh.bounds()));
                painted = painted.within(bents.fold(Area::NOTHING, Area::with));
            }
            match &group.mask {
                // The colors at its edges go on, so a shadow can bring them
                // anywhere. A shader can paint where nothing was.
                Some(Limit::Frame(scene)) if !painted.is_empty() || steps.iter().any(is_look) => {
                    place.area(&edges(scene))
                }
                Some(limit) => painted.within(limit.area(place).unwrap_or(mask)),
                None => painted,
            }
        }
        What::Scene(scene) => {
            let full = scene.background.is_some();
            let edges = place.area(&edges(scene));
            // Nothing lies below the outermost scene, or one on an image of its
            // own that its camera changes.
            own = inside.mixes && at > 0 && effects::busy(&scene.effects).is_empty();
            once = own || inside.area.is_empty() || !full && inside.once;
            if full {
                edges
            } else {
                inside.area.within(edges)
            }
        }
        What::Space(scene, _) if scene.background.is_none() && inside.area.is_empty() => {
            Area::NOTHING
        }
        What::Space(scene, _) => place.area(&edges(scene)),
        What::Part => inside.area,
    };
    let node = &mut nodes[at];
    node.inside = inside.area;
    node.area = area.within(node.seen);
    node.softened = softened.within(node.area);
    let shows = !node.area.is_empty();
    node.mixes = mixes && shows;
    node.own = own && shows;
    node.once = once || !shows;
}

fn is_look(effect: &Effect) -> bool {
    matches!(effect, Effect::Look(_))
}

/// What some nodes do together.
struct Gathered {
    area: Area,
    mixes: bool,
    once: bool,
}

fn gather(nodes: &[Node<'_>], first: usize, range: Range<usize>) -> Gathered {
    // More than these are hardly ever apart, and it takes long to find out.
    const COMPARED: usize = 64;
    let mut apart: Vec<Area> = Vec::new();
    let mut all = Gathered {
        area: Area::NOTHING,
        mixes: false,
        once: true,
    };
    let mut at = range.start;
    while at < range.end {
        let node = &nodes[at];
        at = node.next - first;
        if node.area.is_empty() {
            continue;
        }
        all.area = all.area.with(node.area);
        all.mixes |= node.mixes;
        all.once = all.once
            && node.once
            && apart.len() < COMPARED
            && (apart.iter()).all(|other| other.within(node.area).is_empty());
        if all.once {
            apart.push(node.area);
        }
    }
    all
}
