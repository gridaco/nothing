//! Validation for NCF motion and the N4 painting profile.
use super::{NcfDocument, UnqualifiedAttributes, validation};
use anyhow::{Result, bail, ensure};
use ncf_motion::painted::{self, clip, order};
use roxmltree::Node;

pub use super::is_core_attribute as is_attribute;

/// Validate the document and return whether its picture requires motion sampling.
pub fn validate(doc: &NcfDocument) -> Result<bool> {
    validation::validate(&doc.xml(), doc.path(), None)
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
        "mesh" => painted::check(node).map_err(anyhow::Error::msg)?,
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
    fn mesh_paint_requires_a_relative_still_image() {
        for href in [
            "tex/paper.PNG",
            "tex/paper.webp",
            "../art/face.WeBP",
            "photo.JpG",
            "photo.jpeg",
            "one.GIF",
            "paper.webp.svg",
            "paper.svg",
        ] {
            assert!(validate(&scene(&MESH.replace("tex/paper.PNG", href))).unwrap());
        }
        for href in [
            "/image.png",
            "/image.webp",
            "https://example.org/image.webp",
            "file:image.webp",
            "https://example.org/image.png",
            "file:image.png",
            "paper.webp.bmp",
            "paper.webp?time=3",
            "paper.avif",
            "paper",
        ] {
            let input = scene(&MESH.replace("tex/paper.PNG", href));
            let error = validate(&input).unwrap_err().to_string();
            assert!(error.contains("<mesh>"), "{href}: {error}");
        }
    }

    #[test]
    fn one_mesh_can_supply_mask_coverage() {
        let body = format!("<group><mask type='geometry'>{MESH}</mask></group>");
        let mask = scene(&body);
        mask.validate().unwrap();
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
