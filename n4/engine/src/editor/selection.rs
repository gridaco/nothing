//! Viewport targeting policy over the sampled leaf hits and session selection.

use super::{Draft, EditorSession, LayerRef, ROOT, Target};
use std::collections::HashSet;
use std::sync::Arc;

/// Occurrence and child addresses are valid on the captured side of an edit.
/// Keep its shared source bytes so an external reload can prove which addresses
/// still refer to the same authored input.
#[derive(Clone)]
pub(super) struct Bookmark {
    scope: String,
    pub(super) targets: Vec<Target>,
    sources: Draft,
}

impl Bookmark {
    pub(super) fn same_selection(&self, other: &Self) -> bool {
        self.scope == other.scope && self.targets == other.targets
    }

    pub(super) fn rebind(&mut self, session: &EditorSession) {
        let same_source = |file| {
            let absolute = session.root().join(file);
            self.sources
                .get(&absolute)
                .is_some_and(|bytes| session.working.get(&absolute) == Some(bytes))
        };
        let same_occurrence = |mut path: &str| {
            while path != ROOT {
                if session.inspection().placement(path).is_none() {
                    return false;
                }
                let holder = path.rsplit_once('/').map(|(parent, _)| parent);
                if !session.index_file(holder).is_some_and(&same_source) {
                    return false;
                }
                path = holder.unwrap_or(ROOT);
            }
            true
        };
        if !same_occurrence(&self.scope) {
            self.scope = ROOT.into();
        }
        self.targets.retain(|target| {
            if matches!(target, Target::Marker { .. }) {
                return true;
            }
            session.valid_target(target)
                && match target {
                    Target::Layer { layer } => same_occurrence(&layer.occurrence),
                    Target::Placement { occurrence } => same_occurrence(occurrence),
                    Target::Track { scope, .. } => same_occurrence(scope),
                    Target::Marker { .. } => {
                        unreachable!("marker identity does not use a row address")
                    }
                }
                && session
                    .selection_source(target)
                    .is_some_and(|source| same_source(source.file))
        });
        self.sources = Arc::clone(&session.working);
    }
}

impl EditorSession {
    pub(super) fn selection_bookmark(&self) -> Bookmark {
        Bookmark {
            scope: self.scope.clone(),
            targets: self.selections.clone(),
            sources: Arc::clone(&self.working),
        }
    }

    pub(super) fn restore_selection(&mut self, bookmark: &Bookmark) {
        let scope =
            if bookmark.scope == ROOT || self.inspection().placement(&bookmark.scope).is_some() {
                &bookmark.scope
            } else {
                ROOT
            };
        if self.scope != scope {
            self.scope = scope.into();
            self.change_hover(None);
            self.change_measurement(None);
            self.hud_version += 1;
        }
        let targets = bookmark
            .targets
            .iter()
            .filter(|target| self.valid_target(target))
            .cloned()
            .collect();
        self.change_selection(targets);
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum TargetMode {
    Focus,
    Drill,
    Deepest,
}

/// Each nonempty prefix of a leaf address names a layer in the same occurrence.
/// The current selection determines the focus depth within that occurrence.
pub(super) fn resolve_layer(
    mut leaf: LayerRef,
    selection: &[Target],
    mode: TargetMode,
) -> LayerRef {
    if leaf.layers.len() <= 1 || mode == TargetMode::Deepest {
        return leaf;
    }

    let focused_paths = selection.iter().filter_map(|target| match target {
        Target::Layer { layer } if layer.occurrence == leaf.occurrence => {
            Some(layer.layers.as_slice())
        }
        _ => None,
    });
    let depth = (1..=leaf.layers.len())
        .min_by_key(|&depth| {
            let candidate = &leaf.layers[..depth];
            (target_rank(candidate, focused_paths.clone(), mode), depth)
        })
        .unwrap_or(1);
    leaf.layers.truncate(depth);
    leaf
}

fn target_rank<'a>(
    candidate: &[usize],
    focus: impl Iterator<Item = &'a [usize]>,
    mode: TargetMode,
) -> (u8, usize, bool) {
    let mut nearest = usize::MAX;
    let mut lateral = usize::MAX;
    let mut selected = false;
    let mut ancestor = false;
    let mut descendant = false;

    for path in focus {
        let shared = candidate
            .iter()
            .zip(path)
            .take_while(|(a, b)| a == b)
            .count();
        let up = candidate.len() - shared;
        let down = path.len() - shared;
        nearest = nearest.min(up + down);
        // A sibling is a slightly closer lateral target than a parent or child.
        lateral = lateral.min(if up == 1 && down == 1 {
            9
        } else {
            10 * (up + down)
        });
        selected |= up == 0 && down == 0;
        ancestor |= up == 0 && down > 0;
        descendant |= up > 0 && down == 0;
    }

    if mode == TargetMode::Drill && descendant && !selected {
        return (0, nearest, false);
    }
    // A normal click stays at the selection or moves laterally. Proper
    // ancestors can only win when there is no other candidate in the chain.
    let climbs = ancestor && !selected;
    (
        1 + u8::from(climbs),
        lateral,
        mode == TargetMode::Drill && !descendant,
    )
}

pub(super) fn tap_selection(
    baseline: &[Target],
    target: Option<Target>,
    toggle: bool,
) -> Vec<Target> {
    if !toggle {
        return target.into_iter().collect();
    }

    let mut selection = baseline.to_vec();
    if let Some(target) = target {
        if let Some(index) = selection.iter().position(|selected| *selected == target) {
            selection.remove(index);
        } else {
            selection.push(target);
        }
    }
    selection
}

/// The sampler returns unique hits in front-to-back order. An additive
/// marquee keeps the original selection and primary target before these hits.
pub(super) fn marquee_selection(
    layers: Vec<LayerRef>,
    baseline: &[Target],
    additive: bool,
) -> Vec<Target> {
    if !additive || baseline.is_empty() {
        return layers
            .into_iter()
            .map(|layer| Target::Layer { layer })
            .collect();
    }

    let selected: HashSet<_> = baseline
        .iter()
        .filter_map(|target| match target {
            Target::Layer { layer } => Some((layer.occurrence.as_str(), layer.layers.as_slice())),
            _ => None,
        })
        .collect();
    let mut selection = baseline.to_vec();
    selection.extend(layers.into_iter().filter_map(|layer| {
        (!selected.contains(&(layer.occurrence.as_str(), layer.layers.as_slice())))
            .then_some(Target::Layer { layer })
    }));
    selection
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layer(layers: &[usize]) -> LayerRef {
        LayerRef {
            occurrence: "V2:art@0".into(),
            layers: layers.to_vec(),
        }
    }

    fn target(layers: &[usize]) -> Target {
        Target::Layer {
            layer: layer(layers),
        }
    }

    #[test]
    fn the_first_pick_targets_the_outer_group_and_deepest_reaches_the_leaf() {
        let leaf = layer(&[0, 1, 2]);
        assert_eq!(
            resolve_layer(leaf.clone(), &[], TargetMode::Focus),
            layer(&[0])
        );
        assert_eq!(
            resolve_layer(leaf.clone(), &[target(&[0])], TargetMode::Deepest),
            leaf
        );
    }

    #[test]
    fn a_focused_group_stays_selected_until_drill_moves_one_level_inward() {
        let leaf = layer(&[0, 1, 2]);
        assert_eq!(
            resolve_layer(leaf.clone(), &[target(&[0])], TargetMode::Focus),
            layer(&[0])
        );
        assert_eq!(
            resolve_layer(leaf.clone(), &[target(&[0])], TargetMode::Drill),
            layer(&[0, 1])
        );
        assert_eq!(
            resolve_layer(leaf, &[target(&[0, 1])], TargetMode::Drill),
            layer(&[0, 1, 2])
        );
    }

    #[test]
    fn a_lateral_pick_prefers_the_sibling_group_and_does_not_climb_to_a_shared_parent() {
        let leaf = layer(&[0, 1, 2]);
        assert_eq!(
            resolve_layer(leaf.clone(), &[target(&[0, 0])], TargetMode::Focus),
            layer(&[0, 1])
        );
        let cousin = layer(&[0, 1]);
        assert_eq!(
            resolve_layer(cousin.clone(), &[target(&[0, 0, 2])], TargetMode::Focus),
            cousin
        );
    }

    #[test]
    fn another_occurrence_of_the_same_artwork_has_its_own_focus() {
        let other = LayerRef {
            occurrence: "V2:art@24".into(),
            layers: vec![0, 1],
        };
        assert_eq!(
            resolve_layer(
                layer(&[0, 1, 2]),
                &[Target::Layer { layer: other }],
                TargetMode::Focus
            ),
            layer(&[0])
        );
    }

    #[test]
    fn a_tap_can_narrow_or_toggle_an_ordered_selection() {
        let baseline = [target(&[1]), target(&[2])];
        assert_eq!(
            tap_selection(&baseline, Some(target(&[2])), false),
            [target(&[2])]
        );
        assert_eq!(
            tap_selection(&baseline, Some(target(&[2])), true),
            [target(&[1])]
        );
        assert_eq!(
            tap_selection(&baseline, Some(target(&[3])), true),
            [target(&[1]), target(&[2]), target(&[3])]
        );
        assert_eq!(tap_selection(&baseline, None, true), baseline);
    }

    #[test]
    fn a_live_additive_marquee_leaves_the_baseline_when_fresh_hits_disappear() {
        let baseline = [target(&[2]), target(&[0])];
        assert_eq!(
            marquee_selection(vec![layer(&[3]), layer(&[2]), layer(&[1])], &baseline, true),
            [target(&[2]), target(&[0]), target(&[3]), target(&[1])]
        );
        assert_eq!(
            marquee_selection(vec![layer(&[1])], &baseline, true),
            [target(&[2]), target(&[0]), target(&[1])]
        );
        assert_eq!(marquee_selection(vec![], &baseline, true), baseline);
        assert_eq!(
            marquee_selection(vec![layer(&[3]), layer(&[1])], &baseline, false),
            [target(&[3]), target(&[1])]
        );
    }
}
