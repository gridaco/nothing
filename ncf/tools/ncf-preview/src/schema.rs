//! Check source ownership before lowering so a misspelled or misplaced child cannot disappear.
use crate::render::attachments::drawable;
use crate::xml::UnqualifiedAttributes;
use crate::{location, tag};
use roxmltree::{Document, Node};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

type Names = HashMap<(&'static str, &'static str), &'static str>;
struct Vocabulary {
    elements: Names,
    attributes: Names,
    attribute_names: HashSet<&'static str>,
    properties: Names,
}

static VOCAB: LazyLock<Vocabulary> = LazyLock::new(|| {
    let mut vocab = Vocabulary {
        elements: Names::new(),
        attributes: Names::new(),
        attribute_names: HashSet::new(),
        properties: Names::new(),
    };
    // The preview implements both sets of rig drafts alongside the shared vocabulary.
    let shared = include_str!("../../../spec/vocabulary.tsv").lines().skip(1);
    let rig = include_str!("../../../spec/rig-draft-vocabulary.tsv").lines().skip(1);
    let painted = include_str!("draft-vocabulary.tsv").lines().skip(1);
    for line in shared.chain(rig).chain(painted) {
        let mut row = line.split('\t');
        let (kind, owners, names, values) = (
            row.next().unwrap(),
            row.next().unwrap(),
            row.next().unwrap(),
            row.next().unwrap(),
        );
        let map = match kind {
            "element" => &mut vocab.elements,
            "attribute" => &mut vocab.attributes,
            "property" => &mut vocab.properties,
            _ => unreachable!("unknown vocabulary row"),
        };
        for owner in owners.split_whitespace() {
            for name in names.split_whitespace() {
                map.insert((owner, name), values);
            }
        }
    }
    vocab
        .attribute_names
        .extend(vocab.attributes.keys().map(|&(_, name)| name));
    vocab
});

/// Whether `name` is an attribute or property of `owner` in the vocabulary.
pub(crate) fn has_property(owner: &str, name: &str) -> bool {
    VOCAB.attributes.contains_key(&(owner, name)) || VOCAB.properties.contains_key(&(owner, name))
}

pub(crate) const GEOMETRIES: &[&str] = &[
    "rect", "circle", "ellipse", "line", "polyline", "polygon", "path", "text", "boolean",
];

fn check_node(n: Node) -> Result<(), String> {
    let kind = tag(n);
    if kind == "skin" && n.tag_name().namespace().is_none() {
        crate::graphics::skin::check_placement(n)?;
    }
    let owner = n.parent_element().map(tag).unwrap_or("document");
    // Inside a warp, group transforms are applied to mesh points. Other
    // drawables have no such representation, even through a child group.
    if matches!(kind, "shape" | "sequence") && crate::graphics::mesh::in_warp(n) {
        return Err(format!("a <{kind}> cannot be inside a <warp>"));
    }
    if n.tag_name().namespace().is_some()
        || (kind != "animate" && !VOCAB.elements.contains_key(&(owner, kind)))
    {
        return Err(format!("unexpected element under <{owner}>"));
    }
    for a in n.attributes() {
        let name = a.name();
        if a.namespace().is_some() {
            continue;
        }
        let Some(choices) = VOCAB.attributes.get(&(kind, name)) else {
            if VOCAB.attribute_names.contains(name) {
                return Err(format!("attribute {name:?} does not belong on <{kind}>"));
            }
            continue;
        };
        // A locator's facing has a specified, sample-local fallback and
        // diagnostic.
        if name != "orient"
            && !choices.is_empty()
            && !choices.split_whitespace().any(|v| v == a.value())
        {
            return Err(format!("invalid {name}={:?}", a.value()));
        }
    }
    if !matches!(kind, "text" | "span")
        && n.children().any(|ch| {
            ch.is_text()
                && !ch
                    .text()
                    .unwrap_or("")
                    .chars()
                    .all(|c| matches!(c, ' ' | '\t' | '\r' | '\n'))
        })
    {
        return Err("unexpected character data".into());
    }
    let count = |k: &str| n.children().filter(|c| c.has_tag_name(k)).count();
    let check_count = |ok: bool, expectation: &str| {
        if ok {
            Ok(())
        } else {
            Err(expectation.to_owned())
        }
    };
    check_count(count("clip") <= 1, "expected at most one clip")?;
    match kind {
        "shape" => {
            check_count(
                GEOMETRIES.iter().map(|k| count(k)).sum::<usize>() == 1,
                "expected exactly one geometry",
            )?;
            check_count(count("fill") <= 1, "expected at most one fill")?;
            check_count(
                count("box-shadow") == 0 || count("rect") == 1,
                "box-shadow requires rectangle geometry",
            )?;
        }
        "span" => check_count(count("fill") <= 1, "expected at most one span fill")?,
        "boolean" => check_count(count("shape") >= 2, "expected at least two operand shapes")?,
        "mask" => check_count(
            count("shape") + count("mesh") == 1,
            "expected exactly one mask source shape or mesh",
        )?,
        "mesh" => crate::graphics::mesh::check(n)?,
        "clip" => crate::graphics::clip::check(n)?,
        "warp" => crate::graphics::mesh::check_warp(n)?,
        "paint" => check_count(
            count("solid") + count("image") + count("gradient") == 1,
            "expected one paint value",
        )?,
        "stroke" | "fill" => {
            check_count(count("paint") >= 1, "expected at least one paint")?;
            check_count(count("trim") <= 1, "expected at most one trim")?;
            check_count(count("brush") <= 1, "expected at most one brush")?;
        }
        "sequence" => {
            let has_content = n.children().any(drawable);
            check_count(
                !(n.has_unqualified_attribute("href") && has_content),
                "choose a reference or inline content",
            )?;
        }
        "animate" => {
            let target = n
                .unqualified_attribute("attributeName")
                .ok_or("missing attributeName")?;
            if (owner == "scene" && !matches!(target, "background" | "camera"))
                || (owner == "camera" && matches!(target, "id" | "projection"))
                || (matches!(owner, "group" | "mesh") && target == "id")
                || (owner == "mesh" && target == "triangles")
                || (owner == "warp" && target != "points")
                || matches!(owner, "animate" | "key" | "clip")
                || matches!(target, "href" | "begin" | "dur" | "source-start")
                || !(VOCAB.attributes.contains_key(&(owner, target))
                    || VOCAB.properties.contains_key(&(owner, target)))
            {
                return Err(format!("invalid animation target {owner}.{target}"));
            }
            if target == "points" && matches!(owner, "mesh" | "warp") {
                crate::graphics::mesh::check_point_track(n)?;
            }
            if target == "value"
                && n.parent_element()
                    .unwrap()
                    .children()
                    .any(|c| c.has_tag_name("span"))
            {
                return Err("string animation requires a text or span with no child spans".into());
            }
            check_count(count("key") >= 2, "expected at least two keys")?;
        }
        "key" => {
            let track = n.parent_element().unwrap();
            let target = track.unqualified_attribute("attributeName").unwrap_or("");
            let owner = track.parent_element().map(tag).unwrap_or("");
            if let Some(choices) = VOCAB.attributes.get(&(owner, target))
                && target != "orient"
                && !choices.is_empty()
                && !choices
                    .split_whitespace()
                    .any(|v| Some(v) == n.unqualified_attribute("value"))
            {
                return Err(format!("expected one of {choices} for {owner}.{target}"));
            }
        }
        _ => {}
    }
    if matches!(kind, "shape" | "group" | "sequence" | "mesh" | "warp") {
        crate::render::order::check(n)?;
    }
    if matches!(kind, "shape" | "group" | "sequence") {
        check_count(count("filter") <= 1, "expected at most one filter")?;
        check_count(count("mask") <= 1, "expected at most one mask")?;
        check_count(
            count("backdrop-filter") <= 1,
            "expected at most one backdrop-filter",
        )?;
        check_count(
            kind == "shape" || count("backdrop-filter") == 0 || count("mask") == 1,
            "backdrop-filter on a group or sequence requires a mask",
        )?;
    }
    if kind == "backdrop-filter" {
        check_count(count("blur") == 1, "backdrop-filter requires one blur")?;
    }
    let required: &[&str] = match kind {
        "rect" => &["width", "height"],
        "circle" => &["r"],
        "ellipse" => &["rx", "ry"],
        "line" => &["x1", "y1", "x2", "y2"],
        "polyline" | "polygon" => &["points"],
        "path" => &["d"],
        "text" => &["font-family", "font-size"],
        "boolean" | "mask" | "gradient" => &["type"],
        "trim" => &["start", "end"],
        "brush" => &["type", "href"],
        "stroke" => &["stroke-width"],
        "solid" | "drop-shadow" | "inner-shadow" | "box-shadow" => &["color"],
        "stop" => &["stop-color", "offset"],
        "image" | "mesh" => &["href"],
        "sequence" => &["begin", "dur", "source-start"],
        "camera" => &["id"],
        "key" => &["value"],
        _ => &[],
    };
    for a in required {
        if !n.has_unqualified_attribute(a) {
            return Err(format!("missing required attribute {a}"));
        }
    }
    Ok(())
}
pub(super) fn validate(doc: &Document, path: &Path) -> Result<(), String> {
    if !doc.root_element().has_tag_name("scene") {
        return Err(format!(
            "{}: expected <scene> root",
            location(path, doc.root_element())
        ));
    }
    for n in doc.descendants() {
        if n.is_pi() {
            return Err(format!(
                "{}: processing instructions are unsupported",
                location(path, n)
            ));
        }
        if n.is_element() {
            // Shape-key and IK elements carry their own diagnostics, located where the chapters say.
            crate::sample::morph::check(n)
                .map_err(|(at, e)| format!("{}: {e}", location(path, at)))?;
            // Only targets take their parent's properties as attributes.
            if n.tag_name().namespace().is_some() || tag(n) != "morph-target" {
                check_node(n).map_err(|e| format!("{}: {e}", location(path, n)))?;
            }
        }
    }
    // The rest pose includes every solved chain, so Base is solved once the document is checked.
    crate::sample::ik::check_base(doc).map_err(|(at, e)| format!("{}: {e}", location(path, at)))?;
    Ok(())
}
