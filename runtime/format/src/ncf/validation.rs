use super::UnqualifiedAttributes;
use super::{finite, location, placement, scene_rate, shader, viewport};
use anyhow::{Context, Result, ensure};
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

static VOCABULARY: LazyLock<Vocabulary> = LazyLock::new(|| {
    let table = include_str!("../../../../ncf/spec/vocabulary.tsv");
    let mut vocabulary = Vocabulary {
        elements: Names::new(),
        attributes: Names::new(),
        attribute_names: HashSet::new(),
        properties: Names::new(),
    };
    for line in table.lines().skip(1) {
        let mut columns = line.split('\t');
        let kind = columns.next().unwrap();
        let owners = columns.next().unwrap();
        let names = columns.next().unwrap();
        let choices = columns.next().unwrap();
        let entries = match kind {
            "element" => &mut vocabulary.elements,
            "attribute" => &mut vocabulary.attributes,
            "property" => &mut vocabulary.properties,
            _ => unreachable!("invalid NCF vocabulary row"),
        };
        for owner in owners.split_ascii_whitespace() {
            for name in names.split_ascii_whitespace() {
                entries.insert((owner, name), choices);
            }
        }
    }
    vocabulary
        .attribute_names
        .extend(vocabulary.attributes.keys().map(|&(_, name)| name));
    vocabulary
});

const GEOMETRY: &[&str] = &[
    "rect", "circle", "ellipse", "line", "polyline", "polygon", "path", "text", "boolean",
];

/// Whether an unqualified name belongs to the canonical vocabulary on this owner.
pub fn is_core_attribute(owner: &str, name: &str) -> bool {
    VOCABULARY.attributes.contains_key(&(owner, name))
}

pub(super) fn validate(
    document: &Document,
    path: &Path,
    root_extension: Option<(&str, &str)>,
) -> Result<bool> {
    let scene = document.root_element();
    viewport(scene).with_context(|| location(path, scene))?;
    let rate = scene_rate(scene).with_context(|| location(path, scene))?;
    // A studio extension owns its entire subtree. Motion-like names in that
    // subtree must never activate motion on the surrounding document.
    let extension = root_extension.filter(|&tag| scene.children().any(|n| n.has_tag_name(tag)));
    let rig = extension.is_none() && ncf_motion::uses_rig(document);
    if rig {
        validate_rig(document, path, rate.as_ref())?;
    } else {
        validate_artwork(document, path, rate.as_ref(), extension)?;
    }
    validate_cameras(scene, path)?;
    Ok(rig)
}

fn validate_rig(document: &Document, path: &Path, rate: Option<&super::FrameRate>) -> Result<()> {
    // Check owners in the evaluator's source-order walk. A malformed mesh
    // must be reported before any target that depends on its point count.
    ncf_motion::Sample::prepare(
        document,
        &[],
        true,
        |node| {
            super::rig::validate_node(node)
                .and_then(|_| validate_node(node, true, rate))
                .map_err(|error| format!("{error:#}"))
        },
        Err,
    )
    .map_err(|error| anyhow::anyhow!("{}:{error}", path.display()))?;
    Ok(())
}

fn validate_artwork(
    document: &Document,
    path: &Path,
    rate: Option<&super::FrameRate>,
    root_extension: Option<(&str, &str)>,
) -> Result<()> {
    let scene = document.root_element();
    // Descendants are in source order. Skip each host subtree once, without
    // revisiting the ancestors of every element in a deeply nested scene.
    let mut extension_end = 0;
    for node in document.descendants() {
        if node.is_pi() {
            let pos = document.text_pos_at(node.range().start);
            anyhow::bail!(
                "{}:{}:{}: processing instructions are unsupported in NCF",
                path.display(),
                pos.row,
                pos.col
            );
        }
        if !node.is_element() {
            continue;
        }
        if let Some(extension) = root_extension {
            if node.range().start < extension_end {
                continue;
            }
            if node.parent_element() == Some(scene) && node.has_tag_name(extension) {
                extension_end = node.range().end;
                continue;
            }
            ensure!(
                !ncf_motion::rig_syntax(node),
                "{}: motion outside a host extension is unsupported in that profile",
                location(path, node)
            );
        }
        if ncf_motion::Sample::check_performance(node)
            .map_err(anyhow::Error::msg)
            .with_context(|| location(path, node))?
        {
            continue;
        }
        validate_node(node, false, rate).with_context(|| location(path, node))?;
    }
    Ok(())
}

fn validate_cameras(scene: Node, path: &Path) -> Result<()> {
    let mut cameras = HashSet::new();
    let mut spatial = None;
    for camera in scene.children().filter(|node| node.has_tag_name("camera")) {
        let id = camera
            .unqualified_attribute("id")
            .expect("validated camera ID");
        ensure!(
            cameras.insert(id),
            "{}: duplicate camera ID {id:?}",
            location(path, camera)
        );
        let perspective = camera.unqualified_attribute("projection") == Some("perspective");
        if let Some(spatial) = spatial {
            ensure!(
                spatial == perspective,
                "{}: cannot mix 2D and perspective cameras in one scene",
                location(path, camera)
            );
        }
        spatial = Some(perspective);
        validate_camera_fields(camera, perspective).with_context(|| location(path, camera))?;
    }
    let spatial = spatial.unwrap_or(false);
    ensure!(
        spatial || !scene.has_unqualified_attribute("meters-per-unit"),
        "{}: meters-per-unit requires a perspective scene",
        location(path, scene)
    );
    for child in scene.children().filter(Node::is_element) {
        match child.tag_name().name() {
            "plane" => ensure!(
                spatial,
                "{}: a plane requires a perspective camera",
                location(path, child)
            ),
            "shape" | "group" | "sequence" | "mesh" | "warp" => ensure!(
                !spatial,
                "{}: perspective artwork must belong to a plane",
                location(path, child)
            ),
            _ => (),
        }
    }
    let validate_selector = |node, id| {
        ensure!(
            cameras.contains(id),
            "{}: unknown camera {id:?}",
            location(path, node)
        );
        Ok(())
    };
    if let Some(id) = scene.unqualified_attribute("camera") {
        validate_selector(scene, id)?;
    } else {
        ensure!(
            cameras.is_empty(),
            "{}: missing scene camera selector",
            location(path, scene)
        );
    }
    for track in scene.children().filter(|node| {
        node.has_tag_name("animate")
            && node.unqualified_attribute("attributeName") == Some("camera")
    }) {
        for key in track.children().filter(|node| node.has_tag_name("key")) {
            let id = key
                .unqualified_attribute("value")
                .expect("validated camera key value");
            validate_selector(key, id)?;
        }
    }
    Ok(())
}

fn validate_camera_field(field: &str, perspective: bool) -> Result<()> {
    match field {
        "center-x" | "center-y" | "zoom" => {
            ensure!(!perspective, "{field} requires a 2D camera")
        }
        "position-x" | "position-y" | "position-z" | "rotate-x" | "rotate-y" | "clip-near"
        | "clip-far" | "focal-length-mm" | "sensor-width-mm" | "f-stop" | "focus-distance" => {
            ensure!(perspective, "{field} requires a perspective camera")
        }
        _ => (),
    }
    Ok(())
}

fn validate_camera_fields(camera: Node, perspective: bool) -> Result<()> {
    for attribute in camera
        .attributes()
        .filter(|attr| attr.namespace().is_none())
    {
        validate_camera_field(attribute.name(), perspective)?;
    }
    if perspective {
        let near = finite(camera.unqualified_attribute("clip-near").unwrap_or("0.1"))?;
        let far = finite(camera.unqualified_attribute("clip-far").unwrap_or("100000"))?;
        ensure!(near < far, "clip-far must exceed clip-near");
    }
    Ok(())
}

fn validate_node(node: Node, rig: bool, rate: Option<&super::FrameRate>) -> Result<()> {
    let vocab = &*VOCABULARY;
    let kind = node.tag_name().name();
    let parent = node.parent_element();
    let owner = parent
        .map(|node| node.tag_name().name())
        .unwrap_or("document");
    ensure!(
        node.tag_name().namespace().is_none()
            && (kind == "animate" || vocab.elements.contains_key(&(owner, kind))),
        "unexpected element <{kind}> under <{owner}>"
    );
    for attribute in node
        .attributes()
        .filter(|attribute| attribute.namespace().is_none())
    {
        let name = attribute.name();
        if !rig && ncf_motion::rig_attribute(name) {
            continue;
        }
        if let Some(choices) = vocab.attributes.get(&(kind, name)) {
            validate_value(kind, name, attribute.value(), choices)?;
        } else {
            ensure!(
                !vocab.attribute_names.contains(name) || ncf_motion::owner_scoped_attribute(name),
                "attribute {name:?} does not belong on <{kind}>"
            );
        }
    }
    ensure!(
        super::is_copy_owner(node)
            || node
                .children()
                .filter_map(|child| child.text().filter(|_| child.is_text()))
                .all(|text| text
                    .chars()
                    .all(|ch| matches!(ch, ' ' | '\t' | '\r' | '\n'))),
        "unexpected character data"
    );

    let count = |tag| {
        node.children()
            .filter(|child| child.has_tag_name(tag))
            .count()
    };
    match kind {
        "shape" => {
            ensure!(
                GEOMETRY.iter().map(|tag| count(*tag)).sum::<usize>() == 1,
                "expected one shape geometry"
            );
            ensure!(count("fill") <= 1, "expected at most one fill");
            ensure!(
                count("box-shadow") == 0 || count("rect") == 1,
                "box-shadow requires rectangle geometry"
            );
        }
        "boolean" => ensure!(count("shape") >= 2, "expected at least two operands"),
        "span" => ensure!(count("fill") <= 1, "expected at most one span fill"),
        "mask" => ensure!(
            count("shape") + count("mesh") == 1,
            "expected exactly one mask source shape or mesh"
        ),
        "fill" | "stroke" => {
            ensure!(count("paint") > 0, "expected at least one paint");
            ensure!(count("trim") <= 1, "expected at most one trim");
            ensure!(count("brush") <= 1, "expected at most one brush");
        }
        "brush" if node.unqualified_attribute("type") == Some("scatter") => {
            ensure!(
                node.has_unqualified_attribute("spacing"),
                "a scatter brush needs spacing"
            );
            // Catch a misspelling at check time when this rule is always
            // active. Held tracks may hide a base value at a given sample.
            if let Some(value) = node.unqualified_attribute("overlap")
                && !node.children().any(|child| {
                    child.has_tag_name("animate")
                        && matches!(
                            child.unqualified_attribute("attributeName"),
                            Some("type" | "overlap")
                        )
                })
            {
                ensure!(
                    vocab.attributes[&("brush", "overlap")]
                        .split_ascii_whitespace()
                        .any(|choice| choice == value),
                    "unknown brush overlap {value:?}"
                );
            }
        }
        "image" => {
            let href = node
                .unqualified_attribute("href")
                .context("missing required attribute href")?;
            ncf_image::reference(href).map_err(anyhow::Error::msg)?;
        }
        "paint" => ensure!(
            count("solid") + count("image") + count("gradient") == 1,
            "expected one paint value"
        ),
        "backdrop-filter" => ensure!(count("blur") == 1, "expected one backdrop blur"),
        "shader" | "param" => shader::check(node).map_err(anyhow::Error::msg)?,
        "sequence" => {
            let children =
                count("shape") + count("group") + count("sequence") + count("mesh") + count("warp");
            ensure!(
                !(node.has_unqualified_attribute("href") && children != 0),
                "choose a reference or inline source"
            );
        }
        "animate" => {
            let target = node
                .unqualified_attribute("attributeName")
                .context("missing attributeName")?;
            ensure!(
                !matches!(owner, "animate" | "key")
                    && !matches!(target, "href" | "begin" | "dur" | "source-start")
                    && (owner != "scene" || matches!(target, "background" | "camera"))
                    && (owner != "camera" || !matches!(target, "id" | "projection"))
                    && (owner != "param" || target == "value")
                    && (vocab.attributes.contains_key(&(owner, target))
                        || vocab.properties.contains_key(&(owner, target))),
                "invalid animation target {owner}.{target}"
            );
            if let Some(camera) = parent.filter(|parent| parent.has_tag_name("camera")) {
                validate_camera_field(
                    target,
                    camera.unqualified_attribute("projection") == Some("perspective"),
                )?;
            }
            if target == "value" {
                ensure!(
                    !parent
                        .unwrap()
                        .children()
                        .any(|child| child.has_tag_name("span")),
                    "copy animation requires an owner with no child spans"
                );
            }
        }
        "key" => {
            let track = parent.unwrap();
            let target = track
                .unqualified_attribute("attributeName")
                .context("missing attributeName")?;
            let target_owner = track
                .parent_element()
                .context("animation needs a property owner")?;
            let target_kind = target_owner.tag_name().name();
            let choices = vocab
                .attributes
                .get(&(target_kind, target))
                .copied()
                .unwrap_or("");
            let value = node
                .unqualified_attribute("value")
                .context("missing key value")?;
            validate_value(target_kind, target, value, choices)?;
            if target == "points"
                && node.unqualified_attribute("ease") != Some("hold")
                && let Some(next) = node.next_sibling_element()
            {
                let next_value = next
                    .unqualified_attribute("value")
                    .context("missing next key value")?;
                ensure!(
                    value.split_ascii_whitespace().count()
                        == next_value.split_ascii_whitespace().count(),
                    "continuous points keys need matching point counts"
                );
            }
            if target == "f-stop"
                && node.unqualified_attribute("ease") != Some("hold")
                && let Some(next) = node.next_sibling_element()
            {
                let next_value = next
                    .unqualified_attribute("value")
                    .context("missing next key value")?;
                ensure!(
                    (finite(value)? == 0.0) == (finite(next_value)? == 0.0),
                    "a segment between zero and positive f-stop requires hold easing"
                );
            }
            if target_kind == "param" {
                shader::check_key(target_owner, value).map_err(anyhow::Error::msg)?;
            } else if !choices.is_empty()
                || matches!(
                    target,
                    "value" | "font-family" | "font-weight" | "preserveAspectRatio" | "camera"
                )
            {
                ensure!(
                    matches!(node.unqualified_attribute("ease"), None | Some("hold")),
                    "discrete {target} requires hold easing"
                );
            }
        }
        _ => (),
    }
    if matches!(kind, "shape" | "group" | "sequence" | "camera") {
        ensure!(count("filter") <= 1, "expected at most one filter");
    }
    if matches!(kind, "shape" | "group" | "sequence") {
        ensure!(
            count("backdrop-filter") <= 1,
            "expected at most one backdrop-filter"
        );
        ensure!(count("mask") <= 1, "expected at most one mask");
        ensure!(
            kind == "shape" || count("backdrop-filter") == 0 || count("mask") == 1,
            "a {kind} with a backdrop-filter requires a mask"
        );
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
        "stroke" => &["stroke-width"],
        "brush" => &["type", "href"],
        "solid" | "drop-shadow" | "inner-shadow" | "box-shadow" => &["color"],
        "stop" => &["stop-color", "offset"],
        "image" | "mesh" => &["href"],
        "camera" => &["id"],
        "sequence" => &["begin", "dur", "source-start"],
        "key" => &["value"],
        _ => &[],
    };
    for name in required {
        ensure!(
            node.has_unqualified_attribute(name),
            "missing required attribute {name}"
        );
    }
    match kind {
        "sequence" => {
            placement(node, rate.context("a timed scene needs a frame-rate")?)?;
        }
        "animate" => {
            super::sample::validate_animation(
                node,
                rate.context("a timed scene needs a frame-rate")?,
            )?;
        }
        "path" => super::sample::validate_path_data(node.unqualified_attribute("d").unwrap())?,
        _ => (),
    }
    Ok(())
}

/// A whitespace-separated list of finite numbers, read at the renderer's
/// single precision, so a value too large for it is refused here too.
fn numbers(value: &str) -> Option<Vec<f64>> {
    value
        .split_ascii_whitespace()
        .map(|number| {
            number
                .parse::<f32>()
                .ok()
                .filter(|number| number.is_finite())
                .map(f64::from)
        })
        .collect()
}

fn validate_value(owner: &str, name: &str, value: &str, choices: &str) -> Result<()> {
    // Invalid orientation and locators have sample-local fallback rules.
    let locator = name == "orient" && matches!(owner, "shape" | "group" | "sequence");
    // A held type key can activate a previously dormant overlap value.
    // The brush checks the sampled choice when it renders scattered copies.
    let overlap = owner == "brush" && name == "overlap";
    if !locator && !overlap && !choices.is_empty() {
        ensure!(
            choices
                .split_ascii_whitespace()
                .any(|choice| choice == value),
            "invalid {name}={value:?}"
        );
    }
    match name {
        "seed" if owner == "brush" => ensure!(
            value.bytes().all(|b| b.is_ascii_digit()) && value.parse::<u32>().is_ok(),
            "invalid seed {value:?}"
        ),
        "id" if owner == "camera" => ensure!(
            !value.is_empty()
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')),
            "invalid camera ID {value:?}"
        ),
        "points" => {
            super::sample::parse_points(value)?;
        }
        "stroke-profile-widths" => ensure!(
            numbers(value).is_some_and(|widths| {
                !widths.is_empty() && widths.iter().all(|width| *width >= 0.0)
            }),
            "stroke-profile-widths lists nonnegative numbers"
        ),
        "slice" if owner == "brush" => ensure!(
            numbers(value).is_some_and(|ends| {
                (1..=2).contains(&ends.len()) && ends.iter().all(|end| *end >= 0.0)
            }),
            "slice lists one or two nonnegative numbers"
        ),
        "stroke-profile-positions" => ensure!(
            numbers(value).is_some_and(|fractions| {
                fractions.iter().all(|at| (0.0..=1.0).contains(at))
                    && fractions.windows(2).all(|pair| pair[0] <= pair[1])
            }),
            "stroke-profile-positions lists fractions from 0 to 1 in order"
        ),
        "color" | "background" | "stop-color" => {
            super::sample::parse_colour(value)?;
        }
        "font-family" => ensure!(!value.is_empty(), "font-family must be nonempty"),
        "font-weight" => ensure!(
            value
                .parse::<u16>()
                .is_ok_and(|weight| (1..=1000).contains(&weight)),
            "font-weight must be an integer between 1 and 1000"
        ),
        "x"
        | "y"
        | "x1"
        | "y1"
        | "x2"
        | "y2"
        | "cx"
        | "cy"
        | "anchor-u"
        | "anchor-v"
        | "offset-x"
        | "offset-y"
        | "width"
        | "height"
        | "r"
        | "rx"
        | "ry"
        | "corner-radius"
        | "corner-top-left-radius"
        | "corner-top-right-radius"
        | "corner-bottom-right-radius"
        | "corner-bottom-left-radius"
        | "center-x"
        | "center-y"
        | "zoom"
        | "roll"
        | "meters-per-unit"
        | "position-x"
        | "position-y"
        | "position-z"
        | "rotate-x"
        | "rotate-y"
        | "clip-near"
        | "clip-far"
        | "focal-length-mm"
        | "sensor-width-mm"
        | "f-stop"
        | "focus-distance"
        | "translate-x"
        | "translate-y"
        | "translate-z"
        | "pivot-x"
        | "pivot-y"
        | "scale-x"
        | "scale-y"
        | "skew-x"
        | "rotate"
        | "opacity"
        | "stroke-width"
        | "stroke-miterlimit"
        | "spacing"
        | "size-variation"
        | "angle-variation"
        | "phase"
        | "font-size"
        | "inline-size"
        | "line-height"
        | "sigma"
        | "dx"
        | "dy"
        | "spread"
        | "gain"
        | "offset"
        | "start"
        | "end" => {
            let number = finite(value).with_context(|| format!("invalid {name}"))?;
            ensure!(
                super::sample::valid_scalar(owner, name, number),
                "invalid {name} value {value}"
            );
        }
        _ => (),
    }
    Ok(())
}
