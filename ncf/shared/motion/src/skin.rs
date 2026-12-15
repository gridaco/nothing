//! Skinning: a `skin` moves each point of its contour by the weighted motion of
//! its bone groups since their rest pose at Base. [Skinning](../../../spec/skinning.md)
//!
//! The document is checked once, before sampling. Each sample then computes,
//! for every bone, Bᵢ(t) · (Bᵢ⁰)⁻¹ = O(t)⁻¹ · Wᵢ(t) · (Wᵢ⁰)⁻¹ · O⁰ in the skinned
//! shape's local coordinates and blends the authored points with it. Shape keys
//! come first: morph targets blend the contour in rest space, and the skin moves
//! the blended points. Everything
//! that reads the contour (fill, stroke, trim, attachments, masks and booleans)
//! receives the skinned points.
use crate::xml::UnqualifiedAttributes;
use crate::{Sample, tag};
use kurbo::{Affine, Point};
use roxmltree::{Node, NodeId};
use std::collections::HashMap;
use std::fmt::Write;
use svgtypes::{PathParser, PathSegment};

type Result<T> = std::result::Result<T, String>;

const MALFORMED_ID: &str =
    "id must be nonempty and use only ASCII letters, digits, underscores or hyphens";
const GEOMETRIES: [&str; 4] = ["path", "polyline", "polygon", "mesh"];
const LOCATORS: [&str; 4] = ["u", "v", "along", "vertex"];

/// The accepted skins of one document.
#[derive(Debug, Default)]
pub(crate) struct Skins {
    rigs: HashMap<NodeId, Rig>,
}

#[derive(Debug)]
struct Rig {
    /// Each bone's inverse rest map. Authored Base never includes host parameters.
    bones: Vec<(NodeId, Affine)>,
    from_rest: Affine,
    /// One row per point, one column per bone, each row divided by its sum.
    weights: Vec<f64>,
}

fn position(node: Node) -> String {
    let p = node.document().text_pos_at(node.range().start);
    format!("{}:{}", p.row, p.col)
}

pub(crate) fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn authored(node: Node, name: &str) -> bool {
    node.has_unqualified_attribute(name)
        || node.children().any(|c| {
            c.has_tag_name("animate") && c.unqualified_attribute("attributeName") == Some(name)
        })
}

/// The node and its ancestors on its timeline, out to the root: the scene, or
/// the inline sequence whose content holds them. A sequence's own placement,
/// mask included, belongs to the enclosing timeline.
pub(crate) fn on_timeline<'a, 'i>(node: Node<'a, 'i>) -> impl Iterator<Item = Node<'a, 'i>> {
    let mut previous: Option<Node> = None;
    node.ancestors().take_while(move |n| {
        let content = previous.is_some_and(crate::drawable);
        previous = Some(*n);
        !(matches!(tag(*n), "scene" | "plane") || (n.has_tag_name("sequence") && content))
    })
}

/// The nearest element on the node's timeline, itself included, that carries a locator.
pub(crate) fn locator<'a, 'i>(node: Node<'a, 'i>) -> Option<Node<'a, 'i>> {
    on_timeline(node).find(|n| LOCATORS.iter().any(|name| authored(*n, name)))
}

/// The inline sequence whose content holds the node, if any.
pub fn timeline(node: Node) -> Option<NodeId> {
    on_timeline(node)
        .last()
        .and_then(|n| n.parent_element())
        .filter(|n| n.has_tag_name("sequence"))
        .map(|n| n.id())
}

/// Structural rules that the schema checks at the skin element itself.
pub(crate) fn check_placement(skin: Node) -> Result<()> {
    let Some(owner) = skin
        .parent_element()
        .filter(|owner| GEOMETRIES.contains(&tag(*owner)))
    else {
        return Err("a skin is a direct child of <path>, <polyline>, <polygon> or <mesh>".into());
    };
    if let Some(first) = owner.children().find(|n| n.has_tag_name("skin"))
        && first != skin
    {
        return Err(format!(
            "a second <skin> on this <{}> (first at {})",
            tag(owner),
            position(first)
        ));
    }
    if skin.children().any(|n| n.is_element()) {
        return Err("a skin has no children".into());
    }
    Ok(())
}

/// A scalar in the core number grammar: optional sign, digits with an optional
/// fraction or a leading dot and digits, and an optional signed exponent.
pub(crate) fn number(token: &str) -> Option<f64> {
    let bytes = token.as_bytes();
    let mut i = usize::from(matches!(bytes.first(), Some(b'+' | b'-')));
    let digits = |i: &mut usize| {
        let start = *i;
        while bytes.get(*i).is_some_and(u8::is_ascii_digit) {
            *i += 1;
        }
        *i > start
    };
    let whole = digits(&mut i);
    let fraction = bytes.get(i) == Some(&b'.') && {
        i += 1;
        digits(&mut i)
    };
    if !(whole || fraction) || (bytes.get(i - 1) == Some(&b'.')) {
        return None;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if !digits(&mut i) {
            return None;
        }
    }
    (i == bytes.len())
        .then(|| token.parse::<f64>().ok())
        .flatten()
        .filter(|v| v.is_finite())
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// Read dense weight rows and divide each row by its sum.
fn weights(raw: Option<&str>, points: usize, bones: usize) -> Result<Vec<f64>> {
    let Some(raw) = raw else {
        if bones == 1 {
            return Ok(vec![1.0; points]);
        }
        return Err("missing weights; only a one-bone skin may omit them".into());
    };
    let tokens: Vec<&str> = raw
        .split(|c: char| c == ',' || c.is_ascii_whitespace())
        .filter(|t| !t.is_empty())
        .collect();
    let mut values = Vec::with_capacity(tokens.len());
    for (i, token) in tokens.iter().enumerate() {
        match number(token).filter(|v| *v >= 0.0) {
            Some(v) => values.push(v),
            None => {
                return Err(format!(
                    "invalid weight \"{token}\" at point {}; a weight is finite and not negative",
                    i / bones + 1
                ));
            }
        }
    }
    if values.len() != points * bones {
        return Err(format!(
            "{} for {} × {}; expected {}",
            plural(values.len(), "weight"),
            plural(points, "point"),
            plural(bones, "bone"),
            points * bones
        ));
    }
    for (index, row) in values.chunks_mut(bones.max(1)).enumerate() {
        let sum: f64 = row.iter().sum();
        if !(0.999 - 1e-9..=1.001 + 1e-9).contains(&sum) {
            return Err(format!(
                "point {} weights sum to {}; each point's weights sum to 1 within 0.001",
                index + 1,
                (sum * 1e6).round() / 1e6
            ));
        }
        row.iter_mut().for_each(|w| *w /= sum);
    }
    Ok(values)
}

fn command_letter(segment: &PathSegment) -> char {
    use PathSegment::*;
    let (letter, abs) = match *segment {
        MoveTo { abs, .. } => ('M', abs),
        LineTo { abs, .. } => ('L', abs),
        HorizontalLineTo { abs, .. } => ('H', abs),
        VerticalLineTo { abs, .. } => ('V', abs),
        CurveTo { abs, .. } => ('C', abs),
        SmoothCurveTo { abs, .. } => ('S', abs),
        Quadratic { abs, .. } => ('Q', abs),
        SmoothQuadratic { abs, .. } => ('T', abs),
        EllipticalArc { abs, .. } => ('A', abs),
        ClosePath { .. } => ('Z', true),
    };
    if abs {
        letter
    } else {
        letter.to_ascii_lowercase()
    }
}

/// Check a skinned `d`'s commands, then count its points. Malformed data is
/// left to the path reader: it has no points to skin.
fn path_points(d: &str) -> Result<Option<usize>> {
    let Ok(segments) = PathParser::from(d).collect::<std::result::Result<Vec<_>, _>>() else {
        return Ok(None);
    };
    let mut points = 0;
    for (index, segment) in segments.iter().enumerate() {
        points += match command_letter(segment) {
            'M' | 'L' => 1,
            'C' => 3,
            'Q' => 2,
            'Z' => 0,
            other => {
                return Err(format!(
                    "a skinned d uses absolute M, L, C, Q and Z only (command {} is {other})",
                    index + 1
                ));
            }
        };
    }
    Ok(Some(points))
}

/// Rewrite absolute `M`, `L`, `C`, `Q` and `Z` data with each point moved, in point order.
fn move_path(d: &str, mut map: impl FnMut(usize, Point) -> Point) -> Result<String> {
    let mut out = String::new();
    let mut index = 0;
    let mut put = |out: &mut String, x: f64, y: f64| {
        let p = map(index, Point::new(x, y));
        index += 1;
        write!(out, " {} {}", p.x, p.y).unwrap();
    };
    for segment in PathParser::from(d) {
        use PathSegment::*;
        match segment.map_err(|e| e.to_string())? {
            MoveTo { abs: true, x, y } => {
                out.push('M');
                put(&mut out, x, y);
            }
            LineTo { abs: true, x, y } => {
                out.push('L');
                put(&mut out, x, y);
            }
            CurveTo {
                abs: true,
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                out.push('C');
                put(&mut out, x1, y1);
                put(&mut out, x2, y2);
                put(&mut out, x, y);
            }
            Quadratic {
                abs: true,
                x1,
                y1,
                x,
                y,
            } => {
                out.push('Q');
                put(&mut out, x1, y1);
                put(&mut out, x, y);
            }
            ClosePath { .. } => out.push('Z'),
            other => return Err(format!("unexpected skinned path command {other:?}")),
        }
    }
    Ok(out)
}

/// The weighted motion of one point: Σᵢ wᵢ · Mᵢ · p.
fn blend(motions: &[Affine], row: &[f64], p: Point) -> Point {
    let mut sum = kurbo::Vec2::ZERO;
    for (motion, &w) in motions.iter().zip(row) {
        if w != 0.0 {
            sum += w * (*motion * p).to_vec2();
        }
    }
    sum.to_point()
}

impl Sample {
    /// The local affine map before any host attachment or warp is applied.
    /// A mesh's image origin is placed at its sampled `x`, `y`.
    pub fn transform(&self, node: Node) -> Result<Affine> {
        self.memoize(node, |v| &mut v.local, || self.local_transform(node))
    }

    fn local_transform(&self, node: Node) -> Result<Affine> {
        if node.has_tag_name("mesh") {
            let x = self.scalar(node, "x", Some(0.0))?;
            let y = self.scalar(node, "y", Some(0.0))?;
            Ok(Affine::translate((x, y)))
        } else {
            self.local_map(node, self.scalar(node, "rotate", Some(0.0))?)
        }
    }
}

/// The drawable whose map places a skinned contour: the shape around a geometry, or a mesh.
fn skinned_drawable<'a, 'i>(geometry: Node<'a, 'i>) -> Node<'a, 'i> {
    if geometry.has_tag_name("mesh") {
        geometry
    } else {
        geometry.parent_element().unwrap()
    }
}

/// A zero scale clears a column of the local map. Once rotations are
/// composed, rounding can leave a small nonzero determinant even though
/// that axis has collapsed. Keep this fact alongside the actual matrix,
/// since a collapsed *bone* can still move points at a timed sample.
#[derive(Clone, Copy)]
pub(crate) struct WorldMap {
    pub(crate) matrix: Affine,
    collapsed: bool,
}

impl WorldMap {
    pub(crate) const IDENTITY: Self = Self {
        matrix: Affine::IDENTITY,
        collapsed: false,
    };

    pub(crate) fn prepend(&mut self, local: Affine) {
        let [a, b, c, d, ..] = local.as_coeffs();
        self.collapsed |= (a == 0. && b == 0.) || (c == 0. && d == 0.);
        self.matrix = local * self.matrix;
    }

    pub(crate) fn singular(self) -> bool {
        let det = self.matrix.determinant();
        self.collapsed || det == 0.0 || !det.is_finite()
    }
}

/// Compose the local maps of the node and its ancestors out to the root of its timeline.
/// A warp bends the result after skinning, so it contributes no affine map here.
fn map(sample: &Sample, node: Node) -> Result<WorldMap> {
    sample.memoize(
        node,
        |v| &mut v.world,
        || {
            let mut result = WorldMap::IDENTITY;
            for n in on_timeline(node) {
                if matches!(tag(n), "shape" | "group" | "sequence" | "mesh") {
                    result.prepend(sample.transform(n).map_err(|e| crate::located(n, e))?);
                }
            }
            Ok(result)
        },
    )
}

/// Check every group ID and every skin of one document. Groups, cameras,
/// meshes and morphs share one ID space. A strict reader stops at the first refusal. A
/// best-effort reader reports each, ignores the refused ID or skin, and draws
/// that contour as authored.
pub(crate) fn check(
    base: &Sample,
    root: Node,
    mut refuse: impl FnMut(Node, &str) -> Result<()>,
) -> Result<Skins> {
    let mut ids: HashMap<&str, Node> = HashMap::new();
    for node in root.descendants().filter(|n| {
        matches!(tag(*n), "group" | "camera" | "morph" | "mesh")
            && n.is_element()
            && n.tag_name().namespace().is_none()
    }) {
        let Some(id) = node.unqualified_attribute("id") else {
            continue;
        };
        let group = node.has_tag_name("group") || node.has_tag_name("mesh");
        if !valid_id(id) {
            // The camera reader and the shape-key checks report other malformed IDs.
            if group {
                refuse(node, MALFORMED_ID)?;
            }
            continue;
        }
        match ids.get(id) {
            // The camera reader reports two cameras with one ID. The shape-key
            // checks report a morph, or a camera after a morph, that repeats an ID.
            Some(_) if node.has_tag_name("morph") => {}
            Some(first)
                if node.has_tag_name("camera") && matches!(tag(*first), "camera" | "morph") => {}
            Some(first) => {
                let message = format!(
                    "duplicate id \"{id}\" (first declared at {})",
                    position(*first)
                );
                refuse(node, &message)?;
            }
            None => {
                ids.insert(id, node);
            }
        }
    }
    let mut skins = Skins::default();
    for skin in root
        .descendants()
        .filter(|n| n.has_tag_name("skin") && n.tag_name().namespace().is_none())
    {
        match rig(base, skin, &ids) {
            Ok(rig) => {
                skins.rigs.insert(skin.id(), rig);
            }
            Err(Refusal::Report(message)) => refuse(skin, &message)?,
            Err(Refusal::Error(error)) => return Err(crate::diagnostic(skin, &error, "Base")),
        }
    }
    Ok(skins)
}

enum Refusal {
    /// A condition of the skinning chapter, reported at the skin.
    Report(String),
    /// Any other error, already located.
    Error(String),
}

impl From<String> for Refusal {
    fn from(message: String) -> Self {
        Self::Report(message)
    }
}

fn rig(base: &Sample, skin: Node, ids: &HashMap<&str, Node>) -> std::result::Result<Rig, Refusal> {
    if skin.ancestors().any(|n| n.has_tag_name("plane")) {
        return Err("a skin cannot be inside a <plane>".to_owned().into());
    }
    // The schema has already placed the skin directly in a geometry of a shape, or in a mesh,
    // which is its own skinned drawable.
    let geometry = skin.parent_element().unwrap();
    let shape = skinned_drawable(geometry);
    let names: Vec<&str> = skin
        .unqualified_attribute("bones")
        .unwrap_or("")
        .split_ascii_whitespace()
        .collect();
    if names.is_empty() {
        return Err("bones must name one or more groups".to_owned().into());
    }
    let mut bones = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        if names[..i].contains(name) {
            return Err(format!("bone \"{name}\" is listed twice").into());
        }
        let Some(&bone) = ids.get(name) else {
            return Err(format!("no group has id \"{name}\"").into());
        };
        if !bone.has_tag_name("group") {
            let kind = tag(bone);
            return Err(format!("\"{name}\" names a <{kind}>, not a <group>").into());
        }
        let declared = position(bone);
        if timeline(bone) != timeline(skin) {
            return Err(format!(
                "group \"{name}\" is declared at {declared}, across a sequence boundary"
            )
            .into());
        }
        if bone.ancestors().skip(1).any(|n| n.has_tag_name("shape")) {
            return Err(format!(
                "group \"{name}\" is declared at {declared} inside a <shape>; a bone is placed by group transforms only"
            )
            .into());
        }
        if let Some(carrier) = locator(bone) {
            return Err(format!(
                "group \"{name}\" is placed by a locator at {}",
                position(carrier)
            )
            .into());
        }
        bones.push(bone);
    }
    if let Some(carrier) = locator(shape) {
        return Err(format!(
            "the skinned shape is placed by a locator at {}",
            position(carrier)
        )
        .into());
    }
    let contour = if geometry.has_tag_name("path") {
        "d"
    } else {
        "points"
    };
    if let Some(track) = geometry.children().find(|c| {
        c.has_tag_name("animate") && c.unqualified_attribute("attributeName") == Some(contour)
    }) {
        return Err(format!(
            "{contour} is keyed by <animate> at {}; a skinned contour takes no track",
            position(track)
        )
        .into());
    }
    let points = if geometry.has_tag_name("path") {
        path_points(geometry.unqualified_attribute("d").unwrap_or(""))?
    } else {
        base.points(geometry).ok().map(|points| points.len())
    };
    // Malformed point data is reported by the geometry reader.
    let points = points.unwrap_or(0);
    let weights = weights(skin.unqualified_attribute("weights"), points, bones.len())?;
    let mut bindings = Vec::with_capacity(bones.len());
    for (bone, name) in bones.iter().zip(&names) {
        let rest = map(base, *bone).map_err(Refusal::Error)?;
        if rest.singular() {
            return Err(format!("the rest map of group \"{name}\" is singular").into());
        }
        bindings.push((bone.id(), rest.matrix.inverse()));
    }
    let from_rest = map(base, shape).map_err(Refusal::Error)?;
    if from_rest.singular() {
        return Err("the rest map of the skinned shape is singular"
            .to_owned()
            .into());
    }
    Ok(Rig {
        bones: bindings,
        from_rest: from_rest.matrix,
        weights,
    })
}

struct Deformer<'a> {
    motions: Vec<Affine>,
    weights: &'a [f64],
}

impl Deformer<'_> {
    fn point(&self, index: usize, p: Point) -> Point {
        let k = self.motions.len();
        match self.weights.get(index * k..(index + 1) * k) {
            Some(row) => blend(&self.motions, row, p),
            None => p,
        }
    }
}

/// Each bone's motion since rest, in the skinned shape's local coordinates.
/// `None` draws the contour as authored: it has no accepted skin, or its shape's
/// map has collapsed and the shape draws nothing.
fn deformer<'a>(sample: &'a Sample, geometry: Node) -> Result<Option<Deformer<'a>>> {
    let Some(skin) = geometry.children().find(|n| n.has_tag_name("skin")) else {
        return Ok(None);
    };
    let Some(rig) = sample.skins.rigs.get(&skin.id()) else {
        return Ok(None);
    };
    let now = map(sample, skinned_drawable(geometry))?;
    if now.singular() {
        return Ok(None);
    }
    let to_local = now.matrix.inverse();
    let mut motions = Vec::with_capacity(rig.bones.len());
    for &(id, inverse_rest) in &rig.bones {
        let bone = geometry
            .document()
            .get_node(id)
            .ok_or("missing skin bone")?;
        let w = map(sample, bone)?;
        motions.push(to_local * w.matrix * inverse_rest * rig.from_rest);
    }
    Ok(Some(Deformer {
        motions,
        weights: &rig.weights,
    }))
}

/// The sampled points of a polyline or polygon, blended by its morph targets
/// in rest space, then moved by its skin.
pub(crate) fn points(
    sample: &Sample,
    geometry: Node,
    points: Vec<(f64, f64)>,
) -> Result<Vec<(f64, f64)>> {
    let Some(deformer) = deformer(sample, geometry)? else {
        return Ok(points);
    };
    Ok(points
        .into_iter()
        .enumerate()
        .map(|(i, (x, y))| {
            let p = deformer.point(i, Point::new(x, y));
            (p.x, p.y)
        })
        .collect())
}

/// The sampled path data of a path, blended by its morph targets in rest space,
/// then moved by its skin.
pub(crate) fn path_data(sample: &Sample, geometry: Node, data: String) -> Result<String> {
    let Some(deformer) = deformer(sample, geometry)? else {
        return Ok(data);
    };
    move_path(&data, |i, p| deformer.point(i, p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_and_numbers_follow_their_grammars() {
        assert!(valid_id("arm_2-left"));
        for id in ["", "left leg", "pé"] {
            assert!(!valid_id(id), "{id:?}");
        }
        for (token, value) in [("8", 8.0), (".5", 0.5), ("-0.5", -0.5), ("5e-1", 0.5)] {
            assert_eq!(number(token), Some(value));
        }
        for token in ["one", "1.", ".", "1e", "1e999", "inf", "NaN", "+"] {
            assert_eq!(number(token), None, "{token:?}");
        }
    }

    #[test]
    fn weights_are_dense_rows_normalised_by_their_sums() {
        assert_eq!(weights(None, 3, 1).unwrap(), [1.0; 3]);
        let rows = weights(Some("1,0  .5 .4995"), 2, 2).unwrap();
        assert_eq!(rows[..2], [1.0, 0.0]);
        assert!((rows[2] + rows[3] - 1.0).abs() < 1e-12 && rows[2] > rows[3]);
        for (raw, points, bones, message) in [
            (
                None,
                4,
                2,
                "missing weights; only a one-bone skin may omit them",
            ),
            (
                Some("1 0 0"),
                4,
                2,
                "3 weights for 4 points × 2 bones; expected 8",
            ),
            (
                Some("1 1 1"),
                4,
                1,
                "3 weights for 4 points × 1 bone; expected 4",
            ),
            (
                Some("1.5 -0.5"),
                1,
                2,
                "invalid weight \"-0.5\" at point 1; a weight is finite and not negative",
            ),
            (
                Some("1 0 .5 .49"),
                2,
                2,
                "point 2 weights sum to 0.99; each point's weights sum to 1 within 0.001",
            ),
            (Some("0 0"), 1, 2, "point 1 weights sum to 0; each point's"),
        ] {
            let error = weights(raw, points, bones).unwrap_err();
            assert!(error.starts_with(message), "{error}");
        }
        assert!(weights(Some("1.001 0"), 1, 2).is_ok());
        assert!(weights(Some("1.002 0"), 1, 2).is_err());
    }

    #[test]
    fn path_points_count_controls_after_checking_commands() {
        let d = "M40 60 C80 60 120 60 160 60 L160 80 L40 80 Z";
        assert_eq!(path_points(d), Ok(Some(6)));
        assert_eq!(path_points("M0 0 1 0 Q2 2 0 2 z"), Ok(Some(4)));
        assert_eq!(path_points("M0 0 L"), Ok(None));
        for (d, command) in [
            ("M10 10 H30", "command 2 is H"),
            ("m10 10 L30 10", "command 1 is m"),
            ("M10 10 30 10 30 30 v-20 Z", "command 4 is v"),
            ("M0 0 A1 1 0 0 1 2 2", "command 2 is A"),
        ] {
            assert!(
                path_points(d)
                    .unwrap_err()
                    .ends_with(&format!("({command})"))
            );
        }
    }

    #[test]
    fn points_blend_their_bones_motion_in_point_order() {
        // b turns 90° clockwise about (100, 30); a stays.
        let turn = Affine::translate((100.0, 30.0))
            * Affine::rotate(90f64.to_radians())
            * Affine::translate((-100.0, -30.0));
        let deformer = Deformer {
            motions: vec![Affine::IDENTITY, turn],
            weights: &[1.0, 0.0, 0.5, 0.5, 0.0, 1.0],
        };
        let d = move_path("M40 20 L100 20 L160 20 Z", |i, p| deformer.point(i, p)).unwrap();
        let numbers: Vec<f64> = d
            .split(|c: char| c.is_ascii_alphabetic() || c == ' ')
            .filter(|s| !s.is_empty())
            .map(|s| s.parse().unwrap())
            .collect();
        let expected = [40.0, 20.0, 105.0, 25.0, 110.0, 90.0];
        assert!(numbers.len() == 6 && d.starts_with('M') && d.ends_with('Z'));
        for (got, want) in numbers.iter().zip(expected) {
            assert!((got - want).abs() < 1e-9, "{d}");
        }
    }
}
