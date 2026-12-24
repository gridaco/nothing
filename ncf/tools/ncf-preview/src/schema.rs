//! Check source ownership before lowering so a misspelled or misplaced child cannot disappear.
use crate::render::attachments::drawable;
use crate::tag;
use crate::xml::UnqualifiedAttributes;
use roxmltree::Node;
use std::collections::{HashMap, HashSet};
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
    for line in include_str!("../../../spec/vocabulary.tsv").lines().skip(1) {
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

pub(crate) const GEOMETRIES: &[&str] = &[
    "rect", "circle", "ellipse", "line", "polyline", "polygon", "path", "text", "boolean",
];

/// Check the grammar at the declaration or key. Only the relationship to
/// other sampled lists or to the artwork depends on the current frame.
pub(crate) fn brush_list(name: &str, raw: &str) -> Result<Vec<f64>, String> {
    let values = raw
        .split_ascii_whitespace()
        .map(|part| {
            part.parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && *n >= 0.)
        })
        .collect::<Option<Vec<_>>>();
    match name {
        "slice" => values
            .filter(|v| (1..=2).contains(&v.len()))
            .ok_or_else(|| "slice lists one or two nonnegative numbers".to_string()),
        "stroke-profile-widths" => values
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("{name} lists nonnegative numbers")),
        "stroke-profile-positions" => values
            .filter(|v| v.iter().all(|x| *x <= 1.) && v.windows(2).all(|p| p[0] <= p[1]))
            .ok_or_else(|| format!("{name} lists fractions from 0 to 1 in order")),
        _ => unreachable!("unsupported brush list"),
    }
}

// A held key can activate a currently dormant property later.
fn check_brush_value(owner: &str, name: &str, value: &str) -> Result<(), String> {
    let valid = match (owner, name) {
        ("brush", "slice") | ("stroke", "stroke-profile-widths" | "stroke-profile-positions") => {
            return brush_list(name, value).map(|_| ());
        }
        ("brush", "seed") => {
            value.bytes().all(|b| b.is_ascii_digit()) && value.parse::<u32>().is_ok()
        }
        ("brush", "spacing") => value.parse::<f64>().is_ok_and(|v| v.is_finite() && v > 0.),
        ("brush", "phase") => value.parse::<f64>().is_ok_and(f64::is_finite),
        ("brush", "size-variation") => value.parse::<f64>().is_ok_and(|v| (0.0..=1.0).contains(&v)),
        ("brush", "angle-variation") => {
            value.parse::<f64>().is_ok_and(|v| v.is_finite() && v >= 0.)
        }
        _ => true,
    };
    if !valid {
        return Err(format!("invalid {name} {value:?}"));
    }
    Ok(())
}

pub(super) fn check_node(n: Node, rig: bool) -> Result<(), String> {
    let kind = tag(n);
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
    if rig && matches!(kind, "shape" | "group" | "sequence" | "mesh" | "warp") {
        crate::render::order::check(n)?;
    }
    for a in n.attributes() {
        let name = a.name();
        if a.namespace().is_some() || (!rig && ncf_motion::rig_attribute(name)) {
            continue;
        }
        let Some(choices) = VOCAB.attributes.get(&(kind, name)) else {
            if VOCAB.attribute_names.contains(name) && !ncf_motion::owner_scoped_attribute(name) {
                return Err(format!("attribute {name:?} does not belong on <{kind}>"));
            }
            continue;
        };
        check_brush_value(kind, name, a.value())?;
        // A locator's facing has a specified, sample-local fallback and
        // diagnostic. A brush's facing is checked like any other choice.
        // Overlap is checked on the brush when scatter is active, even
        // when a held key changes the type of a stroke.
        if (name != "orient" || kind == "brush")
            && (kind, name) != ("brush", "overlap")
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
        "image" => {
            let href = n
                .unqualified_attribute("href")
                .ok_or("missing required attribute href")?;
            ncf_image::reference(href)?;
        }
        "shader" | "param" => crate::shader::check(n)?,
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
        // A held type key can also select scatter, which sampling checks.
        "brush" => check_count(
            n.unqualified_attribute("type") != Some("scatter")
                || n.has_unqualified_attribute("spacing"),
            "a scatter brush needs spacing",
        )?,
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
                || (owner == "param" && target != "value")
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
            // The brush chapter reports a non-held segment at its track.
            if matches!(
                (owner, target),
                ("brush", "type" | "slice" | "orient" | "overlap" | "seed")
                    | (
                        "stroke",
                        "stroke-profile-widths" | "stroke-profile-positions"
                    )
            ) && n
                .children()
                .filter(|key| key.has_tag_name("key"))
                .take(count("key") - 1)
                .any(|key| key.unqualified_attribute("ease") != Some("hold"))
            {
                return Err(format!("discrete {target} requires hold easing"));
            }
        }
        "key" => {
            let track = n.parent_element().unwrap();
            let target = track.unqualified_attribute("attributeName").unwrap_or("");
            let owner = track.parent_element().map(tag).unwrap_or("");
            if let Some(value) = n.unqualified_attribute("value") {
                check_brush_value(owner, target, value)?;
                if owner == "param" {
                    crate::shader::check_key(track.parent_element().unwrap(), value)?;
                }
            }
            if let Some(choices) = VOCAB.attributes.get(&(owner, target))
                && (target != "orient" || owner == "brush")
                && (owner, target) != ("brush", "overlap")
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
    if matches!(kind, "shape" | "group" | "sequence" | "camera") {
        check_count(count("filter") <= 1, "expected at most one filter")?;
    }
    if matches!(kind, "shape" | "group" | "sequence") {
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
