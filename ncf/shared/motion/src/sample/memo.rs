//! Reuse a checked rig's results across contours and attachments at one instant.
use super::{Result, Sample, Time, morph::is, physics};
use crate::UnqualifiedAttributes;
use kurbo::Affine;
use roxmltree::{Node, NodeId};
use std::cell::RefCell;
use std::collections::HashMap;

/// Children for one property, in declaration order.
type Tracks = HashMap<NodeId, HashMap<String, Vec<NodeId>>>;

#[derive(Default)]
pub(crate) struct Memo {
    pub(crate) constraints: HashMap<NodeId, super::constraint::Binding>,
    pub(crate) actions: HashMap<NodeId, std::rc::Rc<super::action::Action>>,
    targets: Tracks,
    animations: Tracks,
    morphs: HashMap<String, NodeId>,
    pub(super) writers: HashMap<String, (NodeId, usize)>,
    bones: HashMap<String, (NodeId, usize)>,
    current: RefCell<Values>,
    pub(super) ik: RefCell<super::ik::Solutions>,
    pub(super) step_ik: RefCell<super::ik::Solutions>,
    pub(super) step_weights: Steps<f64>,
    pub(super) step_maps: Steps<Affine>,
}

// Chains replay independently. Keep dense pages of the steps actually read,
// so a late reset never allocates the unused prefix. Each table can retain
// up to 8 MiB of values per prepared rig, regardless of the scene's duration.
const PAGE: usize = u128::BITS as usize;
const BUDGET: usize = 8 * 1024 * 1024;
// A presence bit per step avoids spending a second word per f64 on
// Option's discriminant. Any successful value remains representable.
struct Page<T> {
    present: u128,
    values: [T; PAGE],
}
type Pages<T> = HashMap<(NodeId, i64), Box<Page<T>>>;

#[derive(Default)]
pub(super) struct Steps<T>(RefCell<Pages<T>>);

impl<T: Copy + Default> Steps<T> {
    pub(super) fn read(
        &self,
        node: Node,
        k: i64,
        compute: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let key = (node.id(), k.div_euclid(PAGE as i64));
        let offset = k.rem_euclid(PAGE as i64) as usize;
        let bit = 1u128 << offset;
        if let Some(page) = self.0.borrow().get(&key)
            && page.present & bit != 0
        {
            return Ok(page.values[offset]);
        }
        let value = compute()?;
        let mut pages = self.0.borrow_mut();
        if pages.len() == BUDGET / size_of::<Page<T>>() && !pages.contains_key(&key) {
            pages.clear();
        }
        let page = pages.entry(key).or_insert_with(|| {
            Box::new(Page {
                present: 0,
                values: [T::default(); PAGE],
            })
        });
        page.values[offset] = value;
        page.present |= bit;
        Ok(value)
    }
}

impl Memo {
    /// Validation checks scope, timeline and uniqueness before these IDs are used.
    pub(crate) fn record(&mut self, node: Node) {
        let Some(owner) = node.parent_element() else {
            return;
        };
        if node.has_tag_name("animate") {
            if let Some(name) = node.unqualified_attribute("attributeName") {
                self.animations
                    .entry(owner.id())
                    .or_default()
                    .entry(name.into())
                    .or_default()
                    .push(node.id());
            }
        } else if is(node, "morph-target") {
            let properties = self.targets.entry(owner.id()).or_default();
            for a in node.attributes() {
                if a.namespace().is_none() && !matches!(a.name(), "morph" | "at") {
                    properties
                        .entry(a.name().into())
                        .or_default()
                        .push(node.id());
                }
            }
        } else if is(node, "morph") {
            self.morphs
                .insert(node.unqualified_attribute("id").unwrap().into(), node.id());
        } else if is(node, "spring") && node.has_unqualified_attribute("morphs") {
            for (index, id) in physics::outputs(node).into_iter().enumerate() {
                self.writers.insert(id.into(), (node.id(), index));
            }
        } else if is(node, "ik") || is(node, "spring") {
            for (index, id) in node
                .unqualified_attribute("bones")
                .unwrap()
                .split_ascii_whitespace()
                .enumerate()
            {
                self.bones.insert(id.into(), (node.id(), index));
            }
        }
    }
}

#[derive(Default)]
pub(crate) struct Values {
    time: Option<Time>,
    rate: Option<Time>,
    pub(crate) local: HashMap<NodeId, Affine>,
    pub(crate) world: HashMap<NodeId, crate::skin::WorldMap>,
    pub(super) weights: HashMap<NodeId, f64>,
}

impl Sample {
    pub(super) fn replay(&self) -> Option<(&Memo, i64)> {
        if self.springs.before {
            return None;
        }
        Some((self.springs.memo.as_deref()?, self.springs.step?))
    }

    /// An IK or spring chain is a child of its first bone's parent. A validated
    /// bone belongs to at most one chain. Keep the parent check for readers that
    /// recover from a duplicate group ID.
    pub(super) fn chain<'a, 'i>(
        &self,
        group: Node<'a, 'i>,
        kind: &str,
    ) -> Option<(Node<'a, 'i>, usize)> {
        if !is(group, "group") {
            return None;
        }
        let id = group.unqualified_attribute("id")?;
        let (chain, index) = if let Some(memo) = &self.springs.memo {
            let &(chain, index) = memo.bones.get(id)?;
            let chain = group.document().get_node(chain)?;
            if !is(chain, kind) || group.ancestors().nth(index + 1) != chain.parent_element() {
                return None;
            }
            (chain, index)
        } else {
            // Internal samples can also be constructed without an index.
            group
                .ancestors()
                .skip(1)
                .enumerate()
                .find_map(|(index, holder)| {
                    holder
                        .children()
                        .find(|n| {
                            is(*n, kind)
                                && n.unqualified_attribute("bones")
                                    .and_then(|names| names.split_ascii_whitespace().nth(index))
                                    == Some(id)
                        })
                        .map(|n| (n, index))
                })?
        };
        if kind == "ik"
            && index == 1
            && group.parent_element()?.unqualified_attribute("id")
                != chain
                    .unqualified_attribute("bones")?
                    .split_ascii_whitespace()
                    .next()
        {
            return None;
        }
        Some((chain, index))
    }

    pub(super) fn bound_morph<'a, 'i>(&self, node: Node<'a, 'i>, id: &str) -> Option<Node<'a, 'i>> {
        node.document()
            .get_node(*self.springs.memo.as_ref()?.morphs.get(id)?)
    }

    /// A spring step needs just the tracks for this property, even on a group
    /// with many drawings. Before preparation, inspect the owner's children directly.
    pub(super) fn tracks<'a, 'i, 'b>(
        &'b self,
        owner: Node<'a, 'i>,
        name: &'b str,
        targets: bool,
    ) -> impl Iterator<Item = Node<'a, 'i>> + 'b
    where
        'a: 'b,
    {
        let memo = self.springs.memo.as_ref();
        let tracks = memo.and_then(|memo| {
            let table = if targets {
                &memo.targets
            } else {
                &memo.animations
            };
            table.get(&owner.id())?.get(name)
        });
        let indexed = tracks
            .into_iter()
            .flatten()
            .map(move |id| owner.document().get_node(*id).unwrap());
        let raw = memo
            .is_none()
            .then_some(owner)
            .into_iter()
            .flat_map(|owner| owner.children())
            .filter(move |n| {
                if targets {
                    is(*n, "morph-target") && n.has_unqualified_attribute(name)
                } else {
                    n.has_tag_name("animate")
                        && n.unqualified_attribute("attributeName") == Some(name)
                }
            });
        indexed.chain(raw)
    }

    /// A seek or a change of timeline replaces the previous instant. IK's pre-spring
    /// pose and replay steps use different rules and must leave the caller's values alone.
    pub(crate) fn memoize<T: Copy>(
        &self,
        node: Node,
        table: impl Fn(&mut Values) -> &mut HashMap<NodeId, T>,
        compute: impl FnOnce() -> Result<T>,
    ) -> Result<T> {
        let Some(memo) = &self.springs.memo else {
            return compute();
        };
        if self.springs.before || self.springs.step.is_some() {
            return compute();
        }
        {
            let mut values = memo.current.borrow_mut();
            if values.time != self.time || values.rate != self.rate {
                values.time.clone_from(&self.time);
                values.rate.clone_from(&self.rate);
                values.local.clear();
                values.world.clear();
                values.weights.clear();
            } else if let Some(value) = table(&mut values).get(&node.id()) {
                return Ok(*value);
            }
        }
        // A world map reads local maps, which can read weights and other bones.
        let value = compute()?;
        let mut values = memo.current.borrow_mut();
        if values.time == self.time && values.rate == self.rate {
            table(&mut values).insert(node.id(), value);
        }
        Ok(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::seconds;
    use roxmltree::Document;

    #[test]
    fn a_nested_seek_cannot_write_into_another_instant() {
        let doc = Document::parse(r#"<scene><group><morph id="m"/></group></scene>"#).unwrap();
        let morph = doc.descendants().find(|n| is(*n, "morph")).unwrap();
        let base = Sample::new(&doc, None, &[]).unwrap();
        let zero = base.at(Some(seconds("0s").unwrap()));
        fn weights(v: &mut Values) -> &mut HashMap<NodeId, f64> {
            &mut v.weights
        }
        let result = base.memoize(morph, weights, || {
            assert_eq!(zero.memoize(morph, weights, || Ok(2.))?, 2.);
            Ok(1.)
        });
        assert_eq!(result.unwrap(), 1.);
        assert_eq!(zero.memoize(morph, weights, || unreachable!()).unwrap(), 2.);
        for sample in [zero.before_springs(), zero.at_step(0)] {
            assert_eq!(sample.memoize(morph, weights, || Ok(3.)).unwrap(), 3.);
        }
        assert_eq!(zero.memoize(morph, weights, || unreachable!()).unwrap(), 2.);
        assert!(
            base.memoize(morph, weights, || Err("failure".into()))
                .is_err()
        );
        assert_eq!(base.memoize(morph, weights, || Ok(4.)).unwrap(), 4.);
    }

    #[test]
    fn replay_pages_are_sparse_and_only_share_successes() {
        let doc = Document::parse("<scene/>").unwrap();
        let node = doc.root_element();
        let steps = Steps::<f64>::default();
        let late = 1 << 44;
        assert!(steps.read(node, late, || Err("failure".into())).is_err());
        assert_eq!(steps.read(node, late, || Ok(7.)).unwrap(), 7.);
        assert_eq!(steps.read(node, late + 1, || Ok(8.)).unwrap(), 8.);
        assert_eq!(steps.read(node, late, || unreachable!()).unwrap(), 7.);
        for index in [127, 64, 63, 2] {
            assert!(
                steps
                    .read(node, late + index, || Err("hole".into()))
                    .is_err()
            );
            let value = index as f64;
            steps.read(node, late + index, || Ok(value)).unwrap();
            assert_eq!(
                steps.read(node, late + index, || unreachable!()).unwrap(),
                value
            );
        }
        assert_eq!(steps.0.borrow().len(), 1);
        for i in 0..BUDGET / size_of::<Page<f64>>() {
            steps.read(node, (i * PAGE) as i64, || Ok(0.)).unwrap();
        }
        assert_eq!(steps.0.borrow().len(), 1);
        assert_eq!(steps.read(node, late, || Ok(9.)).unwrap(), 9.);
    }

    #[test]
    fn seeks_across_resets_match_uncached_replay_with_each_input_history() {
        let doc = Document::parse(
            r#"<scene frame-rate="24"><group>
          <morph id="head" min="0" max="1"/><morph id="a"/><morph id="b"/>
          <spring morphs="a b" frequency="2" damping="0.3" reach="32" resets="1/2s">
            <input morph="head" x="24"/>
          </spring>
          <group id="base">
            <morph-target morph="b" translate-y="2" rotate="0.5"/>
            <spring bones="bob" frequency="2" damping="0.2" reach="48" resets="12f"/>
            <group id="bob" pivot-x="8"><morph-target morph="a" rotate="1"/></group>
          </group>
          <mesh points="0,1 1,1 1,2"><skin bones="bob"/></mesh>
        </group></scene>"#,
        )
        .unwrap();
        let mesh = doc.descendants().find(|n| is(*n, "mesh")).unwrap();
        let mut histories = Vec::new();
        for input in ["head=0@0s,1@1s", "head=1"] {
            let sets = [input.to_owned()];
            let shared = Sample::new(&doc, None, &sets).unwrap();
            let mut history = Vec::new();
            for t in ["0.75s", "1/24s", "239/480s", "0.5s", "0.75s"] {
                let time = Some(seconds(t).unwrap());
                let mut cold = Sample::new(&doc, time.clone(), &sets).unwrap();
                cold.springs.memo = None;
                let expected = cold.points(mesh).unwrap();
                let sample = shared.at(time);
                assert_eq!(sample.points(mesh).unwrap(), expected);
                assert_eq!(sample.points(mesh).unwrap(), expected);
                history.push(expected);
            }
            histories.push(history);
        }
        assert_ne!(histories[0], histories[1]);
    }
}
