//! Level 1 performances. Check action timing and constraint sampling across seeks.
use ncf_motion::{Sample, frame_time, rate, validate};
use roxmltree::Document;

#[test]
fn a_released_occurrence_reveals_an_earlier_play_on_its_current_clock() {
    let scene = r#"<scene frame-rate="24">
        <action id="reach" dur="8f">
            <play begin="0f" fill="freeze"/>
            <play begin="2f" rate="2"/>
        </action>
        <group translate-x="-1">
            <animate action="reach" attributeName="translate-x" fill="freeze">
                <key frame="0" value="0" ease="linear"/><key frame="8" value="80"/>
            </animate>
        </group>
    </scene>"#;
    let doc = Document::parse(scene).unwrap();
    let group = doc.descendants().find(|n| n.has_tag_name("group")).unwrap();
    let base = Sample::new(&doc, None, &[]).unwrap();
    assert_eq!(base.scalar(group, "translate-x", None).unwrap(), -1.0);
    for (frame, expected) in [
        (1, 10.),
        (2, 0.),
        (5, 60.),
        (6, 60.),
        (7, 70.),
        (8, 80.),
        (2, 0.),
    ] {
        let t = frame_time(&frame.to_string(), &rate("24").unwrap()).unwrap();
        assert_eq!(
            base.at(Some(t)).scalar(group, "translate-x", None).unwrap(),
            expected
        );
    }
}

#[test]
fn action_bindings_cannot_retime_a_cut_or_sound_or_cross_into_a_child() {
    for (owner, property, reason) in [
        ("sequence", "gain", "audio"),
        ("scene", "camera", "2D drawing"),
        ("camera", "zoom", "2D drawing"),
        ("inline", "rotate", "scene timeline"),
    ] {
        let track = format!(
            r#"<animate action="reach" attributeName="{property}">
            <key frame="0" value="0" ease="hold"/><key frame="4" value="1"/>
        </animate>"#
        );
        let body = match owner {
            "scene" => track,
            "inline" => format!("<sequence><group>{track}</group></sequence>"),
            name => format!("<{name}>{track}</{name}>"),
        };
        let xml = format!(
            r#"<scene frame-rate="24">
            <action id="reach" dur="4f"><play begin="0f"/></action>{body}
        </scene>"#
        );
        let error = validate(&Document::parse(&xml).unwrap()).unwrap_err();
        assert!(error.contains(reason), "{owner}: {error}");
    }
}

#[test]
fn the_helper_reads_a_sprung_bones_final_tip_without_changing_its_history() {
    let scene = r#"<scene frame-rate="24">
        <group>
            <animate attributeName="translate-x" fill="freeze">
                <key frame="0" value="0" ease="hold"/><key frame="1" value="24"/>
            </animate>
            <spring bones="bob" frequency="2" damping="0.2" reach="48"/>
            <group id="bob" pivot-x="40" pivot-y="20">
                <group id="tip" pivot-x="40" pivot-y="68"/>
            </group>
        </group>
        <group id="marker"><follow target="tip"/></group>
    </scene>"#;
    let doc = Document::parse(scene).unwrap();
    let marker = doc
        .descendants()
        .find(|n| n.attribute("id") == Some("marker"))
        .unwrap();
    let sample = Sample::new(&doc, None, &[]).unwrap();
    for (frame, angle) in [("2", 19.4687037_f64), ("1", 28.6478898), ("2", 19.4687037)] {
        let t = frame_time(frame, &rate("24").unwrap()).unwrap();
        let at = sample.at(Some(t));
        let x = at.scalar(marker, "translate-x", Some(0.)).unwrap();
        let y = at.scalar(marker, "translate-y", Some(0.)).unwrap();
        let (sin, cos) = angle.to_radians().sin_cos();
        assert!((x - (64. - 48. * sin)).abs() < 1e-6);
        assert!((y - (20. + 48. * cos)).abs() < 1e-6);
    }
}

#[test]
fn overlapping_fades_stack_by_start_and_respect_equal_start_source_order() {
    let src = r#"<scene frame-rate="24">
        <action id="first" dur="8f"><play begin="1f" fade-in="4f"/></action>
        <action id="second" dur="8f"><play begin="2f" fade-in="4f"/></action>
        <group translate-x="0" opacity="1">
            <animate action="second" attributeName="translate-x">
                <key frame="0" value="48" ease="hold"/><key frame="8" value="48"/>
            </animate>
            <animate action="first" attributeName="translate-x">
                <key frame="0" value="16" ease="hold"/><key frame="8" value="16"/>
            </animate>
            <animate action="second" attributeName="translate-x">
                <key frame="0" value="64" ease="hold"/><key frame="8" value="64"/>
            </animate>
            <animate action="second" attributeName="opacity">
                <key frame="0" value="0" ease="linear"/><key frame="8" value="1"/>
            </animate>
        </group>
    </scene>"#;
    let doc = Document::parse(src).unwrap();
    let group = doc.descendants().find(|n| n.has_tag_name("group")).unwrap();
    let base = Sample::new(&doc, None, &[]).unwrap();
    // At 4, the three layers take x from 0 to 12 to 30 to 47.
    // Continuous opacity approaches its moving value of 2/8 at half strength.
    for (frame, x, opacity) in [(4, 47., 0.625), (6, 64., 0.5), (2, 4., 1.), (10, 0., 1.)] {
        let t = frame_time(&frame.to_string(), &rate("24").unwrap()).unwrap();
        let sample = base.at(Some(t));
        assert_eq!(sample.scalar(group, "translate-x", None).unwrap(), x);
        assert_eq!(sample.scalar(group, "opacity", None).unwrap(), opacity);
    }
}

#[test]
fn a_direct_inline_ik_cannot_borrow_the_enclosing_action_clock() {
    let scene = r#"<scene frame-rate="24">
        <action id="lift" dur="4f"><play begin="2f"/></action>
        <sequence begin="4f" dur="12f" source-start="0s">
            <ik bones="a b" tip-x="20" tip-y="0" target="end" bend="cw">
                <animate attributeName="mix" action="lift">
                    <key frame="0" value="0" ease="linear"/><key frame="4" value="1"/>
                </animate>
            </ik>
            <group id="a"><group id="b" pivot-x="10"/></group>
            <group id="end" pivot-x="20"/>
        </sequence>
    </scene>"#;
    let ordinary = scene.replace(" action=\"lift\"", "");
    validate(&Document::parse(&ordinary).unwrap()).unwrap();
    let error = validate(&Document::parse(scene).unwrap()).unwrap_err();
    assert!(error.contains("scene timeline"), "{error}");
}

#[test]
fn an_action_accepts_only_xml_formatting_whitespace() {
    for body in ["&#xA0;<play begin='0f'/>", "<play begin='0f'>&#xA0;</play>"] {
        let source =
            format!("<scene frame-rate='24'><action id='a' dur='4f'>{body}</action></scene>");
        assert!(
            validate(&Document::parse(&source).unwrap())
                .unwrap_err()
                .contains("unexpected content")
        );
    }
}
