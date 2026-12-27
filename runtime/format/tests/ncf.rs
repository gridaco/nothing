use nothing_format::ncf::{
    CameraView, NcfDocument, Sample, frame_time, frames_covering, node_at, placement, scene_rate,
    seconds,
};
use std::path::Path;

/// The editor asks once for each selected layer. Reading a large scene that
/// often would hold up every step of a drag.
#[test]
fn a_document_reads_its_source_only_once() -> anyhow::Result<()> {
    let doc = NcfDocument::parse("once.nothing", "<scene><group/><shape/></scene>".into())?;
    let copy = doc.clone();
    assert!([&doc, &copy].map(|doc| std::ptr::eq(doc.xml(), copy.xml())) == [true; 2]);

    let edited = doc.edit_attributes(&[1], &[("rotate", "5")])?;
    assert_eq!(
        edited.source(),
        r#"<scene><group/><shape rotate="5"/></scene>"#
    );
    for (doc, turned) in [(&doc, None), (&copy, None), (&edited, Some("5"))] {
        assert_eq!(node_at(doc.xml(), &[1])?.attribute("rotate"), turned);
    }
    Ok(())
}

#[test]
fn source_and_backdrop_blur_keep_separate_values_and_keys() -> anyhow::Result<()> {
    let source = r#"<scene xmlns:host='urn:host' frame-rate='24'>
  <shape>
    <rect width='8' height='8'/>
    <filter><blur sigma='2.00'/></filter>
    <!-- The backdrop has its own chain and authored clock. -->
    <backdrop-filter host:label='Glass &amp; ink'>
      <blur sigma='2.00'>
        <animate attributeName='sigma' fill='freeze'>
          <key frame='0' value='1' ease='linear'/>
          <key time='1/2s' value='5'/>
        </animate>
      </blur>
    </backdrop-filter>
  </shape>
  <group>
    <backdrop-filter><blur/></backdrop-filter>
    <mask type='geometry'><shape><rect width='2' height='2'/></shape></mask>
  </group>
  <sequence begin='0f' dur='12f' source-start='0s'>
    <backdrop-filter><blur sigma='1'/></backdrop-filter>
    <mask type='geometry'><shape><rect width='2' height='2'/></shape></mask>
    <shape><rect width='2' height='2'/></shape>
  </sequence>
</scene>"#;
    let doc = NcfDocument::parse("glass.nothing", source.into())?;
    doc.validate()?;
    assert_eq!(doc.source(), source);
    assert_eq!(
        doc.edit_attributes(&[0, 2, 0], &[("sigma", "2.00")])?
            .source(),
        source
    );
    let edited = doc.edit_attributes(&[0, 2, 0, 0, 1], &[("value", "7")])?;
    edited.validate()?;
    assert_eq!(edited.source(), source.replace("value='5'", "value='7'"));

    let xml = edited.xml();
    let rate = edited.frame_rate()?.unwrap();
    let time = seconds("1/4s")?;
    let sample = Sample {
        rate: Some(&rate),
        time: Some(&time),
        tracks: None,
    };
    assert_eq!(
        sample.scalar(node_at(xml, &[0, 1, 0])?, "sigma", Some(0.))?,
        2.
    );
    assert_eq!(
        sample.scalar(node_at(xml, &[0, 2, 0])?, "sigma", Some(0.))?,
        4.
    );
    Ok(())
}

#[test]
fn backdrop_blur_uses_one_chain_and_has_explicit_coverage_without_geometry() -> anyhow::Result<()> {
    for (body, expected) in [
        (
            "<backdrop-filter><blur/></backdrop-filter>",
            "unexpected element <backdrop-filter> under <scene>",
        ),
        (
            "<shape><rect width='1' height='1'/><backdrop-filter/></shape>",
            "expected one backdrop blur",
        ),
        (
            "<shape><rect width='1' height='1'/><backdrop-filter><blur/><blur/></backdrop-filter></shape>",
            "expected one backdrop blur",
        ),
        (
            "<shape><rect width='1' height='1'/><backdrop-filter><blur sigma='-1'/></backdrop-filter></shape>",
            "invalid sigma",
        ),
        (
            "<shape><rect width='1' height='1'/><backdrop-filter><blur/><drop-shadow color='#000000FF'/></backdrop-filter></shape>",
            "unexpected element <drop-shadow> under <backdrop-filter>",
        ),
        (
            "<shape><rect width='1' height='1'/><backdrop-filter><blur/></backdrop-filter><backdrop-filter><blur/></backdrop-filter></shape>",
            "expected at most one backdrop-filter",
        ),
        (
            "<group><backdrop-filter><blur/></backdrop-filter></group>",
            "a group with a backdrop-filter requires a mask",
        ),
        (
            "<sequence begin='0f' dur='1f' source-start='0s'><backdrop-filter><blur/></backdrop-filter></sequence>",
            "a sequence with a backdrop-filter requires a mask",
        ),
    ] {
        let source = format!("<scene frame-rate='24'>{body}</scene>");
        let document = NcfDocument::parse("glass.nothing", source)?;
        let error = format!("{:#}", document.validate().unwrap_err());
        assert!(
            error.contains(expected),
            "expected {expected:?} in {error:?}"
        );
    }
    Ok(())
}

#[test]
fn camera_views_inherit_the_resolved_viewport_and_sample_in_the_scene_clock() -> anyhow::Result<()>
{
    let source = r#"<scene frame-rate='24' camera='wide'>
  <camera id='wide'/>
  <camera id='close-up' center-x='18' roll='-25'>
    <animate attributeName='zoom' fill='freeze'>
      <key frame='0' value='1' ease='linear'/>
      <key frame='24' value='3'/>
    </animate>
  </camera>
  <animate attributeName='camera' fill='freeze'>
    <key frame='0' value='wide' ease='hold'/>
    <key frame='12' value='close-up'/>
  </animate>
</scene>"#;
    let document = NcfDocument::parse("cameras.nothing", source.into())?;
    document.validate()?;
    let xml = document.xml();
    let scene = xml.root_element();
    let rate = document.frame_rate()?.unwrap();
    let camera = |frame| {
        Sample {
            rate: Some(&rate),
            time: Some(&frame_time(frame, 24, 1)),
            tracks: None,
        }
        .camera(scene, [80.0, 60.0])
    };
    assert_eq!(
        camera(11)?,
        Some(CameraView {
            center: [40.0, 30.0],
            zoom: 1.0,
            roll: 0.0,
        })
    );
    assert_eq!(
        camera(12)?,
        Some(CameraView {
            center: [18.0, 30.0],
            zoom: 2.0,
            roll: -25.0,
        })
    );
    assert_eq!(camera(24)?.unwrap().zoom, 3.0);
    Ok(())
}

#[test]
fn camera_declarations_and_each_selection_are_validated() -> anyhow::Result<()> {
    for (source, expected) in [
        ("<scene><camera/></scene>", "missing required attribute id"),
        (
            "<scene camera='A'><camera id='A'/><camera id='A'/></scene>",
            "duplicate camera ID",
        ),
        (
            "<scene><camera id='A'/></scene>",
            "missing scene camera selector",
        ),
        (
            "<scene camera='a'><camera id='A'/></scene>",
            "unknown camera",
        ),
        ("<scene camera='A'/>", "unknown camera"),
        (
            "<scene camera='A'><camera id='A!' /></scene>",
            "invalid camera ID",
        ),
        (
            "<scene camera='A'><camera id='A' zoom='0'/></scene>",
            "invalid zoom",
        ),
        (
            "<scene camera='A'><camera id='A' center-x='NaN'/></scene>",
            "invalid center-x",
        ),
        (
            "<scene frame-rate='24' camera='A'><camera id='A'/><animate attributeName='camera'><key frame='0' value='A' ease='hold'/><key frame='4' value='missing'/></animate></scene>",
            "unknown camera",
        ),
        (
            "<scene frame-rate='24' camera='A'><camera id='A'/><animate attributeName='camera'><key frame='0' value='A' ease='linear'/><key frame='4' value='A'/></animate></scene>",
            "discrete camera requires hold easing",
        ),
        (
            "<scene frame-rate='24' camera='A'><camera id='A'><animate attributeName='zoom'><key frame='0' value='1' ease='linear'/><key frame='4' value='-1'/></animate></camera></scene>",
            "invalid zoom",
        ),
        (
            "<scene frame-rate='24' camera='A'><camera id='A'><animate attributeName='id'><key frame='0' value='A' ease='hold'/><key frame='4' value='B'/></animate></camera></scene>",
            "invalid animation target camera.id",
        ),
    ] {
        let document = NcfDocument::parse("cameras.nothing", source.into())?;
        let actual = format!("{:#}", document.validate().unwrap_err());
        assert!(
            actual.contains(expected),
            "expected {expected:?} in {actual:?}"
        );
    }
    Ok(())
}

#[test]
fn perspective_scene_validates_the_focus_pull_fixture() -> anyhow::Result<()> {
    let source = include_str!("../../../ncf/conformance/cameras/perspective-focus.nothing");
    NcfDocument::parse("perspective-focus.nothing", source.into())?.validate()
}

#[test]
fn perspective_validation_checks_field_ownership_and_optics() -> anyhow::Result<()> {
    for (camera, expected) in [
        ("projection='orthographic'", "invalid projection"),
        (
            "focus-distance='1000'",
            "focus-distance requires a perspective camera",
        ),
        (
            "projection='perspective' zoom='2'",
            "zoom requires a 2D camera",
        ),
        (
            "projection='perspective' focal-length-mm='0'",
            "invalid focal-length-mm",
        ),
        (
            "projection='perspective' sensor-width-mm='-2'",
            "invalid sensor-width-mm",
        ),
        (
            "projection='perspective' focus-distance='0'",
            "invalid focus-distance",
        ),
        (
            "projection='perspective' clip-near='0'",
            "invalid clip-near",
        ),
        (
            "projection='perspective' clip-near='1' clip-far='1'",
            "clip-far must exceed clip-near",
        ),
        ("projection='perspective' f-stop='-2'", "invalid f-stop"),
    ] {
        let source = format!("<scene camera='shot'><camera id='shot' {camera}/></scene>");
        let document = NcfDocument::parse("optics.nothing", source)?;
        let actual = format!("{:#}", document.validate().unwrap_err());
        assert!(
            actual.contains(expected),
            "expected {expected:?} in {actual:?}"
        );
    }
    for (source, expected) in [
        (
            "<scene camera='shot' meters-per-unit='0'><camera id='shot' projection='perspective'/></scene>",
            "invalid meters-per-unit",
        ),
        (
            "<scene meters-per-unit='0.001'/>",
            "meters-per-unit requires a perspective scene",
        ),
        (
            "<scene camera='shot'><camera id='shot' projection='perspective'/><camera id='wide'/></scene>",
            "cannot mix 2D and perspective",
        ),
        (
            "<scene><plane/></scene>",
            "a plane requires a perspective camera",
        ),
        (
            "<scene camera='shot'><camera id='shot' projection='perspective'/><shape><rect width='1' height='1'/></shape></scene>",
            "perspective artwork must belong to a plane",
        ),
        (
            "<scene camera='shot' frame-rate='24'><camera id='shot' projection='perspective'><animate attributeName='projection'><key frame='0' value='perspective' ease='hold'/><key frame='4' value='2d'/></animate></camera></scene>",
            "invalid animation target camera.projection",
        ),
        (
            "<scene camera='shot' frame-rate='24'><camera id='shot' projection='perspective'/><animate attributeName='meters-per-unit'><key frame='0' value='0.001' ease='linear'/><key frame='4' value='0.002'/></animate></scene>",
            "invalid animation target scene.meters-per-unit",
        ),
        (
            "<scene camera='shot' frame-rate='24'><camera id='shot'><animate attributeName='focus-distance'><key frame='0' value='1000' ease='linear'/><key frame='4' value='1300'/></animate></camera></scene>",
            "focus-distance requires a perspective camera",
        ),
    ] {
        let document = NcfDocument::parse("optics.nothing", source.into())?;
        let actual = format!("{:#}", document.validate().unwrap_err());
        assert!(
            actual.contains(expected),
            "expected {expected:?} in {actual:?}"
        );
    }
    Ok(())
}

#[test]
fn a_mixed_zero_f_stop_segment_requires_hold_in_either_direction() -> anyhow::Result<()> {
    for (from, to) in [(0.0, 2.8), (2.8, 0.0)] {
        let source = format!(
            "<scene camera='shot' frame-rate='24'><camera id='shot' projection='perspective'>
               <animate attributeName='f-stop'>
                 <key frame='0' value='{from}' ease='linear'/>
                 <key frame='4' value='{to}'/>
               </animate>
             </camera></scene>"
        );
        let held = source.replace("linear", "hold");
        let document = NcfDocument::parse("optics.nothing", source)?;
        let actual = format!("{:#}", document.validate().unwrap_err());
        assert!(
            actual.contains("a segment between zero and positive f-stop requires hold easing"),
            "{actual}"
        );
        NcfDocument::parse("optics.nothing", held)?.validate()?;
    }
    Ok(())
}

#[test]
fn the_canonical_rectangle_keeps_every_unedited_byte() -> anyhow::Result<()> {
    let source = include_str!("../../../ncf/conformance/rectangle.nothing");
    let rectangle = NcfDocument::parse("rectangle.nothing", source.into())?;
    rectangle.validate()?;
    assert_eq!(rectangle.viewport()?, Some([64.0, 64.0]));
    assert_eq!(rectangle.source().as_bytes(), source.as_bytes());
    assert_eq!(
        rectangle
            .edit_attributes(&[0, 0], &[("width", "40")])?
            .source(),
        source
    );
    assert_eq!(
        rectangle
            .edit_attributes(&[0, 0], &[("width", "44")])?
            .source(),
        source.replace("width='40'", "width='44'"),
    );
    Ok(())
}

#[test]
fn deep_scene_uses_only_unqualified_attributes_for_sampling_and_edits() -> anyhow::Result<()> {
    let source = format!(
        "<scene xmlns:h='urn:host' h:width='12' width='64' height='32'>{}\
         <shape><rect h:width='7' width='9' height='5'/></shape>{}</scene>",
        "<group>".repeat(8192),
        "</group>".repeat(8192),
    );
    let doc = NcfDocument::parse("deep.nothing", source.clone())?;
    doc.validate()?;
    doc.validate_with_root_extension("urn:host", "studio")?;
    assert_eq!(doc.viewport()?, Some([64., 32.]));
    let xml = doc.xml();
    let rect = xml
        .descendants()
        .find(|node| node.has_tag_name("rect"))
        .unwrap();
    let sample = Sample {
        time: None,
        rate: None,
        tracks: None,
    };
    assert_eq!(sample.scalar(rect, "width", None)?, 9.);
    let edited = doc.replace_attribute(rect.range().start, "width", "10")?;
    assert_eq!(edited.source(), source.replace("width='9'", "width='10'"));
    let missing = NcfDocument::parse("missing.nothing", source.replace(" width='9'", ""))?;
    assert!(missing.validate().is_err());
    Ok(())
}

#[test]
fn edits_keep_opaque_namespaced_attributes_comments_and_line_endings() -> anyhow::Result<()> {
    let source = concat!(
        "<scene xmlns:host='urn:host' width='64' height='64'>\r\n",
        "  <!-- <rect width='32'/> -->\r\n",
        "  <shape label = 'A &amp; B' host:translate-x='7'>\r\n",
        "    <rect host:width='32' width='32' height='32' />\r\n",
        "  </shape>\r\n",
        "  <shape><text font-family='Bound' font-size='12'>A &amp; B<!-- comment --></text></shape>\r\n",
        "</scene>\r\n",
    );
    let doc = NcfDocument::parse("title.nothing", source.into())?;
    doc.validate()?;
    let edit = doc.edit_attributes(&[0, 0], &[("width", "42")])?;
    let edit = edit.edit_attributes(&[0], &[("translate-x", "10")])?;
    let edit = edit.edit_copy(&[1, 0], "C < D & E")?;
    assert_eq!(
        edit.source(),
        source
            .replace("host:width='32' width='32'", "host:width='32' width='42'")
            .replace(
                "host:translate-x='7'",
                "host:translate-x='7' translate-x=\"10\""
            )
            .replace("A &amp; B<!--", "C &lt; D &amp; E<!--")
    );
    edit.validate()?;
    Ok(())
}

#[test]
fn unsupported_content_stays_addressable_and_reports_its_owner() -> anyhow::Result<()> {
    let source = "<scene>\n  <future/>\n  <shape><rect width='1' height='1'/></shape>\n</scene>";
    let doc = NcfDocument::parse("future.nothing", source.into())?;
    let error = format!("{:#}", doc.validate().unwrap_err());
    assert!(error.contains("future.nothing:2:3 <future>"), "{error}");
    let edit = doc.edit_attributes(&[1, 0], &[("height", "2")])?;
    assert_eq!(edit.source(), source.replace("height='1'", "height='2'"));
    Ok(())
}

#[test]
fn a_reference_begins_at_the_file_that_declares_it() -> anyhow::Result<()> {
    let folder = Path::new("films").join("one");
    let document = NcfDocument::parse(folder.join("main.nothing"), "<scene/>".to_owned())?;
    for href in ["./child.nothing", "child.nothing", "../two/child.nothing"] {
        assert_eq!(document.resolve_reference(href)?, folder.join(href));
    }
    let mut elsewhere = vec!["", "/child.nothing", "https://example.com/child.nothing"];
    if cfg!(windows) {
        elsewhere.extend([r"\child.nothing", r"C:\child.nothing", "C:child.nothing"]);
    }
    for href in elsewhere {
        let error = document.resolve_reference(href).unwrap_err().to_string();
        assert!(
            error.contains("expected a relative source reference"),
            "{error}"
        );
    }
    Ok(())
}

#[test]
fn the_source_declares_utf8_xml_1_0() -> anyhow::Result<()> {
    let source = "\u{feff}<?xml version='1.0' encoding='utf-8'?><scene/>";
    let doc = NcfDocument::parse("scene.nothing", source.into())?;
    assert_eq!(doc.source(), source);
    for alternate in [
        source.replace("1.0", "1.1"),
        source.replace("utf-8", "utf-16"),
    ] {
        assert!(NcfDocument::parse("scene.nothing", alternate).is_err());
    }
    Ok(())
}

#[test]
fn text_edits_preserve_adjacent_trivia_and_decode_cdata() -> anyhow::Result<()> {
    let source = "<scene><shape><text font-family='Bound' font-size='12'><![CDATA[A]]><!-- comment --></text></shape></scene>";
    let doc = NcfDocument::parse("text.nothing", source.into())?;
    let edited = doc.edit_copy(&[0, 0], "B]]>C")?;
    assert_eq!(
        edited.source(),
        source.replace("<![CDATA[A]]>", "<![CDATA[B]]]]><![CDATA[>C]]>")
    );
    let xml = edited.xml();
    assert_eq!(node_at(xml, &[0, 0])?.text(), Some("B]]>C"));
    let mixed_source = source.replace("<![CDATA[A]]>", "A<![CDATA[B]]>");
    let mixed = NcfDocument::parse("text.nothing", mixed_source.clone())?;
    assert_eq!(
        mixed.edit_copy(&[0, 0], "C")?.source(),
        mixed_source.replace("A<![CDATA[B]]>", "C")
    );
    Ok(())
}

#[test]
fn exact_time_maps_nested_cuts_and_keeps_each_authored_unit() -> anyhow::Result<()> {
    let source = r#"<scene frame-rate="30000/1001">
  <group>
    <sequence begin='1f' dur='1/4s' source-start='0.5s'>
      <sequence begin='15f' dur='3f' source-start='1/48000s'/>
    </sequence>
    <sequence begin='1s' dur='2f' source-start='0s'/>
  </group>
</scene>"#;
    let doc = NcfDocument::parse("master.nothing", source.into())?;
    doc.validate()?;
    let xml = doc.xml();
    let rate = scene_rate(xml.root_element())?.unwrap();
    let outer = placement(node_at(xml, &[0, 0])?, &rate)?;
    let inner = placement(node_at(xml, &[0, 0, 0])?, &rate)?;
    let instant = frame_time(2, 30000, 1001);
    assert_eq!(outer.source_at(&instant), Some(seconds("16001/30000s")?));
    assert_eq!(
        inner.source_at(&outer.source_at(&instant).unwrap()),
        Some(seconds("2631/80000s")?)
    );
    let outer_end = &outer.begin + &outer.duration;
    assert_eq!(outer.source_at(&outer_end), None);
    let end = doc.duration()?.unwrap();
    assert_eq!(end, seconds("16001/15000s")?);
    assert_eq!(frames_covering(&end, &rate)?, 32);
    assert_eq!(
        doc.edit_placement_time(&[0, 0], "begin", &frame_time(2, 30000, 1001))?
            .source(),
        source.replace("begin='1f'", "begin='2f'")
    );
    assert_eq!(
        doc.edit_placement_time(&[0, 0], "source-start", &seconds("3/4s")?)?
            .source(),
        source.replace("source-start='0.5s'", "source-start='3/4s'")
    );
    assert!(
        doc.edit_placement_time(&[0, 0], "begin", &seconds("1/48000s")?)
            .is_err()
    );
    Ok(())
}

#[test]
fn animation_uses_exact_repeat_boundaries_and_releases_to_an_earlier_track() -> anyhow::Result<()> {
    let doc = NcfDocument::parse(
        "keys.nothing",
        r#"
<scene frame-rate="24">
  <shape translate-x="2">
    <rect width="4" height="4"/>
    <animate attributeName="translate-x" fill="freeze">
      <key frame="0" value="10" ease="linear"/>
      <key frame="12" value="20"/>
    </animate>
    <animate attributeName="translate-x" repeatCount="2">
      <key time="0.25s" value="100" ease="hold"/>
      <key frame="12" value="200"/>
    </animate>
  </shape>
</scene>"#
            .into(),
    )?;
    doc.validate()?;
    let tree = doc.xml();
    let rate = doc.frame_rate()?.unwrap();
    let shape = node_at(tree, &[0])?;
    let at = |t: &str| {
        let moment = seconds(t)?;
        Sample {
            time: Some(&moment),
            rate: Some(&rate),
            tracks: None,
        }
        .scalar(shape, "translate-x", None)
    };
    assert_eq!(at("-.1s")?, 2.0);
    assert_eq!(at(".125s")?, 12.5);
    assert_eq!(at(".25s")?, 100.0);
    assert_eq!(at(".5s")?, 100.0);
    assert_eq!(at(".75s")?, 20.0);
    assert_eq!(doc.animation_end()?, Some(seconds(".75s")?));
    Ok(())
}

#[test]
fn scalar_animation_edits_keep_other_source_and_each_authored_time_unit() -> anyhow::Result<()> {
    use nothing_format::{model::Easing, ncf::ScalarAnimationEdit};
    let source = concat!(
        "<scene frame-rate='24' xmlns:meta='urn:example'>\r\n",
        "  <shape opacity='0.20' meta:label='keep &amp; safe'>\r\n",
        "    <rect width='30' height='10'/>\r\n",
        "    <animate attributeName='opacity' fill='freeze' meta:label='curve'>\r\n",
        "      <key frame='0' value='0.20' ease='linear'/>\r\n",
        "      <!-- Kept between the authored keys. -->\r\n",
        "      <key time='0.25s' value='0.5' ease='hold' meta:label='moving'/>\r\n",
        "      <key frame='24' value='0.8'/>\r\n",
        "    </animate>\r\n",
        "  </shape>\r\n",
        "</scene>\r\n",
    );
    let doc = NcfDocument::parse("shape.nothing", source.into())?;
    let rate = doc.frame_rate()?.unwrap();
    let edit = |doc: &NcfDocument, edit| doc.edit_scalar_animation(&[0], "opacity", &rate, edit);
    let set = edit(
        &doc,
        ScalarAnimationEdit::Set {
            at: seconds("0.25s")?,
            value: 0.7,
        },
    )?;
    assert_eq!(set.source(), source.replace("value='0.5'", "value='0.7'"));
    let eased = edit(
        &set,
        ScalarAnimationEdit::Ease {
            at: seconds("0.25s")?,
            easing: Easing::Linear,
        },
    )?;
    assert_eq!(
        eased.source(),
        set.source().replace("ease='hold'", "ease='linear'")
    );
    let moved = edit(
        &eased,
        ScalarAnimationEdit::Move {
            from: seconds("0.25s")?,
            to: seconds("1.25s")?,
        },
    )?;
    let text = moved.source();
    let terminal = text
        .find("<key time='5/4s' value='0.7' meta:label='moving'/>")
        .unwrap();
    let former_terminal = text
        .find("<key frame='24' value='0.8' ease=\"linear\"/>")
        .unwrap();
    assert!(former_terminal < terminal);
    assert!(text.contains("<!-- Kept between the authored keys. -->\r\n"));
    assert!(text.contains("meta:label='keep &amp; safe'>\r\n    <rect width='30' height='10'/>"));
    assert!(
        edit(
            &moved,
            ScalarAnimationEdit::Move {
                from: seconds("1s")?,
                to: seconds("1/7s")?
            }
        )
        .is_err()
    );
    let sampled = edit(
        &moved,
        ScalarAnimationEdit::Set {
            at: seconds("1/7s")?,
            value: 0.3,
        },
    )?;
    assert!(
        sampled
            .source()
            .contains("<key time=\"1/7s\" value=\"0.3\" ease=\"linear\"/>")
    );
    Ok(())
}

#[test]
fn a_new_scalar_track_gives_untimed_art_its_project_frame_rate() -> anyhow::Result<()> {
    use nothing_format::ncf::ScalarAnimationEdit;
    let doc = NcfDocument::parse(
        "shape.nothing",
        "<scene><shape><rect width='20' height='8'/></shape></scene>".into(),
    )?;
    let rate = frame_time(1, 1001, 30000);
    let enabled = doc.edit_scalar_animation(
        &[0, 0],
        "width",
        &rate,
        ScalarAnimationEdit::Enable {
            at: frame_time(3, 30000, 1001),
            companion: frame_time(4, 30000, 1001),
            value: 20.,
        },
    )?;
    assert!(
        enabled
            .source()
            .contains("<scene frame-rate=\"30000/1001\">")
    );
    assert!(
        enabled
            .source()
            .contains("<rect width='20' height='8'><animate")
    );
    assert!(
        enabled
            .source()
            .contains("<key frame=\"3\" value=\"20\" ease=\"linear\"/>")
    );
    assert!(enabled.source().contains("<key frame=\"4\" value=\"20\"/>"));
    let flattened = enabled.edit_scalar_animation(
        &[0, 0],
        "width",
        &rate,
        ScalarAnimationEdit::Remove(frame_time(4, 30000, 1001)),
    )?;
    assert!(
        flattened
            .source()
            .contains("<rect width='20' height='8'></rect>")
    );
    Ok(())
}

#[test]
fn drawable_blend_modes_follow_owner_and_hold_rules() -> anyhow::Result<()> {
    let source = r#"<scene frame-rate="24" xmlns:host="urn:host">
  <group blend-mode='pass-through' host:blend-mode='host-mode'>
    <shape blend-mode="screen">
      <rect width="4" height="4"/>
      <animate attributeName="blend-mode">
        <key frame="0" value="normal" ease="hold"/>
        <key frame="1" value="multiply"/>
      </animate>
    </shape>
  </group>
  <sequence blend-mode="multiply" begin="0f" dur="2f" source-start="0s">
    <shape blend-mode="pass-through"><rect width="4" height="4"/></shape>
  </sequence>
</scene>"#;
    let check = |source: &str| NcfDocument::parse("blend.nothing", source.into())?.validate();
    let doc = NcfDocument::parse("blend.nothing", source.into())?;
    doc.validate()?;
    assert_eq!(
        doc.edit_attributes(&[0], &[("blend-mode", "normal")])?
            .source(),
        source.replace("blend-mode='pass-through'", "blend-mode='normal'")
    );
    assert!(check(&source.replace("ease=\"hold\"", "ease=\"linear\"")).is_err());
    assert!(
        check(&source.replace(
            "<sequence blend-mode=\"multiply\"",
            "<sequence blend-mode=\"pass-through\""
        ))
        .is_err()
    );
    assert!(
        check(&source.replace(
            "<rect width=\"4\" height=\"4\"/>",
            "<rect width=\"4\" height=\"4\"/><fill><paint blend-mode=\"pass-through\"><solid color=\"#FFFFFFFF\"/></paint></fill>"
        ))
        .is_err()
    );
    Ok(())
}

#[test]
fn path_fill_rule_edits_preserve_the_curve_and_host_attributes() -> anyhow::Result<()> {
    let source = r#"<scene xmlns:h="urn:test"><shape><path h:label='Ring' d='M0 0H4V4Z' fill-rule='nonzero'/></shape></scene>"#;
    let doc = NcfDocument::parse("ring.nothing", source.into())?;
    doc.validate()?;
    let edited = doc.edit_attributes(&[0, 0], &[("fill-rule", "evenodd")])?;
    edited.validate()?;
    assert_eq!(edited.source(), source.replace("nonzero", "evenodd"));
    for invalid in [
        source.replace("nonzero", "parity"),
        source.replace("<shape>", "<shape fill-rule='evenodd'>"),
    ] {
        assert!(
            NcfDocument::parse("ring.nothing", invalid)?
                .validate()
                .is_err()
        );
    }
    Ok(())
}

#[test]
fn path_keys_morph_compatible_commands_and_hold_a_different_structure() -> anyhow::Result<()> {
    let base = "M8,8h2";
    let first = "M0,0 2,4a6,2 0 00 8,0z";
    let second = "M2 2L4 8a8 4 30 11 4 6Z";
    let last = "M12 2H20V8Z";
    let source = format!(
        "<scene frame-rate='24'><shape><path d='{base}'>
          <animate attributeName='d' fill='freeze'>
            <key frame='6' value='{first}' ease='linear'/>
            <key time='5/4s' value='{second}' ease='hold'/>
            <key frame='42' value='{last}'/>
          </animate></path></shape></scene>"
    );
    let doc = NcfDocument::parse("morph.nothing", source)?;
    doc.validate()?;
    let xml = doc.xml();
    let path = node_at(xml, &[0, 0])?;
    let rate = doc.frame_rate()?.unwrap();
    let at = |t: &str| {
        Sample {
            time: Some(&seconds(t)?),
            rate: Some(&rate),
            tracks: None,
        }
        .path_data(path)
    };
    for (time, expected) in [
        ("0s", base),
        ("1/4s", first),
        ("5/4s", second),
        ("3/2s", second),
        ("7/4s", last),
        ("2s", last),
    ] {
        assert_eq!(at(time)?, expected, "at {time}");
    }
    // The implicit line after the move matches L. Either nonzero arc flag is true.
    assert_eq!(
        path_commands(&at("3/4s")?)?,
        path_commands("M1 1L3 6a7 3 15 1 1 6 3Z")?,
    );
    Ok(())
}

#[test]
fn path_spline_uses_the_eased_fraction_on_each_repeat() -> anyhow::Result<()> {
    let doc = NcfDocument::parse(
        "repeat.nothing",
        "<scene frame-rate='24'><shape><path d='M2 2h4'>
          <animate attributeName='d' repeatCount='2' fill='remove'>
            <key frame='0' value='M0 0L0 8' ease='spline' keySplines='0.25 0 0.75 0'/>
            <key time='1s' value='M0 0L64 8'/>
          </animate></path></shape></scene>"
            .into(),
    )?;
    doc.validate()?;
    let xml = doc.xml();
    let path = node_at(xml, &[0, 0])?;
    let rate = doc.frame_rate()?.unwrap();
    let at = |t: &str| {
        Sample {
            time: Some(&seconds(t)?),
            rate: Some(&rate),
            tracks: None,
        }
        .path_data(path)
    };
    // Halfway in time, this spline advances one eighth of the path segment.
    for time in ["1/2s", "3/2s"] {
        assert_eq!(path_commands(&at(time)?)?, path_commands("M0 0L8 8")?);
    }
    assert_eq!(at("1s")?, "M0 0L0 8");
    assert_eq!(at("2s")?, "M2 2h4");
    Ok(())
}

fn path_commands(data: &str) -> Result<Vec<svgtypes::PathSegment>, svgtypes::Error> {
    svgtypes::PathParser::from(data).collect()
}

#[test]
fn path_validation_identifies_bad_future_values_and_outgoing_segments() -> anyhow::Result<()> {
    for (easing, value, location, reason) in [
        ("hold", "M0 0L", "6:7 <key>", "invalid path data"),
        (
            "linear",
            "M0 0Q4 4 24 8",
            "5:7 <key>",
            "continuous path keys need matching command structure",
        ),
        (
            "linear",
            "m0 0l24 8",
            "5:7 <key>",
            "continuous path keys need matching command structure",
        ),
    ] {
        let source = format!(
            "<scene frame-rate='24'>
  <shape><path d='M0 0L8 8'>
    <animate attributeName='d'>
      <key frame='0' value='M0 0L8 8' ease='linear'/>
      <key frame='24' value='M0 0L16 8' ease='{easing}'/>
      <key frame='48' value='{value}'/>
    </animate></path></shape>
</scene>"
        );
        let doc = NcfDocument::parse("bad-path.nothing", source)?;
        let error = format!("{:#}", doc.validate().unwrap_err());
        assert!(error.contains("bad-path.nothing"), "{error}");
        assert!(error.contains(location), "{error}");
        assert!(error.contains(reason), "{error}");
    }
    let doc = NcfDocument::parse(
        "bad-base.nothing",
        "<scene>\n  <shape><path d='M0 0L'/></shape>\n</scene>".into(),
    )?;
    let error = format!("{:#}", doc.validate().unwrap_err());
    assert!(error.contains("bad-base.nothing:2:10 <path>"), "{error}");
    assert!(error.contains("invalid path data"), "{error}");
    Ok(())
}

#[test]
fn strings_keep_both_mounts_while_their_join_moves() -> anyhow::Result<()> {
    let source = "<scene frame-rate='24'><shape><polyline points='-7,0 0,10 7,0'>
      <animate attributeName='points' fill='freeze'>
        <key frame='0' value='-7,0 0,10 7,0' ease='linear'/>
        <key frame='4' value='-7,0 8,6 7,0' ease='hold'/>
        <key frame='8' value='0,0 4,4'/>
      </animate></polyline></shape></scene>";
    let doc = NcfDocument::parse("suspension.nothing", source.into())?;
    doc.validate()?;
    let xml = doc.xml();
    let wire = node_at(xml, &[0, 0])?;
    let rate = doc.frame_rate()?.unwrap();
    let at = |t: &str| {
        Sample {
            time: Some(&seconds(t)?),
            rate: Some(&rate),
            tracks: None,
        }
        .points(wire)
    };
    assert_eq!(at("1/12s")?, [[-7., 0.], [4., 8.], [7., 0.]]);
    assert_eq!(at("1/4s")?, [[-7., 0.], [8., 6.], [7., 0.]]);
    assert_eq!(at("1/3s")?, [[0., 0.], [4., 4.]]);
    let bad = source.replace("ease='hold'", "ease='linear'");
    let bad = NcfDocument::parse("bad.nothing", bad)?;
    assert!(format!("{:#}", bad.validate().unwrap_err()).contains("matching point counts"));
    Ok(())
}

#[test]
fn brush_settings_validate_held_keys_and_static_values() -> anyhow::Result<()> {
    let scene = |stroke: &str| {
        format!(
            r##"<scene width="240" height="80" frame-rate="24"><shape><line x1="20" y1="40" x2="220" y2="40"/>{stroke}</shape></scene>"##
        )
    };
    let brush =
        r##"<brush type="stretch" href="./box.svg"/><paint><solid color="#14120FFF"/></paint>"##;
    for (stroke, expected) in [
        (
            format!(
                r#"<stroke stroke-width="40"><animate attributeName="stroke-profile-widths"><key frame="0" value="0 1" ease="linear"/><key frame="12" value="1 0"/></animate>{brush}</stroke>"#
            ),
            "discrete stroke-profile-widths requires hold easing",
        ),
        (
            format!(
                r#"<stroke stroke-width="40" stroke-profile-widths="0 1"><animate attributeName="stroke-profile-positions"><key frame="0" value="0 1" ease="linear"/><key frame="12" value="0 0.5"/></animate>{brush}</stroke>"#
            ),
            "discrete stroke-profile-positions requires hold easing",
        ),
        (
            r##"<stroke stroke-width="40"><brush type="stretch" href="./box.svg"><animate attributeName="slice"><key frame="0" value="4" ease="linear"/><key frame="12" value="8"/></animate></brush><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "discrete slice requires hold easing",
        ),
        (
            r##"<stroke stroke-width="40"><brush type="scatter" href="./tip.png" spacing="20"><animate attributeName="overlap"><key frame="0" value="max" ease="linear"/><key frame="12" value="accumulate"/></animate></brush><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "discrete overlap requires hold easing",
        ),
        (
            r##"<stroke stroke-width="40"><brush type="scatter" href="./tip.png" spacing="20" overlap="sum"/><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "unknown brush overlap",
        ),
        (
            r##"<stroke stroke-width="40"><brush type="scatter" href="./tip.png" spacing="20"><animate attributeName="seed"><key frame="0" value="0" ease="linear"/><key frame="12" value="42"/></animate></brush><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "discrete seed requires hold easing",
        ),
        (
            r##"<stroke stroke-width="40"><brush type="scatter" href="./tip.png" spacing="20" seed="4294967296"/><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "invalid seed",
        ),
        (
            r##"<stroke stroke-width="40"><brush type="progressive" href="./box.svg"/><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "invalid type",
        ),
        (
            r##"<stroke stroke-width="40"><brush type="stretch" href="./box.svg"><animate attributeName="type"><key frame="0" value="stretch" ease="linear"/><key frame="12" value="stretch-progressive"/></animate></brush><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "discrete type requires hold easing",
        ),
        (
            r##"<stroke stroke-width="40"><brush type="stretch" href="./box.svg"><animate attributeName="type"><key frame="0" value="stretch" ease="hold"/><key frame="12" value="progressive"/></animate></brush><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "invalid type",
        ),
        (
            r##"<stroke stroke-width="40"><brush type="stretch" href="./box.svg"><animate attributeName="trim-mode"><key frame="0" value="refit" ease="hold"/><key frame="12" value="progressive"/></animate></brush><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "invalid animation target brush.trim-mode",
        ),
        // The renderer reads these lists at single precision.
        (
            r##"<stroke stroke-width="40"><brush type="stretch" href="./box.svg" slice="1e39"/><paint><solid color="#14120FFF"/></paint></stroke>"##
                .to_owned(),
            "slice lists one or two nonnegative numbers",
        ),
    ] {
        let document = NcfDocument::parse("brush.nothing", scene(&stroke))?;
        let actual = format!("{:#}", document.validate().unwrap_err());
        assert!(
            actual.contains(expected),
            "expected {expected:?} in {actual:?}"
        );
    }
    Ok(())
}

#[test]
fn brush_type_holds_and_restores_progressive_after_the_track() -> anyhow::Result<()> {
    let source = r##"<scene frame-rate="24">
      <shape><line x1="0" y1="20" x2="80" y2="20"/>
      <stroke stroke-width="10">
        <brush type="stretch-progressive" href="./tip.svg" spacing="20">
          <animate attributeName="type">
            <key frame="6" value="stretch" ease="hold"/>
            <key frame="12" value="scatter" ease="hold"/>
            <key frame="15" value="stretch-progressive" ease="hold"/>
            <key frame="18" value="stretch"/>
          </animate>
        </brush>
        <paint><solid color="#14120FFF"/></paint>
      </stroke></shape></scene>"##;
    let doc = NcfDocument::parse("brush.nothing", source.into())?;
    doc.validate()?;
    let xml = doc.xml();
    let brush = node_at(xml, &[0, 1, 0])?;
    let rate = doc.frame_rate()?.unwrap();
    for (instant, expected) in [
        ("0s", "stretch-progressive"),
        ("1/4s", "stretch"),
        ("1/2s", "scatter"),
        ("5/8s", "stretch-progressive"),
        ("1s", "stretch-progressive"),
    ] {
        let sample = Sample {
            time: Some(&seconds(instant)?),
            rate: Some(&rate),
            tracks: None,
        };
        assert_eq!(sample.string(brush, "type", "")?, expected);
    }
    Ok(())
}

#[test]
fn brush_metadata_uses_expanded_names_during_edits() -> anyhow::Result<()> {
    let source = r##"<scene xmlns:h="urn:host" width="80" height="40">
        <shape h:seed="editor"><line x1="0" y1="20" x2="80" y2="20"/>
        <stroke stroke-width="10">
        <brush type="scatter" href="./tip.svg" h:spacing="labels" spacing="20"
          h:phase="draft" h:overlap="one" h:seed="blue"
          h:size-variation="wide" h:angle-variation="tilt" trim-mode="edit"/>
        <paint><solid color="#14120FFF"/></paint>
        </stroke></shape></scene>"##;
    let document = NcfDocument::parse("brush.nothing", source.to_owned())?;
    document.validate()?;
    let edited = document.replace_attribute(source.find("<brush ").unwrap(), "spacing", "25")?;
    assert_eq!(
        edited.source(),
        source.replace("spacing=\"20\"", "spacing=\"25\"")
    );
    edited.validate()?;
    let conflicting = NcfDocument::parse("brush.nothing", source.replacen("h:seed=", "seed=", 1))?;
    assert!(conflicting.validate().is_err());
    Ok(())
}
