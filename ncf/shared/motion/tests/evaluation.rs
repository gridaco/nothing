//! The evaluator is independent of the preview and native painters.
use ncf_motion::{Sample, UnqualifiedAttributes, frame_time, rate, seconds, validate};
use roxmltree::Document;

#[test]
fn targets_are_checked_against_their_owner_before_indexing() {
    for (target, message) in [
        (
            r#"<morph-target morph="m" rotate="bad"/>"#,
            "invalid rotate",
        ),
        (r#"<morph-target morph="m" width="1"/>"#, "cannot set width"),
        (
            r#"<morph-target morph="m" rotate="1"><shape/></morph-target>"#,
            "no children",
        ),
        (
            r#"<morph-target rotate="1"/>"#,
            "missing required attribute morph",
        ),
    ] {
        let source = format!(r#"<scene><group><morph id="m"/>{target}</group></scene>"#);
        let doc = Document::parse(&source).unwrap();
        let error = Sample::prepare(&doc, &[], true, |_| Ok(()), Err).unwrap_err();
        assert!(error.contains(message), "{error}");
    }
}

#[test]
fn host_inputs_move_bones_and_contours_without_rebinding_the_skin() {
    let doc = Document::parse(
        r#"<scene frame-rate="24000/1001">
      <group>
        <morph id="move" min="0" max="1"/>
        <group id="bone"><morph-target morph="move" translate-x="8"/></group>
        <shape><path d="M1 1 L5 1"><skin bones="bone"/></path></shape>
        <mesh x="10" points="1,1 5,1 5,5" triangles="0 1 2" href="sample.png">
          <morph-target morph="move" points="1,3 5,3 5,7"/>
          <skin bones="bone"/>
        </mesh>
      </group>
    </scene>"#,
    )
    .unwrap();
    let find = |name: &str| doc.descendants().find(|n| n.has_tag_name(name)).unwrap();
    let frame = frame_time("1", &rate("24000/1001").unwrap()).unwrap();
    assert_eq!(frame, seconds("1001/24000s").unwrap());
    let sample = Sample::new(&doc, Some(frame), &["move=0@0f,1@2f".into()]).unwrap();
    let (mesh, path) = (find("mesh"), find("path"));
    assert_eq!(sample.points(mesh).unwrap(), [(5., 2.), (9., 2.), (9., 6.)]);
    assert_eq!(sample.transform(mesh).unwrap().as_coeffs()[4], 10.);
    assert_eq!(sample.path_data(path).unwrap(), "M 5 1L 9 1");
    let held = Sample::new(&doc, None, &["move=1".into()]).unwrap();
    assert_eq!(held.path_data(path).unwrap(), "M 1 1L 5 1");
    let zero = held.at(Some(seconds("0s").unwrap()));
    assert_eq!(zero.path_data(path).unwrap(), "M 9 1L 13 1");
    assert_eq!(zero.at(None).path_data(path).unwrap(), "M 1 1L 5 1");
    assert_eq!(sample.at(None).path_data(path).unwrap(), "M 1 1L 5 1");
}

#[test]
fn nested_spring_outputs_ignore_a_root_host_assignment() {
    let doc = Document::parse(
        r#"<scene frame-rate="24"><group>
          <morph id="turn" min="-1" max="1"/>
          <morph id="tilt" min="-1" max="1"/>
          <spring morphs="turn" frequency="2" damping="0.2" reach="48">
            <input morph="tilt" x="8"/>
          </spring>
          <group><morph-target morph="turn" rotate="45"/>
                 <morph-target morph="tilt" translate-x="24"/></group>
        </group></scene>"#,
    )
    .unwrap();
    let sets = ["turn=1".into(), "tilt=0.5".into()];
    let prepare = |root| Sample::prepare(&doc, &sets, root, |_| Ok(()), Err);
    assert!(prepare(true).unwrap_err().contains("written by a spring"));
    let nested = prepare(false).unwrap().at(Some(seconds("0s").unwrap()));
    let group = doc
        .descendants()
        .rfind(|n| n.has_tag_name("group"))
        .unwrap();
    assert_eq!(nested.scalar(group, "rotate", Some(0.)).unwrap(), 0.);
    assert_eq!(nested.scalar(group, "translate-x", Some(0.)).unwrap(), 12.);
}

#[test]
fn seeking_back_into_a_shared_spring_run_agrees_with_a_cold_sample() {
    let doc =
        Document::parse(include_str!("../../../conformance/springs/01-step.nothing")).unwrap();
    let bob = doc
        .descendants()
        .find(|n| n.unqualified_attribute("id") == Some("bob"))
        .unwrap();
    let late = Sample::new(&doc, Some(seconds("1s").unwrap()), &[]).unwrap();
    let turn = |sample: &Sample| sample.scalar(bob, "rotate", Some(0.)).unwrap();
    assert!(turn(&late).is_finite());
    let first = Some(seconds("1/24s").unwrap());
    let early = late.at(first.clone());
    let fresh = Sample::new(&doc, first, &[]).unwrap();
    assert_eq!(turn(&early), turn(&fresh));
    assert!((turn(&early).to_radians() - 0.5).abs() < 1e-10);
    assert_eq!(turn(&late.at(None)), 0.);
}

#[test]
fn rotations_cannot_hide_a_zero_scale_from_skin_or_ik() {
    let path =
        r#"<shape rotate="19"><path d="M4 5 L20 7 L12 17 Z"><skin bones="bone"/></path></shape>"#;
    let bone = r#"<group id="bone" rotate="19"/>"#;
    let chain = r#"<group rotate="19">
      <ik bones="a b" tip-x="2" tip-y="0" target="t" bend="cw"/>
      <group id="a"><group id="b" pivot-x="1"/></group>
      <group id="t" pivot-x="2"/>
    </group>"#;
    for (inside, outside, message) in [
        (bone, path, r#"the rest map of group "bone" is singular"#),
        (path, bone, "the rest map of the skinned shape is singular"),
        (
            chain,
            "",
            r#"the parent of bone "a" has a singular world map at Base"#,
        ),
    ] {
        for axis in ["scale-x", "scale-y"] {
            let source = format!(
                r#"<scene><group {axis}="0" rotate="45">{inside}</group>{outside}</scene>"#
            );
            let doc = Document::parse(&source).unwrap();
            let error = validate(&doc).unwrap_err();
            assert!(error.contains(message), "{error}");
        }
    }
}

#[test]
fn a_bad_binding_is_located_at_the_skin_before_any_sampling() {
    let doc = Document::parse(
        r#"<scene><shape><path d="M0 0 L1 1">
  <skin bones="missing"/>
</path></shape></scene>"#,
    )
    .unwrap();
    let message = validate(&doc).unwrap_err();
    assert_eq!(message, r#"2:3: <skin>: no group has id "missing""#);
    assert_eq!(Sample::new(&doc, None, &[]).unwrap_err(), message);
}

#[test]
fn a_public_lattice_cannot_be_constructed_with_missing_corners() {
    let doc = Document::parse(
        r#"<scene><warp width="8" height="8"
        columns="1" rows="1" points="0,0 8,0 0,8"/></scene>"#,
    )
    .unwrap();
    let warp = doc.root_element().first_element_child().unwrap();
    let sample = Sample::new(&doc, None, &[]).unwrap();
    assert!(ncf_motion::painted::lattice(&sample, warp).is_err());
}
