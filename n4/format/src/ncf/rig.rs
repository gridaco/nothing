//! Opt-in validation for live rig readers. The ordinary NCF validator always
//! uses the shared vocabulary, including when Cargo unifies feature flags.
use super::{NcfDocument, UnqualifiedAttributes, validation};
use anyhow::{Context, Result, bail, ensure};
use ncf_motion::painted::{self, clip, order};
use roxmltree::Node;
use std::path::Path;

/// Picture-affecting attributes of a document admitted as a rig.
pub fn is_attribute(owner: &str, name: &str) -> bool {
    validation::is_rig_attribute(owner, name)
}

fn uses_motion(node: Node) -> bool {
    match node.tag_name().name() {
        "morph" | "morph-target" | "drive" | "combine" | "ik" | "skin" | "spring" | "pose"
        | "clip" | "input" | "mesh" | "warp" => true,
        "group" if node.has_unqualified_attribute("id") => true,
        "shape" | "sequence" | "group" => node.has_unqualified_attribute("order"),
        "animate" => node.unqualified_attribute("attributeName") == Some("order"),
        _ => false,
    }
}

/// Check a document for the native rig painter. Return whether it needs rig
/// sampling. An ordinary scene retains its existing attribute ownership.
pub fn validate(doc: &NcfDocument) -> Result<bool> {
    let xml = doc.xml();
    let rig = xml.descendants().filter(Node::is_element).any(uses_motion);
    if rig {
        validation::validate_rig(&xml, doc.path())?;
    } else {
        validation::validate(&xml, doc.path(), None)?;
    }
    Ok(rig)
}

fn uses_blend(node: Node, mode: &str) -> bool {
    let default = if node.has_tag_name("group") {
        "pass-through"
    } else {
        "normal"
    };
    node.unqualified_attribute("blend-mode").unwrap_or(default) == mode
        || node.children().any(|track| {
            track.has_tag_name("animate")
                && track.unqualified_attribute("attributeName") == Some("blend-mode")
                && track
                    .children()
                    .any(|key| key.unqualified_attribute("value") == Some(mode))
        })
}

// N4 clips an isolated layer. A backdrop replacement on the owner would
// escape the clip, and a pass-through child would read an empty backdrop.
fn check_clip(owner: Node) -> Result<()> {
    let mut pending = vec![owner];
    while let Some(node) = pending.pop() {
        ensure!(
            !node.children().any(|n| n.has_tag_name("backdrop-filter")),
            "N4 cannot clip a backdrop-filter"
        );
        if node != owner {
            ensure!(
                !uses_blend(node, "multiply") && !uses_blend(node, "screen"),
                "N4 cannot clip a pass-through layer whose children blend with the backdrop"
            );
        }
        let filtered = node
            .children()
            .any(|n| n.has_tag_name("filter") && n.children().any(|child| child.is_element()));
        if !filtered && uses_blend(node, "pass-through") {
            pending.extend(order::members(node));
        }
    }
    Ok(())
}

pub(super) fn validate_node(node: Node) -> Result<()> {
    let kind = node.tag_name().name();
    if matches!(kind, "shape" | "group" | "sequence" | "mesh" | "warp") {
        order::check(node).map_err(anyhow::Error::msg)?;
        ensure!(
            node.children().filter(|n| n.has_tag_name("clip")).count() <= 1,
            "expected at most one clip"
        );
    }
    match kind {
        "shape" | "sequence" if painted::in_warp(node) => {
            bail!("a <{kind}> cannot be inside a <warp>")
        }
        "clip" => {
            clip::check(node).map_err(anyhow::Error::msg)?;
            check_clip(node.parent_element().unwrap())?;
        }
        "mesh" => {
            painted::check(node).map_err(anyhow::Error::msg)?;
            let href = node
                .unqualified_attribute("href")
                .context("missing required attribute href")?;
            let path = Path::new(href);
            ensure!(
                path.is_relative() && !href.contains(':'),
                "a mesh requires a local relative reference"
            );
            ensure!(
                path.extension()
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("png")),
                "a mesh paints a PNG"
            );
            ensure!(
                !node.ancestors().any(|n| n.has_tag_name("plane")),
                "a mesh cannot be inside a plane"
            );
        }
        "warp" => painted::check_warp(node).map_err(anyhow::Error::msg)?,
        "animate" => {
            let parent = node.parent_element().unwrap();
            let owner = parent.tag_name().name();
            let target = node.unqualified_attribute("attributeName").unwrap_or("");
            ensure!(
                match owner {
                    "mesh" => matches!(
                        target,
                        "x" | "y" | "points" | "order" | "opacity" | "blend-mode"
                    ),
                    "warp" => target == "points",
                    "group" => target != "id",
                    "morph" => target == "weight",
                    "ik" => target == "mix",
                    "clip" | "pose" | "input" | "skin" | "drive" | "combine" | "spring"
                    | "morph-target" => false,
                    _ => true,
                },
                "invalid animation target {owner}.{target}"
            );
            if target == "points" && matches!(owner, "mesh" | "warp") {
                painted::check_point_track(node).map_err(anyhow::Error::msg)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const MESH: &str =
        r#"<mesh id="m" href="tex/paper.PNG" points="0,0 8,0 0,8" triangles="0 1 2"/>"#;

    fn scene(body: &str) -> NcfDocument {
        NcfDocument::parse("rig.nothing", format!("<scene>{body}</scene>")).unwrap()
    }

    #[test]
    fn mesh_paint_requires_a_relative_png() {
        assert!(validate(&scene(MESH)).unwrap());
        for href in [
            "/image.png",
            "https://example.org/image.png",
            "file:image.png",
            "paper.svg",
            "paper",
        ] {
            let input = scene(&MESH.replace("tex/paper.PNG", href));
            let error = validate(&input).unwrap_err().to_string();
            assert!(error.contains("<mesh>"), "{href}: {error}");
        }
    }

    #[test]
    fn one_mesh_can_supply_mask_coverage_only_in_the_draft_reader() {
        let body = format!("<group><mask type='geometry'>{MESH}</mask></group>");
        let mask = scene(&body);
        assert!(mask.validate().is_err());
        assert!(validate(&mask).unwrap());
        let two = scene(&body.replace("</mask>", "<shape><circle r='1'/></shape></mask>"));
        let error = validate(&two).unwrap_err().to_string();
        assert!(
            error.contains("<mask>: expected exactly one mask source"),
            "{error}"
        );
    }

    #[test]
    fn mesh_is_checked_before_its_morph_target() {
        let body = r#"<group><morph id="stretch"/>
<mesh href="paper.png" points="0,0 8,0" triangles="0 1 2">
  <morph-target morph="stretch" points="0,0 16,0 0,8"/>
</mesh></group>"#;
        let error = validate(&scene(body)).unwrap_err().to_string();
        assert!(
            error.contains("2:1: <mesh>: a mesh needs at least three points"),
            "{error}"
        );
    }

    #[test]
    fn clips_cannot_isolate_a_backdrop_read() {
        let blur = "<backdrop-filter><blur sigma='1'/></backdrop-filter>";
        let clip = "<clip by='m'/>";
        let backdrop = format!("<shape><circle r='2'/>{blur}");
        let direct = scene(&format!("{MESH}{backdrop}{clip}</shape>"));
        let error = validate(&direct).unwrap_err().to_string();
        assert!(
            error.contains("<clip>: N4 cannot clip a backdrop-filter"),
            "{error}"
        );
        for child in [
            format!("{backdrop}</shape>"),
            "<shape blend-mode='screen'><circle r='1'/></shape>".into(),
        ] {
            let body = format!("{MESH}<group>{clip}<group>{child}</group></group>");
            let error = validate(&scene(&body)).unwrap_err().to_string();
            assert!(error.contains("<clip>: N4 cannot clip"), "{error}");
            let isolated = body.replacen("<group>", "<group blend-mode='normal'>", 1);
            assert!(validate(&scene(&isolated)).unwrap());
        }
    }
}
