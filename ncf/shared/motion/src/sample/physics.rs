//! Draft: physics as parameters.
//!
//! A `spring` with `morphs` instead of `bones` swings a chain of virtual pendulums and writes
//! each one's swing into a morph's weight. Its `input` children carry the chain: the first
//! link's pivot is the sum of each input morph's weight times its `x` and `y`, and its angle
//! the sum of the weights times `angle`, in degrees. Each further link hangs from the tip of the
//! one before, turned by that link's swing. The links step by the recurrence of bone springs,
//! with ρ = 1, on the same steps and cache. The output morph's weight is `scale` × φ in degrees.
//!
//! Inputs are keyed weights (parameters included), so a spring's outputs resolve with keyed
//! weights, before anything reads geometry. An output morph's targets may set what a keyed
//! morph's set.
use super::corrective::source;
use super::morph::{Refusal, character_data, is, position, tag, walk};
use super::spring::{Input, READER, State, advance, instant, start, values};
use super::{Result, Sample, Time, at};
use crate::skin::{number, timeline};
use crate::xml::UnqualifiedAttributes;
use kurbo::Vec2;
use num_traits::Signed;
use roxmltree::{Node, NodeId};

/// The morph IDs a spring writes, in order.
pub(super) fn outputs<'a>(spring: Node<'a, '_>) -> Vec<&'a str> {
    spring
        .unqualified_attribute("morphs")
        .unwrap_or("")
        .split_ascii_whitespace()
        .collect()
}

/// The group a morph spring's names are walked from.
fn holder<'a, 'i>(spring: Node<'a, 'i>) -> Node<'a, 'i> {
    spring.parent_element().expect("a spring has a parent")
}

/// The spring that writes `morph`, and the morph's link index.
pub(super) fn writer<'a, 'i>(morph: Node<'a, 'i>) -> Option<(Node<'a, 'i>, usize)> {
    let id = morph.unqualified_attribute("id")?;
    morph.document().descendants().find_map(|n| {
        if !is(n, "spring") || !n.has_unqualified_attribute("morphs") || !is(holder(n), "group") {
            return None;
        }
        let index = outputs(n).iter().position(|o| *o == id)?;
        (walk(holder(n), id, "spring").ok() == Some(morph)).then_some((n, index))
    })
}

/// Document checks of a spring that writes morphs.
pub(super) fn check<'a, 'i>(spring: Node<'a, 'i>) -> std::result::Result<(), Refusal<'a, 'i>> {
    let fail = |message: String| Err((spring, message));
    if !is(holder(spring), "group") {
        return fail("a spring that writes morphs is a direct child of a <group>".into());
    }
    if character_data(spring) {
        return fail("unexpected character data".into());
    }
    let names = outputs(spring);
    if names.is_empty() {
        return fail("morphs must name one or more morphs".into());
    }
    for (i, name) in names.iter().enumerate() {
        if names[..i].contains(name) {
            return fail(format!("morph \"{name}\" is listed twice"));
        }
        let morph = walk(holder(spring), name, "spring").map_err(|m| (spring, m))?;
        if source(morph).is_some()
            || morph.has_unqualified_attribute("weight")
            || morph.children().any(|n| is(n, "animate"))
        {
            return fail(format!(
                "morph \"{name}\" has its own weight; a spring writes a morph with no keys, weight, drive or combine"
            ));
        }
        if let Some(earlier) = spring
            .document()
            .descendants()
            .take_while(|n| *n != spring)
            .find(|n| is(*n, "spring") && outputs(*n).contains(name))
            .filter(|n| walk(holder(*n), name, "spring").ok() == Some(morph))
        {
            return fail(format!(
                "morph \"{name}\" is already written by the spring at {}",
                position(earlier)
            ));
        }
    }
    values(spring, names.len()).map_err(|m| (spring, m))?;
    let inputs: Vec<Node> = spring.children().filter(Node::is_element).collect();
    if inputs.is_empty() {
        return fail("a spring that writes morphs has at least one <input>".into());
    }
    for input in inputs {
        let bad = |message: String| Err((input, message));
        if !is(input, "input") {
            return bad(format!(
                "a spring that writes morphs holds only <input>, not <{}>",
                tag(input)
            ));
        }
        if input.children().any(|n| n.is_element()) || character_data(input) {
            return bad("an input has no content".into());
        }
        let Some(id) = input.unqualified_attribute("morph") else {
            return bad("missing required attribute morph".into());
        };
        let morph = walk(holder(spring), id, "input").map_err(|m| (input, m))?;
        if source(morph).is_some() || writer(morph).is_some() {
            return bad(format!(
                "morph \"{id}\" is driven, combined or written by a spring; an input reads a keyed weight"
            ));
        }
        if timeline(morph) != timeline(spring) {
            return bad(format!(
                "morph \"{id}\" is declared at {}, across a sequence boundary",
                position(morph)
            ));
        }
        for name in ["x", "y", "angle"] {
            if let Some(raw) = input.unqualified_attribute(name)
                && number(raw).is_none()
            {
                return bad(format!("invalid {name} \"{raw}\"; a finite number"));
            }
        }
    }
    Ok(())
}

/// Source coefficients never change within a checked spring. The bound
/// morph still reads its track, host input and range at each simulation step.
pub(super) struct Binding {
    morph: NodeId,
    offset: Vec2,
    angle: f64,
}

pub(super) fn bindings(spring: Node) -> Result<Vec<Binding>> {
    spring
        .children()
        .filter(|n| is(*n, "input"))
        .map(|input| {
            let id = input.unqualified_attribute("morph").unwrap_or("");
            let morph = walk(holder(spring), id, "input").map_err(|e| at(input, e))?;
            let value = |name| {
                input
                    .unqualified_attribute(name)
                    .and_then(number)
                    .unwrap_or(0.0)
            };
            Ok(Binding {
                morph: morph.id(),
                offset: Vec2::new(value("x"), value("y")),
                angle: value("angle").to_radians(),
            })
        })
        .collect()
}

impl Sample {
    /// The weight a spring writes into `morph`: scale × φ in degrees, 0 at Base and before 0.
    pub(super) fn written_weight(&self, spring: Node, index: usize) -> Result<f64> {
        let Some(t) = &self.time else {
            return Ok(0.0);
        };
        if t.is_negative() {
            return Ok(0.0);
        }
        let weight = self.output_swing(spring, index, t);
        if self.springs.step.is_some() {
            return weight;
        }
        weight.map_err(|e| e.replace(READER, super::morph::INSTANT))
    }

    fn output_swing(&self, spring: Node, index: usize, t: &Time) -> Result<f64> {
        let (k, f) = instant(t).ok_or_else(|| at(spring, "the instant is out of range"))?;
        let mut phi = self.link_phi(spring, index, k)?;
        if f > 0.0 {
            phi = (1.0 - f) * phi + f * self.link_phi(spring, index, k + 1)?;
        }
        Ok(self.params(spring)?.constants[index].scale * phi.to_degrees())
    }

    /// φ_k of link `index`, run from the latest start at or before `k`.
    fn link_phi(&self, spring: Node, index: usize, k: i64) -> Result<f64> {
        let params = self.params(spring)?;
        let s = start(&params.starts, k);
        let end = usize::try_from(k - s).map_err(|_| at(spring, "the instant is out of range"))?;
        let key = |link| (spring.id(), link, s);
        // The parent state at the same step already holds its pivot, input
        // angle and swing. Its tip is the next pivot. Evaluate the keyed inputs
        // only at the root, including when the last link is requested first.
        for link in 0..=index {
            let len = self
                .springs
                .cache
                .borrow()
                .runs
                .get(&key(link))
                .map_or(0, Vec::len);
            for i in len..=end {
                let input = if link == 0 {
                    self.link_input(spring, &params.inputs, s + i as i64)?
                } else {
                    let parent = self.springs.cache.borrow().runs[&key(link - 1)][i];
                    let theta = parent.input.theta + parent.phi;
                    Input {
                        pivot: parent.input.pivot
                            + Vec2::new(-theta.sin(), theta.cos())
                                * params.constants[link - 1].reach,
                        theta,
                        rho: 1.0,
                    }
                };
                let mut cache = self.springs.cache.borrow_mut();
                let run = cache.runs.entry(key(link)).or_default();
                let state = match run.last() {
                    None => State::rest(input),
                    Some(previous) => {
                        let earlier = run[i.saturating_sub(2)].input;
                        advance(params.constants[link], *previous, earlier, input)
                    }
                };
                run.push(state);
            }
        }
        Ok(self.springs.cache.borrow().runs[&key(index)][end].phi)
    }

    /// The first link's pivot and angle at step `k`.
    fn link_input(&self, spring: Node, inputs: &[Binding], k: i64) -> Result<Input> {
        let step = self.at_step(k);
        let mut pivot = Vec2::ZERO;
        let mut theta = 0.0;
        for input in inputs {
            let morph = spring
                .document()
                .get_node(input.morph)
                .expect("bound input");
            let w = step.keyed_weight(morph)?;
            pivot += input.offset * w;
            theta += input.angle * w;
        }
        Ok(Input {
            pivot,
            theta,
            rho: 1.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use roxmltree::Document;

    #[test]
    fn the_tail_reads_the_parent_tip_even_when_requested_first_after_a_reset() {
        let doc = Document::parse(
            r#"<scene frame-rate="24"><group>
              <morph id="head" min="0" max="1"/>
              <morph id="a"/><morph id="b"/><morph id="c"/>
              <spring morphs="a b c" frequency="2" damping="0.3" reach="10 20 30" resets="1/480s">
                <input morph="head" x="4" angle="15"/>
                <input morph="head" y="8" angle="45"/>
              </spring>
            </group></scene>"#,
        )
        .unwrap();
        let sample = Sample::new(&doc, None, &["head=0@0f,1@1f".into()]).unwrap();
        let spring = doc.descendants().find(|n| is(*n, "spring")).unwrap();
        let tail = sample.link_phi(spring, 2, 10).unwrap();
        assert_ne!(tail, 0.0);
        let cache = sample.springs.cache.borrow();
        assert_eq!(cache.runs.len(), 3);
        let run = |i| &cache.runs[&(spring.id(), i, 1)];
        for j in 0..3 {
            assert_eq!(run(j).len(), 10);
            assert_eq!(run(j)[0].phi, 0.0);
        }
        let mut pivot = Vec2::new(4.0, 8.0);
        let mut theta = 15f64.to_radians() + 45f64.to_radians();
        for (j, reach) in [10.0, 20.0, 30.0].into_iter().enumerate() {
            let state = run(j)[9];
            assert_eq!(state.input.pivot, pivot);
            assert_eq!(state.input.theta, theta);
            theta += state.phi;
            pivot += Vec2::new(-theta.sin(), theta.cos()) * reach;
        }
    }
}
