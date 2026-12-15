//! Shape keys: morph declarations, morph-target checks and the blend of each targeted property.
//!
//! A target and the morph it names share one timeline, so a weight is sampled with the same
//! clock as the property it drives. Offsets of several morphs add, then the range rule applies.
use super::{Result, Sample, at, corrective, finite, geometry::points};
use crate::has_property;
use crate::path_data::{Command, PathData};
use crate::xml::UnqualifiedAttributes;
use roxmltree::Node;

/// Starts a sample refusal that is already located at a target, as `L:C: <morph-target>: …`.
/// The renderer prefixes the source path and replaces [`INSTANT`] with the requested instant.
pub(crate) const LOCATED: char = '\u{1}';
pub(crate) const INSTANT: &str = "\u{2}";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Scalar,
    Points,
    Path,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Base {
    Default,
    Authored,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Range {
    Free,
    Clamp(f64, f64),
    Open(f64, f64),
    Contour,
}

impl Range {
    fn describe(self) -> String {
        match self {
            Self::Clamp(lo, hi) if hi.is_finite() => format!("within [{lo}, {hi}]"),
            Self::Clamp(lo, _) => format!("at least {lo}"),
            Self::Open(lo, hi) if hi.is_finite() => format!("strictly between {lo} and {hi}"),
            Self::Open(lo, _) => format!("greater than {lo}"),
            Self::Free | Self::Contour => String::new(),
        }
    }

    fn contains(self, v: f64) -> bool {
        match self {
            Self::Clamp(lo, hi) => (lo..=hi).contains(&v),
            Self::Open(lo, hi) => v > lo && v < hi,
            Self::Free | Self::Contour => true,
        }
    }
}

const OWNERS: &[&str] = &[
    "shape",
    "group",
    "sequence",
    "rect",
    "circle",
    "ellipse",
    "line",
    "polyline",
    "polygon",
    "path",
    "stroke",
    "trim",
    "gradient",
    "stop",
    "blur",
    "drop-shadow",
    "inner-shadow",
    "box-shadow",
    "text",
    "span",
    "mesh",
    "warp",
];

const COLORS: &[&str] = &["color", "stop-color"];
const HELD: &[&str] = &[
    "orient",
    "blend-mode",
    "fill-rule",
    "stroke-align",
    "stroke-linecap",
    "stroke-linejoin",
    "type",
    "gradientUnits",
    "inset",
    "font-family",
    "font-weight",
    "text-anchor",
    "direction",
    "value",
];

/// The type model's 109 pairs of owner and property that a target may set.
fn settable(owner: &str, name: &str) -> Option<(Kind, Base, Range)> {
    use {Base::*, Kind::*, Range::*};
    const AT_LEAST_0: Range = Clamp(0.0, f64::INFINITY);
    const POSITIVE: Range = Open(0.0, f64::INFINITY);
    let drawable = matches!(owner, "shape" | "group" | "sequence");
    let boxed = matches!(owner, "rect" | "circle" | "ellipse");
    let shadow = matches!(owner, "drop-shadow" | "inner-shadow" | "box-shadow");
    Some(match (owner, name) {
        (_, "translate-x" | "translate-y" | "pivot-x" | "pivot-y" | "rotate") if drawable => {
            (Scalar, Default, Free)
        }
        (_, "scale-x" | "scale-y") if drawable => (Scalar, Default, Free),
        (_, "skew-x") if drawable => (Scalar, Default, Open(-90.0, 90.0)),
        (_, "opacity") if drawable => (Scalar, Default, Clamp(0.0, 1.0)),
        (_, "order") if drawable || owner == "mesh" => (Scalar, Default, Free),
        (_, "u" | "v") if drawable => (Scalar, Authored, Free),
        (_, "along" | "vertex") if drawable => (Scalar, Authored, Contour),
        ("sequence", "gain") => (Scalar, Default, AT_LEAST_0),
        ("rect", "width" | "height") => (Scalar, Authored, AT_LEAST_0),
        ("rect", "corner-radius") => (Scalar, Default, AT_LEAST_0),
        (
            "rect",
            "corner-top-left-radius"
            | "corner-top-right-radius"
            | "corner-bottom-right-radius"
            | "corner-bottom-left-radius",
        ) => (Scalar, Authored, AT_LEAST_0),
        (_, "anchor-u" | "anchor-v" | "offset-x" | "offset-y") if boxed => (Scalar, Default, Free),
        ("circle", "r") | ("ellipse", "rx" | "ry") => (Scalar, Authored, AT_LEAST_0),
        ("line", "x1" | "y1" | "x2" | "y2") => (Scalar, Authored, Free),
        ("polyline" | "polygon" | "mesh" | "warp", "points") => (Points, Authored, Free),
        ("mesh", "opacity") => (Scalar, Default, Clamp(0.0, 1.0)),
        ("mesh", "x" | "y") => (Scalar, Default, Free),
        ("path", "d") => (Path, Authored, Free),
        ("stroke", "stroke-width") => (Scalar, Authored, AT_LEAST_0),
        ("stroke", "stroke-miterlimit") => (Scalar, Default, Free),
        ("trim", "start" | "end") => (Scalar, Authored, Contour),
        ("gradient", "cx" | "cy" | "x1" | "y1" | "x2" | "y2") => (Scalar, Authored, Free),
        ("gradient", "r" | "rx" | "ry") => (Scalar, Authored, POSITIVE),
        ("stop", "offset") => (Scalar, Authored, Clamp(0.0, 1.0)),
        ("blur", "sigma") => (Scalar, Default, AT_LEAST_0),
        (_, "sigma") if shadow => (Scalar, Default, AT_LEAST_0),
        (_, "dx" | "dy") if shadow => (Scalar, Default, Free),
        ("box-shadow", "spread") => (Scalar, Default, Free),
        ("text", "x" | "y") => (Scalar, Default, Free),
        ("text" | "span", "font-size") => (Scalar, Authored, POSITIVE),
        ("text", "inline-size" | "line-height") => (Scalar, Authored, POSITIVE),
        _ => return None,
    })
}

pub(super) fn tag<'i>(node: Node<'_, 'i>) -> &'i str {
    node.tag_name().name()
}

pub(super) fn is(node: Node, name: &str) -> bool {
    node.is_element() && node.tag_name().namespace().is_none() && tag(node) == name
}

pub(super) fn position(node: Node) -> String {
    let pos = node.document().text_pos_at(node.range().start);
    format!("{}:{}", pos.row, pos.col)
}

/// A sample refusal located at `node`; see [`LOCATED`].
pub(crate) fn refusal(node: Node, message: &str) -> String {
    format!("{LOCATED}{}: <{}>: {message}", position(node), tag(node))
}

/// The first target in document order that sets `name` on `owner`.
pub fn first_target<'a, 'i>(owner: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    owner
        .children()
        .find(|n| is(*n, "morph-target") && n.has_unqualified_attribute(name))
}

fn weight_at(target: Node) -> Option<f64> {
    match target.unqualified_attribute("at") {
        None => Some(1.0),
        Some(raw) => finite(raw).ok().filter(|v| *v > 0.0 && *v <= 1.0),
    }
}

fn declares<'a, 'i>(group: Node<'a, 'i>, id: &str) -> Option<Node<'a, 'i>> {
    group
        .children()
        .find(|n| is(*n, "morph") && n.unqualified_attribute("id") == Some(id))
}

/// Walk out from a target's owner to the morph it names. The walk stops where the content
/// of an inline sequence begins; a sequence's own targets, mask and filters walk past it.
fn resolve<'a, 'i>(target: Node<'a, 'i>) -> std::result::Result<Node<'a, 'i>, String> {
    let id = target.unqualified_attribute("morph").unwrap_or("");
    let owner = target.parent_element().expect("a target has a parent");
    walk(owner, id, "target")
}

/// Walk out from `start` to the nearest group that declares the morph `id`. `holder` names
/// the element whose reference is reported: a target, a drive or a combine.
pub(super) fn walk<'a, 'i>(
    start: Node<'a, 'i>,
    id: &str,
    holder: &str,
) -> std::result::Result<Node<'a, 'i>, String> {
    let mut from: Option<Node> = None;
    let mut boundary = false;
    for node in start.ancestors().filter(Node::is_element) {
        if is(node, "sequence") && from.is_some_and(crate::drawable) {
            boundary = true;
        }
        if is(node, "group")
            && let Some(morph) = declares(node, id)
        {
            if !boundary {
                return Ok(morph);
            }
            return Err(format!(
                "morph \"{id}\" is declared at {}, outside the sequence that holds this {holder}",
                position(morph)
            ));
        }
        from = Some(node);
    }
    let doc = start.document();
    if let Some(morph) = doc
        .descendants()
        .find(|n| is(*n, "morph") && n.unqualified_attribute("id") == Some(id))
    {
        return Err(format!(
            "morph \"{id}\" is declared at {}, outside this {holder}'s enclosing groups",
            position(morph)
        ));
    }
    // Groups, cameras, meshes and morphs share one ID space.
    if let Some(other) = doc.descendants().find(|n| {
        (is(*n, "camera") || is(*n, "group") || is(*n, "mesh"))
            && n.unqualified_attribute("id") == Some(id)
    }) {
        return Err(format!("\"{id}\" names a <{}>, not a <morph>", tag(other)));
    }
    Err(format!(
        "no enclosing group declares a morph with id \"{id}\""
    ))
}

pub(super) type Refusal<'a, 'i> = (Node<'a, 'i>, String);

fn in_plane(node: Node) -> bool {
    node.ancestors().skip(1).any(|n| is(n, "plane"))
}

pub(super) fn character_data(node: Node) -> bool {
    node.children().any(|c| {
        c.is_text()
            && !c
                .text()
                .unwrap_or("")
                .chars()
                .all(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
    })
}

/// An earlier group, camera, morph or mesh of the document with the same ID. They share one
/// ID space; the skinning check reports a later group.
fn earlier_declaration<'a, 'i>(node: Node<'a, 'i>, id: &str) -> Option<Node<'a, 'i>> {
    node.document()
        .descendants()
        .take_while(|n| *n != node)
        .find(|n| {
            (is(*n, "morph") || is(*n, "camera") || is(*n, "group") || is(*n, "mesh"))
                && n.unqualified_attribute("id") == Some(id)
        })
}

/// Document-level checks of one `morph`, `morph-target`, `drive`, `combine`, `ik`, `spring` or
/// `camera` element.
pub(crate) fn check<'a, 'i>(node: Node<'a, 'i>) -> std::result::Result<(), Refusal<'a, 'i>> {
    if node.tag_name().namespace().is_some() {
        return Ok(());
    }
    match tag(node) {
        "morph" => check_morph(node),
        "morph-target" => check_target(node),
        "drive" | "combine" => corrective::check(node),
        "ik" => super::ik::check(node),
        "spring" => super::spring::check(node),
        "input" => Ok(()), // Checked with its spring.
        "pose" => super::pose::check(node),
        "camera" => {
            // Camera-to-camera duplicates keep the scene's own camera diagnostic.
            if let Some(id) = node.unqualified_attribute("id")
                && let Some(first) = earlier_declaration(node, id).filter(|n| is(*n, "morph"))
            {
                return Err((node, duplicate(id, first)));
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn duplicate(id: &str, first: Node) -> String {
    format!(
        "duplicate id \"{id}\" (first declared at {})",
        position(first)
    )
}

fn check_morph<'a, 'i>(morph: Node<'a, 'i>) -> std::result::Result<(), Refusal<'a, 'i>> {
    let fail = |message: &str| Err((morph, message.to_owned()));
    if in_plane(morph) {
        return fail("a <morph> cannot be inside a <plane>");
    }
    if !morph.parent_element().is_some_and(|p| is(p, "group")) {
        return fail("a morph is a direct child of a <group>");
    }
    let Some(id) = morph.unqualified_attribute("id") else {
        return fail("missing required attribute id");
    };
    if id.is_empty()
        || !id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return fail(
            "id must be nonempty and use only ASCII letters, digits, underscores or hyphens",
        );
    }
    if let Some(first) = earlier_declaration(morph, id) {
        return fail(&duplicate(id, first));
    }
    if let Some(raw) = morph.unqualified_attribute("weight")
        && finite(raw).is_err()
    {
        return fail(&format!(
            "invalid weight \"{raw}\"; a weight is a finite number"
        ));
    }
    for child in morph.children().filter(Node::is_element) {
        if !(is(child, "animate") || corrective::is_source(child)) {
            return Err((
                child,
                "a morph's only children are weight tracks, a <drive> or a <combine>".into(),
            ));
        }
        if corrective::is_source(child) {
            continue;
        }
        if child
            .unqualified_attribute("attributeName")
            .is_some_and(|name| name != "weight")
        {
            return Err((child, "a morph's only keyable property is weight".into()));
        }
    }
    if character_data(morph) {
        return fail("unexpected character data");
    }
    let sources = morph
        .children()
        .filter(|n| corrective::is_source(*n))
        .count();
    if sources > 0
        && (morph.has_unqualified_attribute("weight")
            || morph.children().any(|n| {
                is(n, "animate") && n.unqualified_attribute("attributeName") == Some("weight")
            }))
    {
        return fail("a driven or combined morph takes no weight attribute or weight track");
    }
    if sources > 1 {
        return fail("a morph has at most one <drive> or <combine>");
    }
    super::parameter::check(morph).map_err(|message| (morph, message))?;
    // A weight track follows the animation chapter. Report a bad track on its animation.
    let rate = morph
        .document()
        .root_element()
        .unqualified_attribute("frame-rate")
        .and_then(|r| super::rate(r).ok());
    if rate.is_none() {
        return Ok(()); // The scene reports its missing or invalid clock.
    }
    let base = Sample::base(rate);
    if let Err(error) = base.scalar(morph, "weight", Some(0.0)) {
        let spot = error.split_once(' ').map_or("", |(spot, _)| spot);
        let track = morph
            .descendants()
            .find(|n| n.is_element() && position(*n) == spot)
            .and_then(|n| n.ancestors().find(|a| is(*a, "animate")))
            .unwrap_or(morph);
        return Err((track, format!("invalid weight track: {error}")));
    }
    Ok(())
}

fn number_list(kind: Kind, raw: &str) -> Result<Vec<f64>> {
    match kind {
        Kind::Scalar => Ok(vec![finite(raw)?]),
        Kind::Points => Ok(points(raw)?.into_iter().flat_map(|(x, y)| [x, y]).collect()),
        Kind::Path => Ok(path_numbers(&PathData::parse(raw)?)),
    }
}

fn verbs(path: &PathData) -> String {
    path.commands
        .iter()
        .map(|c| c.verb.to_string())
        .collect::<Vec<_>>()
        .join(" ")
}

fn arc_flags(command: &Command) -> Option<String> {
    command
        .verb
        .eq_ignore_ascii_case(&'A')
        .then(|| format!("{} {}", command.args[3], command.args[4]))
}

/// Compare a target's path with its basis after implicit repetitions are expanded.
fn path_structure(basis: &PathData, target: &PathData) -> std::result::Result<(), String> {
    let (b, t) = (&basis.commands, &target.commands);
    if b.len() != t.len() {
        return Err(format!(
            "path structure differs from its basis (basis: {}, {} commands; target: {}, {} commands)",
            verbs(basis),
            b.len(),
            verbs(target),
            t.len()
        ));
    }
    for (index, (left, right)) in b.iter().zip(t).enumerate() {
        if left.verb != right.verb {
            return Err(format!(
                "path structure differs from its basis at command {} (basis {}, target {})",
                index + 1,
                left.verb,
                right.verb
            ));
        }
        if let (Some(a), Some(z)) = (arc_flags(left), arc_flags(right))
            && a != z
        {
            return Err(format!(
                "arc flags differ from its basis at command {} (basis {a}, target {z})",
                index + 1
            ));
        }
    }
    Ok(())
}

fn check_value(
    owner: Node,
    name: &str,
    kind: Kind,
    range: Range,
    raw: &str,
) -> std::result::Result<(), String> {
    match kind {
        Kind::Scalar => {
            let v = finite(raw).map_err(|e| format!("invalid {name}: {e}"))?;
            // The blended miter limit has no range, but each key value is at least 1.
            let own = if name == "stroke-miterlimit" {
                Range::Clamp(1.0, f64::INFINITY)
            } else {
                range
            };
            if !own.contains(v) {
                return Err(format!(
                    "{name} {raw} is out of range; it must be {}",
                    own.describe()
                ));
            }
        }
        Kind::Points => {
            let target = points(raw).map_err(|e| format!("invalid {name}: {e}"))?;
            if let Ok(basis) = points(owner.unqualified_attribute(name).unwrap_or(""))
                && basis.len() != target.len()
            {
                return Err(format!(
                    "point count differs from its basis (basis: {} pairs; target: {} pairs)",
                    basis.len(),
                    target.len()
                ));
            }
        }
        Kind::Path => {
            let target = PathData::parse(raw).map_err(|e| format!("invalid {name}: {e}"))?;
            if let Ok(basis) = PathData::parse(owner.unqualified_attribute(name).unwrap_or("")) {
                path_structure(&basis, &target)?;
            }
        }
    }
    Ok(())
}

fn check_target<'a, 'i>(target: Node<'a, 'i>) -> std::result::Result<(), Refusal<'a, 'i>> {
    let fail = |message: String| Err((target, message));
    if in_plane(target) {
        return fail("a <morph-target> cannot be inside a <plane>".into());
    }
    let owner = target.parent_element().expect("the scene is the root");
    let kind = tag(owner);
    if owner.tag_name().namespace().is_some() || !OWNERS.contains(&kind) {
        return fail(format!("a morph target cannot be placed under <{kind}>"));
    }
    if let Some(child) = target.children().find(Node::is_element) {
        return Err((child, "a morph target has no children".into()));
    }
    if character_data(target) {
        return fail("unexpected character data".into());
    }
    let Some(id) = target.unqualified_attribute("morph") else {
        return fail("missing required attribute morph".into());
    };
    let morph = match resolve(target) {
        Ok(morph) => morph,
        Err(message) => return fail(message),
    };
    let corrected = corrective::source(morph).is_some();
    let Some(weight) = weight_at(target) else {
        return fail("at must be a number greater than 0 and at most 1".into());
    };
    let mut set = Vec::new();
    for attribute in target.attributes() {
        let name = attribute.name();
        if attribute.namespace().is_some() || matches!(name, "morph" | "at") {
            continue;
        }
        let cannot = |reason: String| fail(format!("cannot set {name} on <{kind}>: {reason}"));
        let Some((value_kind, base, range)) = settable(kind, name) else {
            return if !has_property(kind, name) {
                cannot(format!("<{kind}> has no property {name}"))
            } else if COLORS.contains(&name) {
                cannot("colors are not blended".into())
            } else if HELD.contains(&name) {
                cannot(format!("{name} changes only at held keys"))
            } else {
                cannot(format!("{name} is not animatable"))
            };
        };
        if base == Base::Authored && !owner.has_unqualified_attribute(name) {
            return fail(format!("{name} needs an authored base on <{kind}>"));
        }
        if let Some(track) = owner
            .children()
            .find(|n| is(*n, "animate") && n.unqualified_attribute("attributeName") == Some(name))
        {
            return fail(format!(
                "{name} is also keyed by <animate> at {}; a property takes a track or targets, not both",
                position(track)
            ));
        }
        check_value(owner, name, value_kind, range, attribute.value()).or_else(fail)?;
        if corrected {
            corrective::check_target(owner, name).or_else(fail)?;
        }
        set.push(name);
    }
    if set.is_empty() {
        return fail("sets no property".into());
    }
    let same_morph =
        |n: &Node| is(*n, "morph-target") && n.unqualified_attribute("morph") == Some(id);
    if let Some(first) = target
        .prev_siblings()
        .skip(1)
        .filter(same_morph)
        .filter(|n| weight_at(*n) == Some(weight))
        .last()
    {
        return fail(format!(
            "a second target for morph \"{id}\" at {weight} on this <{kind}> (first at {})",
            position(first)
        ));
    }
    if weight < 1.0 {
        for name in set {
            if !owner
                .children()
                .filter(same_morph)
                .any(|n| weight_at(n) == Some(1.0) && n.has_unqualified_attribute(name))
            {
                return fail(format!(
                    "sets {name} at {weight}, but no target for morph \"{id}\" at 1 sets it"
                ));
            }
        }
    }
    Ok(())
}

/// A blend curve: (0, basis), each in-between in order of `at`, then (1, the target at 1).
struct Curve<'a, 'i> {
    morph: Node<'a, 'i>,
    points: Vec<(f64, Vec<f64>)>,
}

/// Evaluate a piecewise-linear curve at `w`, extending its first and last segments.
fn evaluate(points: &[(f64, Vec<f64>)], w: f64) -> Vec<f64> {
    let last = points.len() - 2;
    let segment = points[1..=last]
        .iter()
        .take_while(|(at, _)| *at <= w)
        .count();
    let (x0, y0) = &points[segment];
    let (x1, y1) = &points[segment + 1];
    let u = (w - x0) / (x1 - x0);
    y0.iter().zip(y1).map(|(a, b)| a + (b - a) * u).collect()
}

impl Sample {
    /// Blend the numbers of `name` on `owner` from `basis` by every morph whose targets set it.
    fn morphed(
        &self,
        owner: Node,
        name: &str,
        kind: Kind,
        basis: &[f64],
    ) -> Result<Option<Vec<f64>>> {
        let mut curves: Vec<Curve> = Vec::new();
        for target in self.tracks(owner, name, true) {
            let invalid = |e: String| at(target, e);
            let id = target.unqualified_attribute("morph").unwrap_or("");
            let morph = match self.bound_morph(target, id) {
                Some(morph) => morph,
                None => resolve(target).map_err(invalid)?,
            };
            let weight = weight_at(target).ok_or_else(|| invalid("invalid at".into()))?;
            let numbers = number_list(kind, target.unqualified_attribute(name).unwrap_or(""))
                .map_err(|e| invalid(format!("invalid {name}: {e}")))?;
            if numbers.len() != basis.len() {
                return Err(invalid(format!("{name} structure differs from its basis")));
            }
            match curves.iter_mut().find(|c| c.morph == morph) {
                Some(curve) => curve.points.push((weight, numbers)),
                None => curves.push(Curve {
                    morph,
                    points: vec![(0.0, basis.to_vec()), (weight, numbers)],
                }),
            }
        }
        if curves.is_empty() {
            return Ok(None);
        }
        let mut value = basis.to_vec();
        for mut curve in curves {
            curve.points.sort_by(|a, b| a.0.total_cmp(&b.0));
            let w = self.weight(curve.morph)?;
            for ((sum, b), reached) in value.iter_mut().zip(basis).zip(evaluate(&curve.points, w)) {
                *sum += reached - b;
            }
        }
        Ok(Some(value))
    }

    /// A blended scalar after the range rule, or `None` when no target sets it.
    pub(crate) fn morphed_scalar(
        &self,
        owner: Node,
        name: &str,
        basis: f64,
        valid: &dyn Fn(f64) -> bool,
    ) -> Result<Option<f64>> {
        let mut targets = self.tracks(owner, name, true);
        let Some(first) = targets.next() else {
            return Ok(None);
        };
        // Without in-betweens, validation guarantees one full target per
        // morph on this property. A spring reads these curves at every step.
        // Keep the same arithmetic and order as evaluate(), without building
        // and sorting a vector of points for each two-point scalar curve.
        let value = if self.springs.memo.is_some()
            && !first.has_unqualified_attribute("at")
            && targets.all(|target| !target.has_unqualified_attribute("at"))
        {
            let mut sum = basis;
            for target in self.tracks(owner, name, true) {
                let id = target.unqualified_attribute("morph").unwrap();
                let morph = self.bound_morph(target, id).expect("checked morph");
                let end = finite(target.unqualified_attribute(name).unwrap())
                    .map_err(|e| at(target, format!("invalid {name}: {e}")))?;
                let reached = basis + (end - basis) * self.weight(morph)?;
                sum += reached - basis;
            }
            sum
        } else {
            self.morphed(owner, name, Kind::Scalar, &[basis])?
                .expect("a target sets the property")[0]
        };
        let reach = |rule: &str| {
            Err(refusal(
                first,
                &format!("{name} reaches {value} at {INSTANT}; {rule}"),
            ))
        };
        if !value.is_finite() {
            return reach("it must stay finite");
        }
        match settable(tag(owner), name).map_or(Range::Free, |(_, _, range)| range) {
            Range::Clamp(lo, hi) => Ok(Some(value.clamp(lo, hi))),
            range @ Range::Open(..) if !range.contains(value) => {
                reach(&format!("it must stay {}", range.describe()))
            }
            Range::Contour if !valid(value) => reach(if tag(owner) == "trim" {
                "a trim on an open or compound contour keeps start and end within [0, 1]"
            } else {
                "the value is outside the contour"
            }),
            _ => Ok(Some(value)),
        }
    }

    pub(super) fn morphed_points(
        &self,
        owner: Node,
        basis: &[(f64, f64)],
    ) -> Result<Option<Vec<(f64, f64)>>> {
        let flat: Vec<f64> = basis.iter().flat_map(|&(x, y)| [x, y]).collect();
        Ok(self
            .morphed(owner, "points", Kind::Points, &flat)?
            .map(|numbers| numbers.chunks(2).map(|p| (p[0], p[1])).collect()))
    }

    pub(super) fn morphed_path(&self, owner: Node, basis: &PathData) -> Result<Option<String>> {
        let Some(numbers) = self.morphed(owner, "d", Kind::Path, &path_numbers(basis))? else {
            return Ok(None);
        };
        let mut numbers = numbers.into_iter();
        let mut source = String::new();
        for command in &basis.commands {
            source.push(command.verb);
            for (index, &authored) in command.args.iter().enumerate() {
                let arc = command.verb.eq_ignore_ascii_case(&'A');
                let n = if arc && matches!(index, 3 | 4) {
                    authored // Flags do not blend.
                } else {
                    let n = numbers.next().expect("one number per blended argument");
                    // A blended arc radius below 0 is read as its magnitude.
                    if arc && index < 2 { n.abs() } else { n }
                };
                source.push_str(&format!(" {n}"));
            }
        }
        Ok(Some(source))
    }
}

/// The blendable numbers of path data: every argument except arc flags.
fn path_numbers(path: &PathData) -> Vec<f64> {
    path.commands
        .iter()
        .flat_map(|c| {
            let arc = c.verb.eq_ignore_ascii_case(&'A');
            c.args
                .iter()
                .enumerate()
                .filter(move |(i, _)| !(arc && matches!(i, 3 | 4)))
                .map(|(_, &n)| n)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample::rate;
    use roxmltree::Document;

    fn at_frame(frame: &str) -> Sample {
        Sample {
            time: Some(super::super::frame_time(frame, &rate("24").unwrap()).unwrap()),
            rate: Some(rate("24").unwrap()),
            ..Sample::base(None)
        }
    }

    fn first<'a, 'i>(doc: &'a Document<'i>, name: &str) -> Node<'a, 'i> {
        doc.descendants().find(|n| n.has_tag_name(name)).unwrap()
    }

    #[test]
    fn the_type_model_covers_the_109_target_pairs() {
        let names = [
            "translate-x",
            "translate-y",
            "pivot-x",
            "pivot-y",
            "rotate",
            "scale-x",
            "scale-y",
            "skew-x",
            "opacity",
            "u",
            "v",
            "along",
            "vertex",
            "gain",
            "width",
            "height",
            "corner-radius",
            "corner-top-left-radius",
            "corner-top-right-radius",
            "corner-bottom-right-radius",
            "corner-bottom-left-radius",
            "anchor-u",
            "anchor-v",
            "offset-x",
            "offset-y",
            "r",
            "rx",
            "ry",
            "x1",
            "y1",
            "x2",
            "y2",
            "points",
            "d",
            "stroke-width",
            "stroke-miterlimit",
            "start",
            "end",
            "cx",
            "cy",
            "offset",
            "sigma",
            "dx",
            "dy",
            "spread",
            "x",
            "y",
            "font-size",
            "inline-size",
            "line-height",
        ];
        // The 100 ordinary pairs, five mesh and warp pairs and four order owners.
        let pairs = OWNERS
            .iter()
            .flat_map(|owner| {
                names
                    .iter()
                    .copied()
                    .chain(["order"])
                    .map(move |name| (*owner, name))
            })
            .filter(|(owner, name)| settable(owner, name).is_some())
            .inspect(|(owner, name)| assert!(has_property(owner, name), "{owner} {name}"))
            .count();
        assert_eq!(pairs, 109);
        for (owner, name) in [("path", "d"), ("trim", "end"), ("stop", "offset")] {
            assert!(has_property(owner, name), "{owner} {name}");
        }
    }

    #[test]
    fn in_betweens_bend_the_curve_and_extrapolate_from_the_end_segments() {
        let doc = Document::parse(
            r#"<group><morph id="m"><animate attributeName="weight" fill="freeze">
                <key frame="0" value="0.25" ease="hold"/><key frame="1" value="0.75" ease="hold"/>
                <key frame="2" value="1.25" ease="hold"/><key frame="3" value="-0.125"/>
              </animate></morph>
              <rect width="20" height="8" offset-x="20">
                <morph-target morph="m" width="100" offset-x="60"/>
                <morph-target morph="m" at="0.5" width="80"/>
              </rect></group>"#,
        )
        .unwrap();
        let rect = first(&doc, "rect");
        for (frame, width, offset) in [
            ("0", 50.0, 30.0),
            ("1", 90.0, 50.0),
            ("2", 110.0, 70.0),
            ("3", 5.0, 15.0),
        ] {
            let sample = at_frame(frame);
            assert_eq!(
                sample.scalar(rect, "width", None).unwrap(),
                width,
                "{frame}"
            );
            assert_eq!(sample.scalar(rect, "offset-x", Some(0.0)).unwrap(), offset);
        }
    }

    #[test]
    fn scalar_targets_match_the_general_curve_with_and_without_in_betweens() {
        let doc = Document::parse(
            r#"<scene><group translate-x="123.456">
              <morph id="a" weight="1.4"/><morph id="b" weight="-0.2"/>
              <morph-target morph="a" translate-x="456.789" opacity="0.5"/>
              <morph-target morph="b" translate-x="0.125" opacity="0.2"/>
              <morph-target morph="a" at="0.5" opacity="0.4"/>
            </group></scene>"#,
        )
        .unwrap();
        let group = first(&doc, "group");
        let prepared = Sample::new(&doc, None, &[]).unwrap();
        let mut general = prepared.clone();
        general.springs.memo = None;
        for (name, base) in [("translate-x", 0.0), ("opacity", 1.0)] {
            let value = |sample: &Sample| sample.scalar(group, name, Some(base)).unwrap();
            assert_eq!(value(&prepared).to_bits(), value(&general).to_bits());
        }
    }

    #[test]
    fn offsets_add_and_closed_bounds_clamp_after_the_sum() {
        let doc = Document::parse(
            r#"<group><morph id="a" weight="1"/><group><morph id="b" weight="1"/>
              <shape opacity="0.5">
                <morph-target morph="b" opacity="0"/><morph-target morph="a" opacity="1"/>
              </shape></group></group>"#,
        )
        .unwrap();
        let shape = first(&doc, "shape");
        // 0.5 + (1 - 0.5) + (0 - 0.5): the offsets cancel.
        assert_eq!(
            at_frame("0").scalar(shape, "opacity", Some(1.0)).unwrap(),
            0.5
        );
        let doc = Document::parse(
            r#"<group><morph id="a" weight="2"/><morph id="b" weight="1"/>
              <shape opacity="0.5">
                <morph-target morph="a" opacity="1"/><morph-target morph="b" opacity="0"/>
              </shape></group>"#,
        )
        .unwrap();
        // 0.5 + 1 - 0.5 = 1. Clamping the first morph's 1.5 before summing would give 0.5.
        let shape = first(&doc, "shape");
        assert_eq!(
            at_frame("0").scalar(shape, "opacity", Some(1.0)).unwrap(),
            1.0
        );
    }

    #[test]
    fn an_open_bound_refuses_only_the_sample_that_reaches_it() {
        let doc = Document::parse(
            r#"<group><morph id="lean"><animate attributeName="weight" fill="freeze">
                <key frame="0" value="1" ease="hold"/><key frame="1" value="2"/>
              </animate></morph>
              <shape><morph-target morph="lean" skew-x="45"/></shape></group>"#,
        )
        .unwrap();
        let shape = first(&doc, "shape");
        assert_eq!(
            at_frame("0").scalar(shape, "skew-x", Some(0.0)).unwrap(),
            45.0
        );
        let error = at_frame("1")
            .scalar(shape, "skew-x", Some(0.0))
            .unwrap_err();
        assert_eq!(
            error,
            format!(
                "{LOCATED}4:22: <morph-target>: skew-x reaches 90 at {INSTANT}; it must stay strictly between -90 and 90"
            )
        );
    }

    #[test]
    fn paths_blend_number_by_number_and_keep_arc_flags() {
        let doc = Document::parse(
            r#"<group><morph id="m" weight="-1"/>
              <path d="M0 0 A10 10 0 0 1 20 0"><morph-target morph="m" d="M0 0 A30 5 0 0 1 40 0"/></path>
            </group>"#,
        )
        .unwrap();
        let path = first(&doc, "path");
        // rx 10 - 20 = -10 reads as 10; ry 10 + 5 = 15.
        assert_eq!(
            at_frame("0").path_data(path).unwrap(),
            "M 0 0A 10 15 0 0 1 0 0"
        );
        let base = PathData::parse("M0 0 L1 1 L2 2 Z").unwrap();
        assert_eq!(
            path_structure(&base, &PathData::parse("M0 0 1 1 L2 2 z").unwrap()),
            Ok(())
        );
        assert!(
            path_structure(&base, &PathData::parse("M0 0 l1 1 L2 2 Z").unwrap())
                .unwrap_err()
                .contains("at command 2 (basis L, target l)")
        );
    }

    #[test]
    fn targets_resolve_by_walking_out_and_stop_at_inline_content() {
        let doc = Document::parse(
            r#"<scene><camera id="cam"/><group><morph id="outer"/>
                <sequence><morph-target morph="outer" translate-x="1"/>
                  <group id="bone"><morph id="inner"/><shape>
                    <morph-target morph="inner" translate-x="1"/>
                    <morph-target morph="outer" translate-x="1"/>
                    <morph-target morph="cam" translate-x="1"/>
                    <morph-target morph="bone" translate-x="1"/>
                  </shape></group></sequence></group></scene>"#,
        )
        .unwrap();
        let targets: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name("morph-target"))
            .map(|t| resolve(t).map(|m| m.unqualified_attribute("id").unwrap().to_owned()))
            .collect();
        assert_eq!(targets[0].as_deref(), Ok("outer"));
        assert_eq!(targets[1].as_deref(), Ok("inner"));
        assert!(
            targets[2]
                .as_ref()
                .unwrap_err()
                .contains("outside the sequence")
        );
        assert!(
            targets[3]
                .as_ref()
                .unwrap_err()
                .contains("names a <camera>")
        );
        // Groups, cameras and morphs share one ID space.
        assert!(
            targets[4]
                .as_ref()
                .unwrap_err()
                .contains("\"bone\" names a <group>, not a <morph>")
        );
    }
}
