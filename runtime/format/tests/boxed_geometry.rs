use anyhow::Result;
use nothing_format::ncf::{NcfDocument, Sample, frame_time, scene_rate};

fn validate(shape: &str) -> Result<NcfDocument> {
    let document = NcfDocument::parse(
        "boxed.nothing",
        format!(
            r#"<scene width="100" height="100" frame-rate="24" xmlns:host="urn:host">{shape}</scene>"#
        ),
    )?;
    document.validate()?;
    Ok(document)
}

#[test]
fn image_scene_preserves_the_given_upper_left_corner_for_odd_dimensions() -> Result<()> {
    let source = nothing_format::ncf::image_scene("mark.png", [-3.25, 9.5], [7, 11]);
    let document = NcfDocument::parse("placed.nothing", source)?;
    document.validate()?;
    let xml = document.xml();
    let shape = xml.root_element().first_element_child().unwrap();
    assert_eq!(shape.attribute("translate-x"), Some("0.25"));
    assert_eq!(shape.attribute("translate-y"), Some("15"));
    let rect = shape.first_element_child().unwrap();
    assert_eq!(rect.attribute("width"), Some("7"));
    assert_eq!(rect.attribute("height"), Some("11"));
    Ok(())
}

#[test]
fn boxed_attributes_use_signed_scalars_and_keep_independent_base_values() -> Result<()> {
    let document = validate(
        r#"<shape><ellipse rx="8" ry="4" anchor-u="-0.5" offset-x="-2" host:cx="metadata">
        <animate attributeName="anchor-u" fill="freeze"><key frame="0" value="1" ease="linear"/><key time="0.5s" value="2"/></animate>
        <animate attributeName="offset-x" fill="freeze"><key frame="0" value="4" ease="linear"/><key frame="12" value="8"/></animate>
        </ellipse></shape>"#,
    )?;
    let xml = document.xml();
    let root = xml.root_element();
    let ellipse = root
        .descendants()
        .find(|n| n.has_tag_name("ellipse"))
        .unwrap();
    let rate = scene_rate(root)?;
    let base = Sample {
        time: None,
        rate: rate.as_ref(),
        tracks: None,
    };
    assert_eq!(base.scalar(ellipse, "anchor-u", Some(0.5))?, -0.5);
    assert_eq!(base.scalar(ellipse, "offset-x", Some(0.0))?, -2.);
    let time = frame_time(6, 24, 1);
    let sampled = Sample {
        time: Some(&time),
        ..base
    };
    assert_eq!(sampled.scalar(ellipse, "anchor-u", Some(0.5))?, 1.5);
    assert_eq!(sampled.scalar(ellipse, "offset-x", Some(0.0))?, 6.);
    Ok(())
}

#[test]
fn strict_validation_diagnoses_legacy_wrong_owner_and_nonfinite_fields() {
    for (source, message) in [
        (
            r#"<shape><rect x="4" width="8" height="8"/></shape>"#,
            "attribute \"x\" does not belong on <rect>",
        ),
        (
            r#"<shape><circle cy="2" r="2"/></shape>"#,
            "attribute \"cy\" does not belong on <circle>",
        ),
        (
            r#"<shape><ellipse rx="2" ry="2"><animate attributeName="cx"><key frame="0" value="4"/></animate></ellipse></shape>"#,
            "invalid animation target ellipse.cx",
        ),
        (
            r#"<shape anchor-u="1"><rect width="8" height="8"/></shape>"#,
            "attribute \"anchor-u\" does not belong on <shape>",
        ),
        (
            r#"<shape><rect width="8" height="8" offset-y="NaN"/></shape>"#,
            "invalid offset-y",
        ),
        (
            r#"<shape><rect width="8" height="8"><animate attributeName="anchor-v"><key frame="0" value="inf" ease="linear"/><key frame="1" value="0"/></animate></rect></shape>"#,
            "invalid anchor-v",
        ),
    ] {
        let error = validate(source).unwrap_err();
        assert!(format!("{error:#}").contains(message), "{error:#}");
    }
}
