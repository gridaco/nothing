//! Correctives: a `drive` or `combine` inside a morph gives the morph's weight.
//! [Correctives](../../../../spec/correctives.md)
//!
//! The document is checked once, with the other shape-key checks. At a sample, a driven or
//! combined weight resolves after every weight it reads, in dependency order rather than
//! document order. A drive reads world angles after the keys: a driven or combined morph never
//! moves a group that a drive reads, so the angles it reads are final. The resolved weight then
//! blends the morph's targets like any other weight, before skinning.
use super::morph::{INSTANT, Refusal, character_data, is, position, refusal, tag, walk};
use super::{Result, Sample, at};
use crate::skin::{locator, number, on_timeline, timeline};
use crate::xml::UnqualifiedAttributes;
use kurbo::Affine;
use roxmltree::{Node, NodeId};
use std::collections::{HashMap, HashSet};

/// Below −180 + this, a wrapped angle reads 180, so rounding cannot move a pose across the seam.
const SEAM: f64 = 1e-9;

const CONTOUR: &[(&str, &str)] = &[
    ("path", "d"),
    ("polyline", "points"),
    ("polygon", "points"),
    ("mesh", "points"),
    ("warp", "points"),
    ("line", "x1"),
    ("line", "y1"),
    ("line", "x2"),
    ("line", "y2"),
    ("rect", "width"),
    ("rect", "height"),
    ("rect", "corner-radius"),
    ("rect", "corner-top-left-radius"),
    ("rect", "corner-top-right-radius"),
    ("rect", "corner-bottom-right-radius"),
    ("rect", "corner-bottom-left-radius"),
    ("circle", "r"),
    ("ellipse", "rx"),
    ("ellipse", "ry"),
];
const PLACEMENT: &[&str] = &["anchor-u", "anchor-v", "offset-x", "offset-y"];
const TRANSFORM: &[&str] = &[
    "translate-x",
    "translate-y",
    "pivot-x",
    "pivot-y",
    "scale-x",
    "scale-y",
    "skew-x",
    "rotate",
];

/// Whether `node` is a `drive` or a `combine`.
pub(super) fn is_source(node: Node) -> bool {
    is(node, "drive") || is(node, "combine")
}

/// The drive or combine that gives a morph's weight. A keyed morph has none.
pub(super) fn source<'a, 'i>(morph: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
    morph.children().find(|n| is_source(*n))
}

/// Map any angle into (−180, 180]. A value just above −180 after wrapping reads 180.
pub(super) fn wrap(x: f64) -> f64 {
    let a = x - 360.0 * ((x - 180.0) / 360.0).ceil();
    if a < -180.0 + SEAM { 180.0 } else { a }
}

/// A piecewise-linear curve through (`inputs`, `outputs`), clamped at both ends.
pub(super) fn curve(inputs: &[f64], outputs: &[f64], x: f64) -> f64 {
    let last = inputs.len() - 1;
    if x <= inputs[0] {
        return outputs[0];
    }
    if x >= inputs[last] {
        return outputs[last];
    }
    let i = inputs.partition_point(|v| *v <= x) - 1;
    let u = (x - inputs[i]) / (inputs[i + 1] - inputs[i]);
    outputs[i] + (outputs[i + 1] - outputs[i]) * u
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// A list of curve values separated by whitespace.
fn list(name: &str, raw: &str) -> std::result::Result<Vec<(f64, String)>, String> {
    raw.split_ascii_whitespace()
        .map(|token| {
            number(token).map(|v| (v, token.to_owned())).ok_or_else(|| {
                format!("invalid {name} \"{token}\"; a curve value is a finite number")
            })
        })
        .collect()
}

/// The group, camera or morph that declares `id`. Groups, cameras and morphs share one ID space.
pub(super) fn declaration<'a, 'i>(doc: Node<'a, 'i>, id: &str) -> Option<Node<'a, 'i>> {
    doc.document().descendants().find(|n| {
        (is(*n, "group") || is(*n, "camera") || is(*n, "morph"))
            && n.unqualified_attribute("id") == Some(id)
    })
}

/// The group a drive's `from` or `to` names, under the conditions of a bone.
fn read_group<'a, 'i>(drive: Node<'a, 'i>, id: &str) -> std::result::Result<Node<'a, 'i>, String> {
    named_group(drive, id, "a drive")
}

/// The group that `reader`, a drive or an ik, names by `id`, under the conditions of a bone.
pub(super) fn named_group<'a, 'i>(
    reader: Node<'a, 'i>,
    id: &str,
    who: &str,
) -> std::result::Result<Node<'a, 'i>, String> {
    let Some(group) = declaration(reader, id) else {
        return Err(format!("no group has id \"{id}\""));
    };
    if !is(group, "group") {
        return Err(format!("\"{id}\" names a <{}>, not a <group>", tag(group)));
    }
    let declared = position(group);
    if timeline(group) != reader_timeline(reader) {
        return Err(format!(
            "group \"{id}\" is declared at {declared}, across a sequence boundary"
        ));
    }
    if group.ancestors().skip(1).any(|n| is(n, "shape")) {
        return Err(format!(
            "group \"{id}\" is declared at {declared} inside a <shape>; {who} reads group transforms only"
        ));
    }
    if let Some(carrier) = locator(group) {
        return Err(format!(
            "group \"{id}\" is placed by a locator at {}",
            position(carrier)
        ));
    }
    Ok(group)
}

/// The timeline of a drive, an ik or a spring. An ik or a spring directly inside an inline
/// sequence is on the sequence's content timeline, as its bones are.
pub(super) fn reader_timeline(reader: Node) -> Option<NodeId> {
    match reader.parent_element() {
        Some(parent) if (is(reader, "ik") || is(reader, "spring")) && is(parent, "sequence") => {
            Some(parent.id())
        }
        _ => timeline(reader),
    }
}

/// The group that declares the morph holding `source`, where its walks start.
fn declaring_group<'a, 'i>(source: Node<'a, 'i>) -> Node<'a, 'i> {
    source
        .parent_element()
        .and_then(|morph| morph.parent_element())
        .expect("a checked source sits in a morph in a group")
}

/// The morphs a drive or combine reads, in source order. References that do not resolve
/// are left out; their own checks report them.
fn reads<'a, 'i>(source: Node<'a, 'i>) -> Vec<Node<'a, 'i>> {
    let ids: Vec<&str> = if is(source, "drive") {
        source.unqualified_attribute("morph").into_iter().collect()
    } else {
        source
            .unqualified_attribute("morphs")
            .unwrap_or("")
            .split_ascii_whitespace()
            .collect()
    };
    let start = declaring_group(source);
    ids.into_iter()
        .filter_map(|id| walk(start, id, tag(source)).ok())
        .collect()
}

/// Checks of one `drive` or `combine`, in the order of the chapter's report table.
pub(super) fn check<'a, 'i>(node: Node<'a, 'i>) -> std::result::Result<(), Refusal<'a, 'i>> {
    let kind = tag(node);
    let fail = |message: String| Err((node, message));
    if !node.parent_element().is_some_and(|p| is(p, "morph")) {
        return fail(format!("a {kind} is a direct child of a <morph>"));
    }
    if let Some(child) = node.children().find(Node::is_element) {
        return Err((child, format!("a {kind} has no children")));
    }
    if character_data(node) {
        return fail("unexpected character data".into());
    }
    if kind == "drive" {
        check_drive(node).or_else(fail)?;
    } else {
        check_combine(node).or_else(fail)?;
    }
    if let Some(cycle) = cycle(node.parent_element().unwrap()) {
        let names: Vec<&str> = cycle
            .iter()
            .map(|m| m.unqualified_attribute("id").unwrap_or(""))
            .collect();
        return fail(format!(
            "weights depend on each other in a cycle ({})",
            names.join(", ")
        ));
    }
    Ok(())
}

fn check_drive(drive: Node) -> std::result::Result<(), String> {
    let has = |name| drive.has_unqualified_attribute(name);
    let by_angle = has("from") && has("to") && has("angle") && !has("morph") && !has("weight-at");
    let by_weight = has("morph") && has("weight-at") && !has("from") && !has("to") && !has("angle");
    if !(by_angle || by_weight) {
        return Err("a drive reads from and to with angle, or morph with weight-at".into());
    }
    let Some(weight) = drive.unqualified_attribute("weight") else {
        return Err("missing required attribute weight".into());
    };
    let input = if by_angle { "angle" } else { "weight-at" };
    let inputs = list(input, drive.unqualified_attribute(input).unwrap())?;
    let outputs = list("weight", weight)?;
    if inputs.len() != outputs.len() || inputs.len() < 2 {
        return Err(format!(
            "{input} has {} and weight {}; they pair up, at least 2",
            plural(inputs.len(), "value"),
            outputs.len()
        ));
    }
    if !inputs.windows(2).all(|w| w[0].0 < w[1].0) {
        return Err(format!("{input} must strictly increase"));
    }
    if by_angle {
        if let Some((_, token)) = inputs.iter().find(|(v, _)| !(-180.0..=180.0).contains(v)) {
            return Err(format!("angle {token} is outside [-180, 180]"));
        }
        for name in ["from", "to"] {
            read_group(drive, drive.unqualified_attribute(name).unwrap())?;
        }
    } else {
        walk(
            declaring_group(drive),
            drive.unqualified_attribute("morph").unwrap(),
            "drive",
        )?;
    }
    Ok(())
}

fn check_combine(combine: Node) -> std::result::Result<(), String> {
    let Some(morphs) = combine.unqualified_attribute("morphs") else {
        return Err("missing required attribute morphs".into());
    };
    let ids: Vec<&str> = morphs.split_ascii_whitespace().collect();
    if ids.len() < 2 {
        return Err("a combine names at least two morphs".into());
    }
    if !matches!(combine.unqualified_attribute("by"), Some("product" | "min")) {
        return Err("by must be product or min".into());
    }
    for id in ids {
        walk(declaring_group(combine), id, "combine")?;
    }
    Ok(())
}

/// A cycle of weight references through `morph`, starting with it, in reading order.
fn cycle<'a, 'i>(morph: Node<'a, 'i>) -> Option<Vec<Node<'a, 'i>>> {
    fn search<'a, 'i>(
        node: Node<'a, 'i>,
        goal: Node<'a, 'i>,
        path: &mut Vec<Node<'a, 'i>>,
        seen: &mut HashSet<NodeId>,
    ) -> bool {
        let Some(source) = source(node) else {
            return false;
        };
        for next in reads(source) {
            if next == goal {
                return true;
            }
            if seen.insert(next.id()) {
                path.push(next);
                if search(next, goal, path, seen) {
                    return true;
                }
                path.pop();
            }
        }
        false
    }
    let mut path = vec![morph];
    search(morph, morph, &mut path, &mut HashSet::new()).then_some(path)
}

/// Every drive of the document that reads a group, in document order, with the IDs it reads.
fn drives<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    node.document()
        .descendants()
        .filter(|n| is(*n, "drive") && n.parent_element().is_some_and(|p| is(p, "morph")))
}

/// The first drive in document order whose `from` or `to` names `group`.
fn first_reader<'a, 'i>(group: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
    let id = group.unqualified_attribute("id")?;
    drives(group).find(|d| {
        d.unqualified_attribute("from") == Some(id) || d.unqualified_attribute("to") == Some(id)
    })
}

/// The first drive, ik or spring in document order that reads `group`: a drive by its `from`
/// or `to`, an ik by its `bones` or `target`, a spring by its `bones`.
fn first_rig_reader<'a, 'i>(group: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
    let id = group.unqualified_attribute("id")?;
    let names = |n: &Node| {
        n.unqualified_attribute("bones")
            .is_some_and(|b| b.split_ascii_whitespace().any(|t| t == id))
    };
    group.document().descendants().find(|n| {
        (is(*n, "drive")
            && n.parent_element().is_some_and(|p| is(p, "morph"))
            && (n.unqualified_attribute("from") == Some(id)
                || n.unqualified_attribute("to") == Some(id)))
            || (is(*n, "ik") && (n.unqualified_attribute("target") == Some(id) || names(n)))
            || (is(*n, "spring") && names(n))
    })
}

/// A driven or combined morph may set geometry, opacity, order and the
/// transform of a helper group, which is neither read by a drive, an ik or a spring nor
/// encloses a group one reads.
pub(super) fn check_target(owner: Node, name: &str) -> std::result::Result<(), String> {
    let kind = tag(owner);
    let contour = CONTOUR.contains(&(kind, name))
        || (matches!(kind, "rect" | "circle" | "ellipse") && PLACEMENT.contains(&name));
    // Draw order is read by painting alone, so a corrective may set it too.
    if contour || name == "opacity" || name == "order" {
        return Ok(());
    }
    if !(kind == "group" && TRANSFORM.contains(&name)) {
        return Err(format!(
            "cannot set {name} on <{kind}>: a driven or combined morph sets contour geometry, mesh or warp points, opacity, order or a helper group's transform"
        ));
    }
    let helper = "a driven or combined morph moves only helper groups";
    if let Some(reader) = first_rig_reader(owner) {
        return Err(format!(
            "cannot set {name} on <group>: group \"{}\" is read by the <{}> at {}; {helper}",
            owner.unqualified_attribute("id").unwrap_or(""),
            tag(reader),
            position(reader)
        ));
    }
    for group in owner.descendants().filter(|n| is(*n, "group")) {
        if let Some(reader) = first_rig_reader(group)
            && on_timeline(group).any(|n| n == owner)
        {
            return Err(format!(
                "cannot set {name} on <group>: it encloses group \"{}\", which the <{}> at {} reads; {helper}",
                group.unqualified_attribute("id").unwrap_or(""),
                tag(reader),
                position(reader)
            ));
        }
    }
    Ok(())
}

/// Driven and combined morphs that `morph`'s weight depends on, itself last, each after the
/// weights it reads. Keyed morphs are read from their tracks and need no place in the order.
fn dependency_order<'a, 'i>(morph: Node<'a, 'i>) -> Vec<Node<'a, 'i>> {
    fn visit<'a, 'i>(
        morph: Node<'a, 'i>,
        order: &mut Vec<Node<'a, 'i>>,
        seen: &mut HashSet<NodeId>,
    ) {
        let Some(source) = source(morph) else { return };
        if !seen.insert(morph.id()) {
            return;
        }
        for next in reads(source) {
            visit(next, order, seen);
        }
        order.push(morph);
    }
    let mut order = Vec::new();
    visit(morph, &mut order, &mut HashSet::new());
    order
}

/// The curve of a checked drive.
fn drive_curve(drive: Node) -> Result<(Vec<f64>, Vec<f64>)> {
    let input = if drive.has_unqualified_attribute("angle") {
        "angle"
    } else {
        "weight-at"
    };
    let numbers = |name| -> Result<Vec<f64>> {
        Ok(list(name, drive.unqualified_attribute(name).unwrap_or(""))
            .map_err(|e| at(drive, e))?
            .into_iter()
            .map(|(v, _)| v)
            .collect())
    };
    Ok((numbers(input)?, numbers("weight")?))
}

impl Sample {
    /// A morph's weight at this sample. A keyed weight is sampled from its tracks. A driven or
    /// combined weight resolves after every driven or combined weight it reads.
    pub(super) fn weight(&self, morph: Node) -> Result<f64> {
        self.memoize(morph, |v| &mut v.weights, || self.resolve_weight(morph))
    }

    fn resolve_weight(&self, morph: Node) -> Result<f64> {
        if source(morph).is_none() {
            return self.keyed_weight(morph);
        }
        let mut resolved = HashMap::new();
        for m in dependency_order(morph) {
            let w = self.resolve(m, &resolved)?;
            resolved.insert(m.id(), w);
        }
        Ok(resolved[&morph.id()])
    }

    /// The weight of a morph that a drive or combine reads.
    fn read(&self, morph: Node, resolved: &HashMap<NodeId, f64>) -> Result<f64> {
        if source(morph).is_none() {
            return self.keyed_weight(morph);
        }
        resolved
            .get(&morph.id())
            .copied()
            .ok_or_else(|| at(morph, "a weight was read before it resolved"))
    }

    fn resolve(&self, morph: Node, resolved: &HashMap<NodeId, f64>) -> Result<f64> {
        let source = source(morph).expect("a driven or combined morph");
        let mut weights = Vec::new();
        for m in reads(source) {
            weights.push(self.read(m, resolved)?);
        }
        if is(source, "combine") {
            return Ok(if source.unqualified_attribute("by") == Some("min") {
                weights.into_iter().fold(f64::INFINITY, f64::min)
            } else {
                weights.into_iter().product()
            });
        }
        let input = match weights.first() {
            Some(&w) => w,
            None => {
                let from = self.world_angle(source, "from")?;
                let to = self.world_angle(source, "to")?;
                wrap(to - from)
            }
        };
        let (inputs, outputs) = drive_curve(source)?;
        Ok(curve(&inputs, &outputs, input))
    }

    /// The direction, in degrees, of the local x axis of the group a drive's `from` or `to`
    /// names, in its timeline's root: atan2 of M · (1, 0), with M the linear parts R · K · S of
    /// the group's local map and each ancestor's out to the root.
    fn world_angle(&self, drive: Node, name: &str) -> Result<f64> {
        let id = drive.unqualified_attribute(name).unwrap_or("");
        let group = read_group(drive, id).map_err(|e| at(drive, e))?;
        let mut m = Affine::IDENTITY;
        for node in on_timeline(group).filter(|n| matches!(tag(*n), "shape" | "group" | "sequence"))
        {
            let scalar = |name, base| self.scalar(node, name, Some(base));
            let (sx, sy) = (scalar("scale-x", 1.0)?, scalar("scale-y", 1.0)?);
            if sx == 0.0 || sy == 0.0 {
                let first = first_reader(group).unwrap_or(drive);
                return Err(refusal(
                    first,
                    &format!(
                        "group \"{id}\" has no world angle at {INSTANT}: its world map is singular"
                    ),
                ));
            }
            let local = Affine::rotate(scalar("rotate", 0.0)?.to_radians())
                * Affine::skew(scalar("skew-x", 0.0)?.to_radians().tan(), 0.0)
                * Affine::scale_non_uniform(sx, sy);
            m = local * m;
        }
        let [x, y, ..] = m.as_coeffs();
        Ok(y.atan2(x).to_degrees())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::{frame_time, rate};
    use roxmltree::Document;

    fn at_frame(frame: &str) -> Sample {
        Sample {
            time: Some(frame_time(frame, &rate("24").unwrap()).unwrap()),
            rate: Some(rate("24").unwrap()),
            ..Sample::base(None)
        }
    }

    fn morph<'a, 'i>(doc: &'a Document<'i>, id: &str) -> Node<'a, 'i> {
        doc.descendants()
            .find(|n| n.has_tag_name("morph") && n.unqualified_attribute("id") == Some(id))
            .unwrap()
    }

    #[test]
    fn angles_wrap_into_the_half_open_turn_with_a_tolerance_at_the_seam() {
        for (x, want) in [
            (0.0, 0.0),
            (405.0, 45.0),
            (180.0, 180.0),
            (-180.0, 180.0),
            (190.0, -170.0),
            (-190.0, 170.0),
            (540.0, 180.0),
            (-540.0, 180.0),
        ] {
            assert!((wrap(x) - want).abs() < 1e-12, "{x}: {}", wrap(x));
        }
        // Rounding of a difference that is exactly −180 cannot move it across the seam.
        assert_eq!(wrap(-180.0 + 1e-12), 180.0);
        assert_eq!(wrap(-180.0 - 1e-12), 180.0 - 1e-12);
        assert!(wrap(-180.0 + 1e-6) < -179.0);
    }

    #[test]
    fn curves_are_linear_between_points_and_clamp_at_both_ends() {
        let (x, y) = ([0.0, 0.5, 1.0], [0.0, 0.2, 1.0]);
        for (input, want) in [
            (-0.5, 0.0),
            (0.25, 0.1),
            (0.5, 0.2),
            (0.75, 0.6),
            (1.5, 1.0),
        ] {
            assert!((curve(&x, &y, input) - want).abs() < 1e-12, "{input}");
        }
        assert_eq!(curve(&[-180.0, 180.0], &[2.0, -1.0], 400.0), -1.0);
    }

    #[test]
    fn weights_resolve_after_what_they_read_not_in_document_order() {
        let doc = Document::parse(
            r#"<scene><group><morph id="k" weight="0.5"/>
              <morph id="both"><combine morphs="half k" by="product"/></morph>
              <morph id="late"><drive morph="both" weight-at="0 0.5" weight="0 1"/></morph>
              <morph id="half"><drive morph="k" weight-at="0 1" weight="0 0.5"/></morph>
              <morph id="low"><combine morphs="half k" by="min"/></morph>
            </group></scene>"#,
        )
        .unwrap();
        let order: Vec<_> = dependency_order(morph(&doc, "late"))
            .iter()
            .map(|m| m.unqualified_attribute("id").unwrap())
            .collect();
        assert_eq!(order, ["half", "both", "late"]);
        let sample = at_frame("0");
        // half = .25, both = .125, late = .25, low = .25.
        for (id, want) in [
            ("half", 0.25),
            ("both", 0.125),
            ("late", 0.25),
            ("low", 0.25),
        ] {
            assert_eq!(sample.weight(morph(&doc, id)).unwrap(), want, "{id}");
        }
    }

    #[test]
    fn cycles_start_at_the_morph_that_holds_the_element() {
        let doc = Document::parse(
            r#"<scene><group><morph id="k" weight="1"/>
              <morph id="a"><drive morph="b" weight-at="0 1" weight="0 1"/></morph>
              <morph id="b"><combine morphs="k c" by="min"/></morph>
              <morph id="c"><drive morph="a" weight-at="0 1" weight="0 1"/></morph>
              <morph id="sq"><combine morphs="sq k" by="product"/></morph>
              <morph id="free"><combine morphs="k k" by="product"/></morph>
            </group></scene>"#,
        )
        .unwrap();
        let ids = |id| {
            cycle(morph(&doc, id)).map(|c| {
                c.iter()
                    .map(|m| m.unqualified_attribute("id").unwrap().to_owned())
                    .collect::<Vec<_>>()
            })
        };
        assert_eq!(ids("a").unwrap(), ["a", "b", "c"]);
        assert_eq!(ids("b").unwrap(), ["b", "c", "a"]);
        assert_eq!(ids("sq").unwrap(), ["sq"]);
        assert_eq!(ids("free"), None);
        let drive = doc.descendants().find(|n| n.has_tag_name("drive")).unwrap();
        assert_eq!(
            check(drive).unwrap_err().1,
            "weights depend on each other in a cycle (a, b, c)"
        );
    }

    #[test]
    fn world_angles_follow_the_x_axis_through_scale_and_skew() {
        let doc = Document::parse(
            r#"<scene><group id="o"/>
              <group scale-x="2"><group id="a" rotate="45"/></group>
              <group skew-x="45"><group id="d" rotate="90"/></group>
              <group id="c" scale-x="-1" rotate="30"/>
              <group id="z" scale-y="0"/>
              <group><morph id="m"><drive from="o" to="a" angle="-180 180" weight="0 1"/></morph>
                <morph id="n"><drive from="o" to="d" angle="-180 180" weight="0 1"/></morph>
                <morph id="p"><drive from="o" to="c" angle="-180 180" weight="0 1"/></morph>
                <morph id="q"><drive from="o" to="z" angle="-180 180" weight="0 1"/></morph>
              </group></scene>"#,
        )
        .unwrap();
        let sample = at_frame("0");
        let angle = |id| {
            let drive = source(morph(&doc, id)).unwrap();
            sample.world_angle(drive, "to")
        };
        assert!((angle("m").unwrap() - 0.5f64.atan().to_degrees()).abs() < 1e-9);
        assert!((angle("n").unwrap() - 45.0).abs() < 1e-9);
        assert!((wrap(angle("p").unwrap()) + 150.0).abs() < 1e-9);
        assert!(
            angle("q")
                .unwrap_err()
                .ends_with("group \"z\" has no world angle at \u{2}: its world map is singular")
        );
    }
}
