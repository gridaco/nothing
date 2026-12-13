//! Every build uses the Level 1 reader. Pre-rig host fields retain their meanings.
use n4_format::ncf::{NcfDocument, rig};
use std::path::Path;

fn case(name: &str) -> NcfDocument {
    NcfDocument::open(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance")
            .join(name),
    )
    .unwrap()
}

#[test]
fn the_default_reader_validates_each_motion_chapter() {
    for name in [
        "shape-keys/01-weights.nothing",
        "skinning/01-bend.nothing",
        "correctives/01-angle.nothing",
        "poses/01-fade.nothing",
        "physics/01-step.nothing",
        "parameters/01-host.nothing",
        "clips/01-across-warps.nothing",
        "ik/01-reach.nothing",
        "springs/01-step.nothing",
        "draw-order/01-sandwich.nothing",
        "painted-meshes/01-triangles.nothing",
    ] {
        let doc = case(name);
        doc.validate().unwrap();
        assert!(rig::validate(&doc).unwrap(), "{name}");
    }
    assert!(!rig::validate(&case("rectangle.nothing")).unwrap());
}

#[test]
fn host_fields_survive_an_unrelated_edit() -> anyhow::Result<()> {
    let src = r#"<scene xmlns:h="urn:host"><group h:id='tag' order="top">
      <shape morph="wide" weight="regular" at="noon" scale="fit">
        <circle r="3"/>
      </shape>
    </group></scene>"#;
    let doc = NcfDocument::parse("old.nothing", src.into())?;
    doc.validate()?;
    assert!(!rig::validate(&doc)?);
    let edit = doc.edit_attributes(&[0, 0, 0], &[("r", "7")])?;
    edit.validate()?;
    assert_eq!(edit.source(), src.replace("r=\"3\"", "r=\"7\""));
    // A named group activates rig semantics for the whole document.
    let rig_doc = doc.edit_attributes(&[0], &[("id", "body")])?;
    let error = rig_doc.validate().unwrap_err();
    assert!(error.to_string().contains("order"), "{error:#}");
    Ok(())
}

#[test]
fn rig_syntax_enforces_ownership_and_resolves_names() -> anyhow::Result<()> {
    let doc = |attrs: &str| {
        NcfDocument::parse(
            "actor.nothing",
            format!(
                r#"<scene xmlns:h="urn:host"><group><morph id="turn"/>
              <shape {attrs}><circle r="3"/></shape>
            </group></scene>"#
            ),
        )
    };
    doc("h:morph='tag' h:at='noon' h:weight='bold' h:order='last'")?.validate()?;
    for name in ["morph", "at", "weight", "bones", "max"] {
        let error = doc(&format!("{name}='tag'"))?.validate().unwrap_err();
        let message = format!("{error:#}");
        assert!(
            message.contains("actor.nothing:2:") && message.contains(name),
            "{message}"
        );
    }
    let missing = case("shape-keys/01-weights.nothing")
        .edit_attributes(&[0, 1, 0, 0], &[("morph", "absent")])?;
    let error = missing.validate().unwrap_err();
    let message = format!("{error:#}");
    assert!(
        message.contains("01-weights.nothing:") && message.contains("absent"),
        "{message}"
    );
    Ok(())
}

#[test]
fn studio_payloads_cannot_activate_motion_on_the_surrounding_scene() -> anyhow::Result<()> {
    let doc = NcfDocument::parse(
        "studio.nothing",
        r#"<scene xmlns:h="urn:host"><group order="metadata"/>
          <h:studio><group id="branch"/><spring/></h:studio>
        </scene>"#
            .into(),
    )?;
    doc.validate_with_root_extension("urn:host", "studio")?;
    assert!(doc.validate().is_err());
    let mixed = doc.edit_attributes(&[0], &[("id", "body")])?;
    assert!(
        mixed
            .validate_with_root_extension("urn:host", "studio")
            .is_err()
    );
    case("shape-keys/01-weights.nothing").validate_with_root_extension("urn:host", "studio")?;
    Ok(())
}
