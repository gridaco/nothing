//! Poses, parts that take turns showing.
//!
//! A `pose` names two or more parts, each one or more groups, and a keyed morph whose weight,
//! rounded, selects the part to show. When the selection changes, the shown part fades in over
//! `fade` and the others fade out under it, by Live2D Cubism's pose rule: the shown part's
//! opacity rises by h / fade each step, and every other part is held under a cap that keeps the
//! two together from letting much of the background through. The opacities run on the springs'
//! steps of h = 1/240 s from time 0, cached per document like spring states, and blend linearly
//! between two steps. A part's opacity multiplies the opacity of each of its groups.
use super::corrective::{declaration, source};
use super::morph::{Refusal, character_data, is, position, tag, walk};
use super::spring::STEPS;
use super::{Result, Sample, Time, at};
use crate::skin::timeline;
use crate::xml::UnqualifiedAttributes;
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive};
use roxmltree::Node;

/// The background-preserving rule of Live2D's pose: past this share of see-through, the parts
/// that fade out are held up.
const BACK_OPACITY: f64 = 0.15;

/// The parts of a pose: group IDs, a part's groups joined by commas.
fn parts<'a>(pose: Node<'a, '_>) -> Vec<Vec<&'a str>> {
    pose.unqualified_attribute("parts")
        .unwrap_or("")
        .split_ascii_whitespace()
        .map(|part| part.split(',').collect())
        .collect()
}

fn clock(pose: Node, token: &str) -> std::result::Result<Time, String> {
    let rate = pose
        .document()
        .root_element()
        .unqualified_attribute("frame-rate")
        .and_then(|r| super::rate(r).ok());
    let sample = Sample::base(rate);
    sample
        .placement_time(token)
        .ok()
        .filter(|t| !t.is_negative())
        .ok_or_else(|| {
            format!(
                "invalid fade \"{token}\"; a fade is an integer frame count with f or exact seconds with s, at least 0"
            )
        })
}

/// The fade in seconds.
fn fade(pose: Node) -> std::result::Result<f64, String> {
    match pose.unqualified_attribute("fade") {
        None => Ok(0.5),
        Some(token) => clock(pose, token)?
            .to_f64()
            .ok_or_else(|| "the fade is out of range".into()),
    }
}

/// The pose that names `group`, with the index of the part it belongs to.
fn pose_of<'a, 'i>(group: Node<'a, 'i>) -> Option<(Node<'a, 'i>, usize)> {
    let id = group.unqualified_attribute("id")?;
    group.document().descendants().find_map(|n| {
        if !is(n, "pose") {
            return None;
        }
        parts(n)
            .iter()
            .position(|part| part.contains(&id))
            .map(|index| (n, index))
    })
}

/// Whether a pose names the group, so its opacity follows the pose and it composites.
pub fn posed(group: Node) -> bool {
    is(group, "group") && pose_of(group).is_some()
}

/// Document checks of one `pose`, in the order of the chapter's report table.
pub(super) fn check<'a, 'i>(pose: Node<'a, 'i>) -> std::result::Result<(), Refusal<'a, 'i>> {
    let fail = |message: String| Err((pose, message));
    if pose.ancestors().skip(1).any(|n| is(n, "plane")) {
        return fail("a pose cannot be inside a <plane>".into());
    }
    if !pose.parent_element().is_some_and(|p| is(p, "group")) {
        return fail("a pose is a direct child of a <group>".into());
    }
    if let Some(child) = pose.children().find(Node::is_element) {
        return Err((child, "a pose has no children".into()));
    }
    if character_data(pose) {
        return fail("unexpected character data".into());
    }
    let Some(id) = pose.unqualified_attribute("morph") else {
        return fail("missing required attribute morph".into());
    };
    let morph = walk(pose.parent_element().unwrap(), id, "pose").map_err(|m| (pose, m))?;
    if source(morph).is_some() {
        return fail(format!(
            "morph \"{id}\" is driven or combined; a pose reads a keyed weight"
        ));
    }
    if super::physics::writer(morph).is_some() {
        return fail(format!(
            "morph \"{id}\" is written by a spring; a pose reads a keyed weight"
        ));
    }
    if !pose.has_unqualified_attribute("parts") {
        return fail("missing required attribute parts".into());
    }
    let parts = parts(pose);
    if parts.len() < 2 {
        return fail("a pose names at least two parts".into());
    }
    let mut seen: Vec<&str> = Vec::new();
    for name in parts.iter().flatten() {
        if name.is_empty() {
            return fail("a part is one or more group IDs joined by commas".into());
        }
        if seen.contains(name) {
            return fail(format!("group \"{name}\" is listed twice"));
        }
        seen.push(name);
        let Some(group) = declaration(pose, name) else {
            return fail(format!("no group has id \"{name}\""));
        };
        if !is(group, "group") {
            return fail(format!(
                "\"{name}\" names a <{}>, not a <group>",
                tag(group)
            ));
        }
        if timeline(group) != timeline(pose) {
            return fail(format!(
                "group \"{name}\" is declared at {}, across a sequence boundary",
                position(group)
            ));
        }
        if let Some(earlier) = pose
            .document()
            .descendants()
            .take_while(|n| *n != pose)
            .find(|n| is(*n, "pose") && self::parts(*n).iter().flatten().any(|g| g == name))
        {
            return fail(format!(
                "group \"{name}\" is already in the pose at {}",
                position(earlier)
            ));
        }
    }
    fade(pose).map_err(|m| (pose, m))?;
    Ok(())
}

/// The selected part: the weight rounded half up, within the parts.
fn select(weight: f64, parts: usize) -> usize {
    (weight + 0.5).floor().clamp(0.0, (parts - 1) as f64) as usize
}

/// One step of Live2D's pose fade: the shown part rises by `rise`, then each other part is
/// held at or under the cap the shown part's new opacity gives.
fn advance(previous: &[f64], shown: usize, rise: f64) -> Vec<f64> {
    let n = (previous[shown] + rise).min(1.0);
    let mut cap = 1.0 - n;
    if n * (1.0 - n) > BACK_OPACITY {
        cap = 1.0 - BACK_OPACITY / (1.0 - n);
    }
    let cap = cap.clamp(0.0, 1.0);
    previous
        .iter()
        .enumerate()
        .map(|(i, &o)| if i == shown { n } else { o.min(cap) })
        .collect()
}

/// The opacities at the start: the selected part shown, the others hidden.
fn settled(shown: usize, parts: usize) -> Vec<f64> {
    (0..parts)
        .map(|i| f64::from(u8::from(i == shown)))
        .collect()
}

impl Sample {
    /// The selected part at this sample.
    fn selected(&self, pose: Node, parts: usize) -> Result<usize> {
        let id = pose.unqualified_attribute("morph").unwrap_or("");
        let morph = walk(pose.parent_element().unwrap(), id, "pose").map_err(|e| at(pose, e))?;
        Ok(select(self.weight(morph)?, parts))
    }

    /// The opacities of every part of `pose` at step `k`, from the run started at step 0.
    fn pose_step(&self, pose: Node, k: i64) -> Result<Vec<f64>> {
        let count = parts(pose).len();
        let rise = match fade(pose).map_err(|e| at(pose, e))? {
            f if f > 0.0 => 1.0 / (f * STEPS as f64),
            _ => 1.0,
        };
        let k = k.max(0);
        loop {
            let (len, last) = {
                let runs = self.springs.poses.borrow();
                match runs.get(&pose.id()) {
                    Some(run) if run.len() as i64 > k => return Ok(run[k as usize].clone()),
                    Some(run) => (run.len() as i64, run.last().cloned()),
                    None => (0, None),
                }
            };
            let step = self.at_step(len);
            let shown = step.selected(pose, count)?;
            let state = match last {
                None => settled(shown, count),
                Some(previous) => advance(&previous, shown, rise),
            };
            self.springs
                .poses
                .borrow_mut()
                .entry(pose.id())
                .or_default()
                .push(state);
        }
    }

    /// The factor a pose gives `group`'s opacity at this sample: 1 for a group in no pose.
    pub fn pose_opacity(&self, group: Node) -> Result<f64> {
        let Some((pose, index)) = pose_of(group) else {
            return Ok(1.0);
        };
        let count = parts(pose).len();
        let Some(t) = &self.time else {
            // Base shows the part its authored weight selects.
            return Ok(f64::from(u8::from(self.selected(pose, count)? == index)));
        };
        let steps = t * Time::from_integer(BigInt::from(STEPS));
        let k = steps.floor();
        let f = (&steps - &k).to_f64().unwrap_or(0.0);
        let k = k
            .to_integer()
            .to_i64()
            .ok_or_else(|| at(pose, "the instant is out of range"))?;
        let now = self.pose_step(pose, k)?[index];
        if f == 0.0 || k < 0 {
            return Ok(now);
        }
        let next = self.pose_step(pose, k + 1)?[index];
        Ok((1.0 - f) * now + f * next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shown_part_rises_and_the_others_keep_the_background_covered() {
        // Halfway, the outgoing part is held at 1 - 0.15 / 0.5 = 0.7, not 0.5.
        let state = advance(&[1.0, 0.49], 1, 0.01);
        assert!((state[1] - 0.5).abs() < 1e-12);
        assert!((state[0] - 0.7).abs() < 1e-12);
        // Near the ends the cap is 1 - n.
        let state = advance(&[1.0, 0.0], 1, 0.1);
        assert!((state[0] - 0.9).abs() < 1e-12);
        let state = advance(&[0.3, 0.85], 1, 0.05);
        assert!((state[0] - 0.1).abs() < 1e-12);
        // A part never rises under the cap.
        let state = advance(&[0.2, 0.5, 0.0], 1, 0.0);
        assert_eq!(state, [0.2, 0.5, 0.0]);
    }

    #[test]
    fn weights_round_half_up_into_the_parts() {
        assert_eq!(select(-3.0, 3), 0);
        assert_eq!(select(0.49, 3), 0);
        assert_eq!(select(0.5, 3), 1);
        assert_eq!(select(1.6, 3), 2);
        assert_eq!(select(7.0, 3), 2);
    }
}
