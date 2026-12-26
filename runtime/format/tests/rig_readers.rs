//! Every build uses the Level 1 reader. Pre-rig host fields retain their meanings.
use nothing_format::ncf::{NcfDocument, rig};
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
        "performances/03-helpers.nothing",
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
fn fields_of_performances_and_shaders_remain_host_metadata_on_legacy_owners() -> anyhow::Result<()>
{
    let fields = r#"action="menu" inputs="label" rate="fast" fade-in="yes" fade-out="no" axis="z" name="left hand""#;
    for (id, expected_rig) in [("", false), ("id='body'", true)] {
        let source = format!("<scene><group {id} {fields}/></scene>");
        let doc = NcfDocument::parse("old.nothing", source)?;
        assert_eq!(rig::validate(&doc)?, expected_rig);
        let edit = doc.edit_attributes(&[0], &[("opacity", "0.5")])?;
        assert!(edit.source().contains(fields));
        assert_eq!(rig::validate(&edit)?, expected_rig);
    }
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

#[test]
fn retiming_a_play_preserves_local_keys_and_extends_the_scene() -> anyhow::Result<()> {
    use nothing_format::ncf::{Sample, frame_time, scalar_keyframes, scene_rate};
    let original = case("performances/01-actions.nothing");
    original.validate()?;
    assert_eq!(original.animation_end()?, Some(frame_time(24, 24, 1)));
    let edit = original.edit_attributes(&[0, 1], &[("begin", "1s")])?;
    assert_eq!(edit.source(), original.source().replace("2/3s", "1s"));
    let doc = NcfDocument::parse("retimed.nothing", edit.source().to_owned())?;
    doc.validate()?;
    assert_eq!(doc.animation_end()?, Some(frame_time(32, 24, 1)));
    let xml = doc.xml();
    let root = xml.root_element();
    let rate = scene_rate(root)?.unwrap();
    let mut groups = root.children().filter(|n| n.has_tag_name("group"));
    let bar = groups.next().unwrap();
    for (frame, x) in [(19, 19.), (24, 40.), (27, 100.), (28, 40.), (32, 120.)] {
        let value = Sample {
            time: Some(&frame_time(frame, 24, 1)),
            rate: Some(&rate),
            tracks: None,
        }
        .scalar(bar, "translate-x", Some(0.))?;
        assert_eq!(value, x, "frame {frame}");
    }
    // An unscoped key edit must not silently write scene times as action times.
    assert!(scalar_keyframes(groups.next().unwrap(), "translate-x", &rate).is_err());
    let legacy = NcfDocument::parse(
        "old.nothing",
        r#"<scene frame-rate="24"><group>
        <animate attributeName="translate-x" action="menu">
            <key frame="0" value="0" ease="linear"/><key frame="1" value="5"/>
        </animate></group></scene>"#
            .into(),
    )?;
    legacy.validate()?;
    assert_eq!(legacy.animation_end()?, Some(frame_time(1, 24, 1)));
    Ok(())
}

#[test]
fn interrupted_properties_blend_with_the_running_lower_track() -> anyhow::Result<()> {
    use nothing_format::ncf::{Sample, frame_time, scene_rate};
    let doc = case("performances/04-interruption.nothing");
    doc.validate()?;
    let xml = doc.xml();
    let root = xml.root_element();
    let rate = scene_rate(root)?.unwrap();
    let mut groups = root.children().filter(|n| n.has_tag_name("group"));
    let arm = groups.next().unwrap();
    let fist = groups.next().unwrap();
    for (frame, x, visible) in [
        (3, 3., 0.),
        (4, 4., 1.),
        (5, 18.75, 1.),
        (8, 60., 1.),
        (14, 37., 1.),
        (15, 26.25, 1.),
        (16, 16., 0.),
        (6, 33., 1.),
    ] {
        let time = frame_time(frame, 24, 1);
        let sample = Sample {
            time: Some(&time),
            rate: Some(&rate),
            tracks: None,
        };
        assert_eq!(sample.scalar(arm, "translate-x", Some(0.))?, x);
        assert_eq!(sample.scalar(fist, "opacity", Some(1.))?, visible);
    }
    Ok(())
}
