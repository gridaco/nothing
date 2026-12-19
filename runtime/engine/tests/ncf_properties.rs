#![cfg(feature = "host-audio")]

use anyhow::{Result, anyhow};
use nothing_engine::editor::{EditorError, EditorSession, Saving};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const SOURCE: &str = r##"<scene width='64' height='48' frame-rate='24' xmlns:host='urn:n4:fixture'>
  <!-- Keep the quotes, numeric spelling, namespace, and unrelated artwork. -->
  <shape host:label='Card &amp; plate' translate-x='2.00'>
    <rect anchor-u='0' anchor-v='0' offset-x='6' offset-y='4' width='6' height='5'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
  </shape>
  <shape host:label='Plain'>
    <text x='4' y='23' font-family='NCF Arithmetic' font-size='8'><![CDATA[AA]]></text>
    <fill><paint><solid color='#FFFFFFFF'/></paint></fill>
  </shape>
  <shape host:label='Styled'>
    <text x='25' y='23' font-family='NCF Arithmetic' font-size='8'>A<span>A</span></text>
    <fill><paint><solid color='#FFFFFFFF'/></paint></fill>
    <animate attributeName='translate-y' fill='freeze'><key frame='0' value='0' ease='linear'/><key frame='3' value='3'/></animate>
  </shape>
  <shape host:label='Animated'>
    <text x='4' y='41' font-family='NCF Arithmetic' font-size='8'>AA<animate attributeName='value' fill='freeze'><key frame='0' value='AA' ease='hold'/><key frame='3' value='A'/></animate></text>
    <fill><paint><solid color='#FFFFFFFF'/></paint></fill>
  </shape>
</scene>
"##;

fn send(session: &mut EditorSession, request: Value) -> Result<Value, EditorError> {
    session.dispatch(serde_json::from_value(request).expect("test editor command"))
}

fn layer(index: usize) -> Value {
    json!({"occurrence":"V1:scene@0","layers":[index]})
}

fn run(session: &mut EditorSession, request: Value) -> Result<Value> {
    send(session, request).map_err(|error| anyhow!("{}: {}", error.code, error.message))
}

fn properties(session: &mut EditorSession, revision: u64, index: usize) -> Result<Value> {
    Ok(run(
        session,
        json!({"op":"properties","revision":revision,"frame":0,"layer":layer(index)}),
    )?["layers"][0]["properties"]
        .clone())
}

fn field<'a>(properties: &'a Value, name: &str) -> &'a Value {
    properties
        .as_array()
        .unwrap()
        .iter()
        .find(|property| property["name"] == name)
        .unwrap()
}

fn set(revision: u64, index: usize, property: &str, value: Value) -> Value {
    json!({"op":"setProperty","revision":revision,"frame":0,"layer":layer(index),"property":property,"value":value})
}

fn scene() -> Result<(tempfile::TempDir, PathBuf)> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("art.nothing");
    fs::write(&path, SOURCE)?;
    fs::write(
        dir.path().join("arithmetic.ttf"),
        include_bytes!("../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
    )?;
    fs::write(
        dir.path().join("ncf-fonts.json"),
        r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf","face-index":0}]"#,
    )?;
    Ok((dir, path))
}

#[test]
fn spatial_inspector_lists_planes_and_saves_lens_edits() -> Result<()> {
    let source = include_str!("../../../ncf/conformance/cameras/perspective-focus.nothing");
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("focus.nothing");
    fs::write(&path, source)?;
    let mut session = EditorSession::open_saving(&path, Saving::Manual)?;
    let placement = session.inspection().placement("V1:scene@0").unwrap();
    let layers = &session.inspection().definitions[placement.definition.as_ref().unwrap()].layers;
    let [camera, plane] = layers.as_slice() else {
        panic!("expected camera and plane rows, found {layers:?}");
    };
    assert_eq!(camera.name, "shot");
    assert_eq!(camera.kind, "camera");
    assert_eq!(camera.authored_path, Some(vec![0]));
    assert_eq!(plane.kind, "plane");
    assert_eq!(plane.children.len(), 3);
    assert_eq!(plane.children[0].authored_path, Some(vec![1, 0]));

    let selected = json!({"kind":"layer","occurrence":"V1:scene@0","layers":[0]});
    run(
        &mut session,
        json!({"op":"select","revision":0,"target":selected}),
    )?;
    let props = |session: &mut EditorSession, revision| -> Result<Value> {
        Ok(run(
            session,
            json!({"op":"properties","revision":revision,"frame":12,"layer":layer(0)}),
        )?["layers"][0]["properties"]
            .clone())
    };
    let optics = props(&mut session, 0)?;
    let focus = field(&optics, "focus-distance");
    assert_eq!(focus["state"], "keyed");
    assert_eq!(focus["value"], 1150.);
    assert_eq!(focus["keys"][0]["frame"], 0);
    assert_eq!(focus["keys"][1]["frame"], 24);
    assert_eq!(field(&optics, "focal-length-mm")["unit"], "mm");
    assert_eq!(field(&optics, "clip-near")["value"], 0.1);

    run(&mut session, set(0, 0, "f-stop", json!(5.6)))?;
    run(
        &mut session,
        json!({"op":"setProperty","revision":1,"frame":12,"layer":layer(0),
               "property":"focus-distance","value":1100}),
    )?;
    let optics = props(&mut session, 2)?;
    let focus = field(&optics, "focus-distance");
    assert_eq!(focus["keys"].as_array().unwrap().len(), 3);
    assert_eq!(focus["keys"][1]["frame"], 12);
    assert_eq!(focus["value"], 1100.);
    assert_eq!(field(&optics, "f-stop")["value"], 5.6);
    assert_eq!(fs::read_to_string(&path)?, source);
    run(&mut session, json!({"op":"save","revision":2}))?;

    let saved = fs::read_to_string(&path)?;
    assert!(saved.contains("f-stop=\"5.6\""));
    assert_eq!(
        saved.split_once("<plane").unwrap().1,
        source.split_once("<plane").unwrap().1
    );
    let mut reopened = EditorSession::open_saving(&path, Saving::Manual)?;
    assert_eq!(
        field(&props(&mut reopened, 0)?, "focus-distance")["value"],
        1100.
    );
    Ok(())
}

#[test]
fn native_property_commands_edit_ncf_pose_and_plain_copy_without_rewriting_other_source()
-> Result<()> {
    let (_dir, path) = scene()?;
    let mut session = EditorSession::open_saving(&path, Saving::Manual)?;

    let plate = properties(&mut session, 0, 0)?;
    assert_eq!(field(&plate, "translate-x")["state"], "written");
    assert_eq!(field(&plate, "translate-x")["value"], 2.);
    assert_eq!(field(&plate, "translate-y")["state"], "default");
    assert_eq!(field(&plate, "scale-x")["value"], 1.);
    assert_eq!(field(&plate, "rotate")["unit"], "deg");
    let plain = properties(&mut session, 0, 1)?;
    assert_eq!(field(&plain, "copy")["type"], "text");
    assert_eq!(field(&plain, "copy")["value"], "AA");

    let styled = properties(&mut session, 0, 2)?;
    assert_eq!(field(&styled, "copy")["state"], "held");
    assert_eq!(field(&styled, "translate-y")["state"], "keyed");
    let animated = properties(&mut session, 0, 3)?;
    assert_eq!(field(&animated, "copy")["state"], "held");

    for request in [
        set(0, 2, "copy", json!("A A")),
        set(0, 3, "copy", json!("A A")),
    ] {
        let error = send(&mut session, request).unwrap_err();
        assert_eq!(error.code, "notEditable");
    }
    assert_eq!(
        send(&mut session, set(0, 0, "translate-x", json!("right")))
            .unwrap_err()
            .code,
        "invalidValue"
    );
    for request in [
        set(0, 0, "translate-x", json!(2.)),
        set(0, 1, "copy", json!("AA")),
    ] {
        assert_eq!(run(&mut session, request)?["state"]["revision"], 0);
    }

    let render =
        |revision| json!({"op":"render","revision":revision,"frame":0,"points":[[10,6],[29,6]]});
    assert_eq!(
        run(&mut session, render(0))?["pixels"],
        json!([[255, 0, 0, 255], [0, 0, 0, 0]])
    );
    let copy = run(&mut session, set(0, 1, "copy", json!("A A")))?;
    assert_eq!(copy["state"]["revision"], 1);
    let pose = run(&mut session, set(1, 0, "translate-x", json!(20.5)))?;
    assert_eq!(pose["state"]["revision"], 2);
    assert_eq!(
        run(&mut session, render(2))?["pixels"],
        json!([[0, 0, 0, 0], [255, 0, 0, 255]])
    );
    assert_eq!(fs::read_to_string(&path)?, SOURCE);

    run(&mut session, json!({"op":"save","revision":2}))?;
    let edited = SOURCE
        .replace("translate-x='2.00'", "translate-x='20.5'")
        .replace("<![CDATA[AA]]>", "<![CDATA[A A]]>");
    assert_eq!(fs::read_to_string(&path)?, edited);
    let mut reopened = EditorSession::open_saving(&path, Saving::Manual)?;
    assert_eq!(
        field(&properties(&mut reopened, 0, 1)?, "copy")["value"],
        "A A"
    );
    assert_eq!(
        field(&properties(&mut reopened, 0, 0)?, "translate-x")["value"],
        20.5
    );

    run(&mut session, json!({"op":"undo","revision":2}))?;
    assert_eq!(
        field(&properties(&mut session, 3, 0)?, "translate-x")["value"],
        2.
    );
    run(&mut session, json!({"op":"undo","revision":3}))?;
    run(&mut session, json!({"op":"save","revision":4}))?;
    assert_eq!(fs::read_to_string(&path)?, SOURCE);
    Ok(())
}

#[test]
fn a_continued_property_run_defers_autosave_and_leaves_one_undo_step() -> Result<()> {
    let (_dir, path) = scene()?;
    let mut session = EditorSession::open(&path)?;
    let step = |revision, property, value| {
        let mut request = set(revision, 0, property, value);
        request["continues"] = json!(true);
        request
    };

    run(&mut session, step(0, "translate-x", json!(9)))?;
    let state = run(&mut session, step(1, "translate-x", json!(17)))?;
    assert_eq!(state["state"]["canUndo"], true);
    assert_eq!(state["state"]["undoReplacesPreview"], true);
    assert_eq!(fs::read_to_string(&path)?, SOURCE);
    let restored = run(&mut session, step(2, "translate-x", json!(2)))?;
    assert_eq!(restored["state"]["canUndo"], false);
    assert_eq!(restored["state"]["dirty"], false);
    assert_eq!(fs::read_to_string(&path)?, SOURCE);

    run(&mut session, step(3, "translate-x", json!(18)))?;
    run(&mut session, step(4, "translate-x", json!(21)))?;
    assert_eq!(
        field(&properties(&mut session, 5, 0)?, "translate-x")["value"],
        21.
    );
    assert_eq!(run(&mut session, json!({"op":"getState"}))?["dirty"], true);
    assert_eq!(fs::read_to_string(&path)?, SOURCE);
    let closed = run(&mut session, json!({"op":"endRun","revision":5}))?;
    assert_eq!(closed["revision"], 5);
    assert_eq!(closed["dirty"], false);
    let at_21 = SOURCE.replace("translate-x='2.00'", "translate-x='21'");
    assert_eq!(fs::read_to_string(&path)?, at_21);
    let undone = run(&mut session, json!({"op":"undo","revision":5}))?;
    assert_eq!(undone["state"]["canUndo"], false);
    assert_eq!(fs::read_to_string(&path)?, SOURCE);
    run(&mut session, json!({"op":"redo","revision":6}))?;
    assert_eq!(fs::read_to_string(&path)?, at_21);

    run(&mut session, step(7, "translate-x", json!(31)))?;
    assert_eq!(fs::read_to_string(&path)?, at_21);
    run(&mut session, step(8, "opacity", json!(0.5)))?;
    let at_31 = SOURCE.replace("translate-x='2.00'", "translate-x='31'");
    assert_eq!(fs::read_to_string(&path)?, at_31);
    // Undo itself closes the active run and restores its original snapshot.
    run(&mut session, json!({"op":"undo","revision":9}))?;
    assert_eq!(fs::read_to_string(&path)?, at_31);
    assert_eq!(
        field(&properties(&mut session, 10, 0)?, "opacity")["value"],
        1.
    );

    run(&mut session, step(10, "translate-x", json!(32)))?;
    let selection = json!({"kind":"layer","occurrence":"V1:scene@0","layers":[1]});
    run(
        &mut session,
        json!({"op":"select","revision":11,"target":selection}),
    )?;
    let at_32 = SOURCE.replace("translate-x='2.00'", "translate-x='32'");
    assert_eq!(fs::read_to_string(&path)?, at_32);
    Ok(())
}

#[test]
fn inspector_toggles_and_edits_scalar_keys_with_undo_and_exact_pixels() -> Result<()> {
    let (_dir, path) = scene()?;
    let mut session = EditorSession::open(&path)?;
    let toggle = |revision, keyed| {
        json!({
            "op":"setKeyed","revision":revision,"frame":2,"layer":layer(0),"property":"translate-x","keyed":keyed
        })
    };
    let props = |session: &mut EditorSession, revision, frame| -> Result<Value> {
        let response = run(
            session,
            json!({
                "op":"properties","revision":revision,"frame":frame,"layer":layer(0)
            }),
        )?;
        Ok(field(&response["layers"][0]["properties"], "translate-x").clone())
    };
    let pixels = |session: &mut EditorSession, revision, frame| -> Result<Value> {
        Ok(run(
            session,
            json!({
                "op":"render","revision":revision,"frame":frame,"points":[[10,6],[29,6]]
            }),
        )?["pixels"]
            .clone())
    };
    assert_eq!(props(&mut session, 0, 2)?["keyable"], true);
    run(&mut session, toggle(0, true))?;
    let original = json!([[255, 0, 0, 255], [0, 0, 0, 0]]);
    let changed = json!([[0, 0, 0, 0], [255, 0, 0, 255]]);
    let keyed = props(&mut session, 1, 2)?;
    assert_eq!(keyed["state"], "keyed");
    assert_eq!(keyed["value"], 2.);
    assert_eq!(keyed["keys"][0]["frame"], 2);
    assert_eq!(keyed["keys"][1]["frame"], 3);
    assert_eq!(pixels(&mut session, 1, 2)?, original);
    assert!(
        fs::read_to_string(&path)?.contains("host:label='Card &amp; plate' translate-x='2.00'")
    );

    run(
        &mut session,
        json!({
            "op":"setProperty","revision":1,"frame":2,"layer":layer(0),"property":"translate-x","value":21
        }),
    )?;
    assert_eq!(pixels(&mut session, 2, 1)?, original);
    assert_eq!(pixels(&mut session, 2, 2)?, changed);
    run(
        &mut session,
        json!({
            "op":"setEasing","revision":2,"frame":2,"layer":layer(0),"property":"translate-x","easing":"hold"
        }),
    )?;
    assert_eq!(props(&mut session, 3, 2)?["keys"][0]["easing"], "hold");

    run(&mut session, toggle(3, false))?;
    let off = props(&mut session, 4, 1)?;
    assert_eq!(off["state"], "written");
    assert_eq!(off["value"], 21.);
    assert_eq!(pixels(&mut session, 4, 1)?, changed);
    assert_eq!(
        fs::read_to_string(&path)?,
        SOURCE.replace("translate-x='2.00'", "translate-x='21'")
    );
    run(&mut session, json!({"op":"undo","revision":4}))?;
    assert_eq!(pixels(&mut session, 5, 1)?, original);
    assert_eq!(pixels(&mut session, 5, 2)?, changed);

    run(
        &mut session,
        json!({
            "op":"removeKey","revision":5,"frame":2,"layer":layer(0),"property":"translate-x"
        }),
    )?;
    assert_eq!(props(&mut session, 6, 2)?["state"], "written");
    assert_eq!(pixels(&mut session, 6, 2)?, original);
    Ok(())
}

#[test]
fn keyed_inspector_uses_the_occurrence_and_inline_cut_clock() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("art.nothing");
    let master = dir.path().join("composition.timeline");
    fs::write(
        &master,
        "composition fps 24/1 size 64x48\n[6,14) V1 art.nothing in 2\n",
    )?;
    let authored = r##"<scene width='64' height='48' frame-rate='48' xmlns:host='urn:n4:fixture'>
  <sequence begin='4f' dur='12f' source-start='1/16s'>
    <shape translate-x='0'>
      <rect anchor-u='0' anchor-v='0' offset-x='6' offset-y='4' width='6' height='5'/>
      <fill><paint><solid color='#FF0000FF'/></paint></fill>
      <animate attributeName='translate-x' fill='freeze'>
        <key time='7/48s' value='2' ease='linear' host:label='keep'/>
        <key frame='11' value='12'/>
      </animate>
    </shape>
  </sequence>
</scene>
"##;
    fs::write(&scene, authored)?;
    let mut session = EditorSession::open(&master)?;
    let target = json!({"occurrence":"V1:art.nothing@6","layers":[0,0]});
    let props = |session: &mut EditorSession, revision, frame| -> Result<Value> {
        let response = run(
            session,
            json!({
                "op":"properties","revision":revision,"frame":frame,"layer":target
            }),
        )?;
        Ok(field(&response["layers"][0]["properties"], "translate-x").clone())
    };
    let initial = props(&mut session, 0, 9)?;
    assert_eq!(initial["value"], 7.);
    assert_eq!(initial["keys"][0]["frame"], 8);
    assert_eq!(initial["keys"][1]["frame"], 10);
    // Clicking the diamond between keys sends the already sampled value.
    // The unchanged picture still needs an authored key at this exact time.
    run(
        &mut session,
        json!({
            "op":"setProperty","revision":0,"frame":9,"layer":target,"property":"translate-x","value":7
        }),
    )?;
    let inserted = props(&mut session, 1, 9)?;
    assert_eq!(inserted["keys"].as_array().unwrap().len(), 3);
    assert_eq!(inserted["keys"][1]["frame"], 9);
    assert_eq!(inserted["value"], 7.);
    run(&mut session, json!({"op":"undo","revision":1}))?;
    assert_eq!(fs::read_to_string(&scene)?, authored);
    run(
        &mut session,
        json!({
            "op":"moveKey","revision":2,"frame":8,"to":9,"layer":target,"property":"translate-x"
        }),
    )?;
    let source = fs::read_to_string(&scene)?;
    assert_eq!(source, authored.replace("time='7/48s'", "time='3/16s'"));
    let moved = props(&mut session, 3, 9)?;
    assert_eq!(moved["keys"][0]["frame"], 9);
    assert_eq!(moved["value"], 2.);
    let cut = json!({"occurrence":"V1:art.nothing@6","layers":[0]});
    // Its own transform uses the parent clock, inside the cut's [6,12) span.
    let rejected = run(
        &mut session,
        json!({
            "op":"setKeyed","revision":3,"frame":12,"layer":cut,"property":"translate-x","keyed":true
        }),
    )
    .expect_err("the cut ends before frame 12");
    assert!(rejected.to_string().contains("notEditable"));
    assert_eq!(fs::read_to_string(&scene)?, source);
    run(
        &mut session,
        json!({
            "op":"setKeyed","revision":3,"frame":11,"layer":cut,"property":"translate-x","keyed":true
        }),
    )?;
    let cut_source = fs::read_to_string(&scene)?;
    assert!(cut_source.contains(
        "<animate attributeName=\"translate-x\" fill=\"freeze\"><key frame=\"12\" value=\"0\" ease=\"linear\"/><key frame=\"14\" value=\"0\"/></animate>"
    ));
    let cut_props = run(
        &mut session,
        json!({"op":"properties","revision":4,"frame":11,"layer":cut}),
    )?;
    let cut_keys = &field(&cut_props["layers"][0]["properties"], "translate-x")["keys"];
    assert_eq!(cut_keys[0]["frame"], 10);
    assert_eq!(cut_keys[1]["frame"], 11);
    assert_eq!(
        fs::read_to_string(&master)?,
        "composition fps 24/1 size 64x48\n[6,14) V1 art.nothing in 2\n"
    );
    Ok(())
}

#[test]
fn inspector_easing_addresses_the_sampled_segment_in_each_cycle() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("art.nothing");
    let master = dir.path().join("composition.timeline");
    fs::write(
        &master,
        "composition fps 24/1 size 64x48\n[0,12) V1 art.nothing\n",
    )?;
    let authored = r##"<scene width='64' height='48' frame-rate='24'>
  <shape>
    <rect anchor-u='0' anchor-v='0' offset-x='6' offset-y='4' width='6' height='5'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
    <animate attributeName='translate-x' repeatCount='2' fill='freeze'>
      <key frame='0' value='2' ease='linear'/>
      <key time='0.0625s' value='20' ease='hold'/>
      <key frame='4' value='12'/>
    </animate>
  </shape>
</scene>
"##;
    fs::write(&scene, authored)?;
    let mut session = EditorSession::open(&master)?;
    let target = json!({"occurrence":"V1:art.nothing@0","layers":[0]});
    let props = |session: &mut EditorSession, frame| -> Result<Value> {
        let response = run(
            session,
            json!({"op":"properties","revision":0,"frame":frame,"layer":target}),
        )?;
        Ok(field(&response["layers"][0]["properties"], "translate-x").clone())
    };
    assert_eq!(props(&mut session, 0)?["outgoingKeyFrame"], 0);
    let fractional = props(&mut session, 2)?;
    assert_eq!(fractional["value"], 20.);
    assert_eq!(fractional["keys"].as_array().unwrap().len(), 2);
    assert!(fractional.get("outgoingKeyFrame").is_none());
    let repeated = props(&mut session, 4)?;
    assert_eq!(repeated["value"], 2.);
    assert_eq!(repeated["outgoingKeyFrame"], 0);
    assert!(props(&mut session, 6)?.get("outgoingKeyFrame").is_none());
    assert!(props(&mut session, 8)?.get("outgoingKeyFrame").is_none());
    run(
        &mut session,
        json!({
            "op":"setEasing","revision":0,"frame":repeated["outgoingKeyFrame"],
            "layer":target,"property":"translate-x","easing":"hold"
        }),
    )?;
    assert_eq!(
        fs::read_to_string(&scene)?,
        authored.replace("value='2' ease='linear'", "value='2' ease='hold'")
    );
    Ok(())
}

const BOXED_SOURCE: &str = r##"<scene width='192' height='160' frame-rate='24'>
  <shape translate-x='110' translate-y='32' rotate='90'>
    <rect width='48' height='28' offset-x='5' offset-y='-4'/>
    <fill><paint><solid color='#FF8040FF'/></paint></fill>
    <shape u='1' v='0.5'>
      <circle r='4'/>
      <fill><paint><solid color='#FFFFFFFF'/></paint></fill>
    </shape>
  </shape>
  <shape opacity='0'>
    <circle r='1'/>
    <animate attributeName='opacity' fill='freeze'><key frame='0' value='0' ease='hold'/><key frame='16' value='0'/></animate>
  </shape>
</scene>
"##;

fn boxed_scene() -> Result<(tempfile::TempDir, PathBuf, EditorSession)> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("box.nothing");
    fs::write(&path, BOXED_SOURCE)?;
    let mut session = EditorSession::open_saving(&path, Saving::Manual)?;
    run(
        &mut session,
        json!({"op":"select","revision":0,
        "target":{"kind":"layer","occurrence":"V1:scene@0","layers":[0]}}),
    )?;
    Ok((dir, path, session))
}

fn boxed_quad(session: &mut EditorSession, revision: u64, frame: u32) -> Result<[[f64; 2]; 4]> {
    let report = run(
        session,
        json!({"op":"layerGeometry","revision":revision,
        "frame":frame,"layer":layer(0)}),
    )?;
    Ok(serde_json::from_value(report["compositionQuad"].clone())?)
}

fn side_midpoint(quad: [[f64; 2]; 4], right: bool) -> [f64; 2] {
    let [last, first] = if right { [2, 1] } else { [3, 0] };
    std::array::from_fn(|axis| (quad[first][axis] + quad[last][axis]) / 2.)
}

#[test]
fn width_uses_geometry_registration_and_leaves_attached_values_authored() -> Result<()> {
    let (_dir, path, mut session) = boxed_scene()?;
    let prop = properties(&mut session, 0, 0)?;
    assert_eq!(field(&prop, "anchor-u")["value"], 0.5);
    assert_eq!(field(&prop, "anchor-u")["unit"], Value::Null);
    assert_eq!(field(&prop, "offset-x")["value"], 5.);
    let attached = run(
        &mut session,
        json!({"op":"properties","revision":0,"frame":0,
        "layer":{"occurrence":"V1:scene@0","layers":[0,2]}}),
    )?;
    let attached = &attached["layers"][0]["properties"];
    assert_eq!(field(attached, "u")["value"], 1.);
    assert_eq!(field(attached, "r")["value"], 4.);
    assert_eq!(field(attached, "anchor-u")["value"], 0.5);
    let before = boxed_quad(&mut session, 0, 0)?;
    run(&mut session, set(0, 0, "width", json!(72)))?;
    let after = boxed_quad(&mut session, 1, 0)?;
    // Width grows by 24 about the registration point, through a quarter turn.
    assert!((after[0][1] - before[0][1] + 12.).abs() < 0.001);
    assert!((after[1][1] - before[1][1] - 12.).abs() < 0.001);
    run(&mut session, json!({"op":"save","revision":1}))?;
    assert_eq!(
        fs::read_to_string(path)?,
        BOXED_SOURCE.replace("width='48'", "width='72'")
    );
    Ok(())
}

#[test]
fn a_playhead_resize_keeps_a_rotated_opposite_edge_and_undoes_every_field() -> Result<()> {
    let (_dir, path, mut session) = boxed_scene()?;
    let frame = 6;
    let before = boxed_quad(&mut session, 0, frame)?;
    let fixed = side_midpoint(before, false);
    // The ordinary selection outline includes the radius-4 attached badge.
    // The geometry tool instead holds the primitive's unpainted edge.
    let right = side_midpoint(before, true);
    let from = [right[0], right[1] - 4.];
    let point = [from[0], from[1] + 16.];
    run(
        &mut session,
        json!({"op":"setResizeMode","revision":0,"mode":"geometryAtPlayhead"}),
    )?;
    let begin = || json!({"op":"beginTransform","revision":0,"frame":frame,"point":from});
    let held = run(&mut session, begin())?;
    assert_eq!(held["transform"]["kind"], "resizeGeometry");
    assert_eq!(held["transform"]["edge"], json!([1, 0]));
    assert_eq!(held["transform"]["affectedFrames"], json!([5, 8]));
    let step = || json!({"op":"updateTransform","revision":0,"point":point});
    let tentative = run(&mut session, step())?;
    assert_eq!(tentative["state"]["revision"], 0);
    let width = tentative["state"]["transform"]["previewValues"][0]["values"]["width"]
        .as_f64()
        .unwrap();
    assert!((width - 64.).abs() < 0.001);
    assert_eq!(fs::read_to_string(&path)?, BOXED_SOURCE);
    let parked: [[f64; 2]; 4] =
        serde_json::from_value(tentative["state"]["hud"]["compositionQuad"].clone())?;
    assert!((side_midpoint(parked, false)[1] - fixed[1]).abs() < 0.001);
    assert!((side_midpoint(parked, true)[1] - point[1] - 4.).abs() < 0.001);
    run(&mut session, json!({"op":"cancelTransform","revision":0}))?;
    assert_eq!(boxed_quad(&mut session, 0, frame)?, before);
    run(&mut session, begin())?;
    run(&mut session, step())?;
    let committed = run(&mut session, json!({"op":"finishTransform","revision":0}))?;
    assert_eq!(committed["state"]["revision"], 1);
    assert_eq!(boxed_quad(&mut session, 1, frame)?, parked);
    assert_eq!(boxed_quad(&mut session, 1, frame - 1)?, before);
    assert_eq!(boxed_quad(&mut session, 1, frame + 1)?, before);
    run(&mut session, json!({"op":"save","revision":1}))?;
    let saved = fs::read_to_string(&path)?;
    assert!(saved.contains("width='48'"));
    assert!(saved.contains("translate-y='32'"));
    assert!(saved.contains("attributeName=\"width\""));
    assert!(saved.contains("attributeName=\"translate-y\""));
    assert!(!saved.contains("attributeName=\"scale-x\""));
    run(&mut session, json!({"op":"undo","revision":1}))?;
    run(&mut session, json!({"op":"save","revision":2}))?;
    assert_eq!(fs::read_to_string(path)?, BOXED_SOURCE);
    Ok(())
}

#[test]
fn projected_corner_resize_keeps_its_opposite_picture_point() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("plane.nothing");
    let source = nothing_format::ncf::NcfDocument::parse(
        &path,
        include_str!("../../../ncf/conformance/cameras/perspective-focus.nothing").into(),
    )?
    .edit_attributes(&[0], &[("f-stop", "0")])?
    .edit_attributes(
        &[1, 0, 0],
        &[("width", "64"), ("height", "50"), ("anchor-u", "0.5")],
    )?;
    fs::write(&path, source.source())?;
    let mut session = EditorSession::open_saving(&path, Saving::Manual)?;
    let layer = json!({"occurrence":"V1:scene@0","layers":[1,0]});
    let geometry = |session: &mut EditorSession, revision| -> Result<[[f64; 2]; 4]> {
        let state = run(
            session,
            json!({"op":"layerGeometry","revision":revision,"frame":0,"layer":layer}),
        )?;
        assert!(state.get("localToComposition").is_none());
        Ok(serde_json::from_value(state["compositionQuad"].clone())?)
    };
    run(
        &mut session,
        json!({"op":"select","revision":0,
        "target":{"kind":"layer","occurrence":"V1:scene@0","layers":[1,0]}}),
    )?;
    run(
        &mut session,
        json!({"op":"setResizeMode","revision":0,"mode":"geometryWholeShot"}),
    )?;
    let before = geometry(&mut session, 0)?;
    let from = before[2];
    let to = [from[0] + 24., from[1] + 12.];
    let held = run(
        &mut session,
        json!({"op":"beginTransform","revision":0,"frame":0,"point":from}),
    )?;
    assert_eq!(held["transform"]["kind"], "resizeGeometry");
    assert_eq!(held["transform"]["edge"], json!([1, 1]));
    run(
        &mut session,
        json!({"op":"updateTransform","revision":0,"point":to}),
    )?;
    let held_quad = geometry(&mut session, 0)?;
    for axis in 0..2 {
        assert!((held_quad[0][axis] - before[0][axis]).abs() < 0.01);
        assert!((held_quad[2][axis] - to[axis]).abs() < 0.01);
    }
    run(&mut session, json!({"op":"finishTransform","revision":0}))?;
    assert_eq!(geometry(&mut session, 1)?, held_quad);
    Ok(())
}

#[test]
fn collapsed_box_keeps_the_visible_axis_handle_and_typed_dimensions() -> Result<()> {
    let (_dir, _path, mut session) = boxed_scene()?;
    run(&mut session, set(0, 0, "height", json!(0)))?;
    run(
        &mut session,
        json!({"op":"setResizeMode","revision":1,"mode":"geometryWholeShot"}),
    )?;
    // Local right x = 5 + 48/2, mapped through the quarter turn and translation.
    let held = run(
        &mut session,
        json!({"op":"beginTransform","revision":1,"frame":0,"point":[114.,61.]}),
    )?;
    assert_eq!(held["transform"]["kind"], "resizeGeometry");
    assert_eq!(held["transform"]["edge"], json!([1, 0]));
    let preview = run(
        &mut session,
        json!({"op":"updateTransform","revision":1,"point":[114.,77.]}),
    )?;
    let values = &preview["state"]["transform"]["previewValues"][0]["values"];
    assert!((values["width"].as_f64().unwrap() - 64.).abs() < 0.001);
    assert!(values.get("height").is_none());
    run(&mut session, json!({"op":"cancelTransform","revision":1}))?;
    run(&mut session, set(1, 0, "height", json!(12)))?;
    assert_eq!(
        field(&properties(&mut session, 2, 0)?, "height")["value"],
        12.
    );
    Ok(())
}

const KEYED_MOVE_TRACK: &str = "    <animate attributeName='translate-x' fill='freeze'>\n      <key frame='0' value='20' ease='linear'/>\n      <key time='0.500s' value='44' ease='linear' host:label='Keep this key'/>\n      <key frame='24' value='68'/>\n    </animate>\n";
const KEYED_MOVE_SOURCE: &str = r##"<scene width='160' height='96' frame-rate='24' xmlns:host='urn:n4:fixture'>
  <!-- Preserve the authored clock, comments, mask, and metadata. -->
  <shape host:label='Moving card' translate-x='20.00' translate-y='30'>
    <rect anchor-u='0' anchor-v='0' width='20' height='16'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
    <mask type='geometry'><shape><rect anchor-u='0' anchor-v='0' width='20' height='16'/></shape></mask>
    <animate attributeName='translate-x' fill='freeze'>
      <key frame='0' value='20' ease='linear'/>
      <key time='0.500s' value='44' ease='linear' host:label='Keep this key'/>
      <key frame='24' value='68'/>
    </animate>
  </shape>
</scene>
"##;

fn select_move_target(session: &mut EditorSession, target: &Value) -> Result<()> {
    let mut selected = target.clone();
    selected["kind"] = json!("layer");
    run(
        session,
        json!({"op":"select","revision":0,"target":selected}),
    )?;
    Ok(())
}

fn move_scene(source: &str) -> Result<(tempfile::TempDir, PathBuf, EditorSession)> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("move.nothing");
    fs::write(&path, source)?;
    let mut session = EditorSession::open_saving(&path, Saving::Manual)?;
    select_move_target(&mut session, &layer(0))?;
    Ok((dir, path, session))
}

fn drag_pose(
    session: &mut EditorSession,
    frame: u32,
    from: [f64; 2],
    by: [f64; 2],
) -> Result<Value> {
    let held = run(
        session,
        json!({"op":"beginTransform","revision":0,"frame":frame,"point":from}),
    )?;
    assert_eq!(held["transform"]["kind"], "move", "{held}");
    let destination: [f64; 2] = std::array::from_fn(|axis| from[axis] + by[axis]);
    let preview = run(
        session,
        json!({"op":"updateTransform","revision":0,"point":destination}),
    )?;
    assert_eq!(preview["state"]["revision"], 0);
    assert_eq!(preview["state"]["dirty"], false);
    Ok(preview["state"]["transform"].clone())
}

fn finish_move(session: &mut EditorSession) -> Result<()> {
    let finished = run(session, json!({"op":"finishTransform","revision":0}))?;
    assert_eq!(finished["state"]["revision"], 1);
    run(session, json!({"op":"save","revision":1}))?;
    Ok(())
}

fn move_position(
    session: &mut EditorSession,
    revision: u64,
    frame: u32,
    target: &Value,
) -> Result<[f64; 2]> {
    let props = run(
        session,
        json!({"op":"properties","revision":revision,"frame":frame,"layer":target}),
    )?;
    let props = &props["layers"][0]["properties"];
    Ok(["translate-x", "translate-y"].map(|name| field(props, name)["value"].as_f64().unwrap()))
}

#[test]
fn keyed_hud_move_at_existing_key_updates_only_its_authored_value() -> Result<()> {
    let (_dir, path, mut session) = move_scene(KEYED_MOVE_SOURCE)?;
    let held = drag_pose(&mut session, 12, [54., 38.], [8., 0.])?;
    assert_eq!(
        held["previewValues"][0]["values"],
        json!({"translate-x":52.})
    );
    let probe = json!([[47, 38], [68, 38]]);
    let pixels = |session: &mut EditorSession, revision| -> Result<Value> {
        Ok(run(
            session,
            json!({"op":"render","revision":revision,"frame":12,"points":probe}),
        )?["pixels"]
            .clone())
    };
    let preview = run(
        &mut session,
        json!({"op":"editorPreview","revision":0,"frame":12,"gesture":held["gesture"],
            "sequence":held["sequence"],"points":probe}),
    )?;
    let original_pixels = json!([[255, 0, 0, 255], [0, 0, 0, 0]]);
    let moved_pixels = json!([[0, 0, 0, 0], [255, 0, 0, 255]]);
    assert_eq!(preview["pixels"], moved_pixels);
    assert_eq!(pixels(&mut session, 0)?, original_pixels);
    assert_eq!(fs::read_to_string(&path)?, KEYED_MOVE_SOURCE);
    finish_move(&mut session)?;
    let edited = KEYED_MOVE_SOURCE.replace("value='44'", "value='52'");
    assert_eq!(fs::read_to_string(&path)?, edited);
    for (frame, x) in [(0, 20.), (12, 52.), (24, 68.)] {
        assert_eq!(move_position(&mut session, 1, frame, &layer(0))?, [x, 30.]);
    }
    assert_eq!(pixels(&mut session, 1)?, moved_pixels);
    run(&mut session, json!({"op":"undo","revision":1}))?;
    run(&mut session, json!({"op":"save","revision":2}))?;
    assert_eq!(fs::read_to_string(&path)?, KEYED_MOVE_SOURCE);
    run(&mut session, json!({"op":"redo","revision":2}))?;
    run(&mut session, json!({"op":"save","revision":3}))?;
    assert_eq!(fs::read_to_string(&path)?, edited);
    let mut reopened = EditorSession::open_saving(&path, Saving::Manual)?;
    assert_eq!(pixels(&mut reopened, 0)?, moved_pixels);
    Ok(())
}

#[test]
fn keyed_hud_move_between_keys_inserts_only_the_changed_axis() -> Result<()> {
    let (_dir, path, mut session) = move_scene(KEYED_MOVE_SOURCE)?;
    let held = drag_pose(&mut session, 6, [42., 38.], [8., 0.])?;
    assert_eq!(
        held["previewValues"][0]["values"],
        json!({"translate-x":40.})
    );
    finish_move(&mut session)?;
    assert_eq!(
        fs::read_to_string(&path)?,
        KEYED_MOVE_SOURCE.replace(
            "<key time='0.500s'",
            "<key frame=\"6\" value=\"40\" ease=\"linear\"/>\n      <key time='0.500s'"
        )
    );
    for (frame, x) in [(0, 20.), (3, 30.), (6, 40.), (12, 44.), (24, 68.)] {
        assert_eq!(move_position(&mut session, 1, frame, &layer(0))?, [x, 30.]);
    }
    Ok(())
}

#[test]
fn keyed_hud_move_adds_guards_for_a_changed_static_axis_in_one_undo_step() -> Result<()> {
    let (_dir, path, mut session) = move_scene(KEYED_MOVE_SOURCE)?;
    let held = drag_pose(&mut session, 12, [54., 38.], [8., 6.])?;
    assert_eq!(
        held["previewValues"][0]["values"],
        json!({"translate-x":52.,"translate-y":36.})
    );
    finish_move(&mut session)?;
    let edited = fs::read_to_string(&path)?;
    let authored = roxmltree::Document::parse(&edited)?;
    let track = authored
        .descendants()
        .find(|node| {
            node.has_tag_name("animate") && node.attribute("attributeName") == Some("translate-y")
        })
        .expect("new Y track");
    assert_eq!(track.attribute("fill"), Some("freeze"));
    let keys: Vec<_> = track
        .children()
        .filter(|key| key.is_element())
        .map(|key| (key.attribute("frame"), key.attribute("value")))
        .collect();
    assert_eq!(
        keys,
        [
            (Some("11"), Some("30")),
            (Some("12"), Some("36")),
            (Some("13"), Some("30"))
        ]
    );
    assert_eq!(
        track.parent_element().unwrap().attribute("translate-y"),
        Some("30")
    );
    for (frame, y) in [
        (0, 30.),
        (10, 30.),
        (11, 30.),
        (12, 36.),
        (13, 30.),
        (14, 30.),
        (24, 30.),
    ] {
        assert_eq!(move_position(&mut session, 1, frame, &layer(0))?[1], y);
    }
    assert_eq!(move_position(&mut session, 1, 12, &layer(0))?, [52., 36.]);
    run(&mut session, json!({"op":"undo","revision":1}))?;
    run(&mut session, json!({"op":"save","revision":2}))?;
    assert_eq!(fs::read_to_string(&path)?, KEYED_MOVE_SOURCE);
    Ok(())
}

#[test]
fn keyed_hud_move_at_the_end_does_not_extend_a_standalone_scene() -> Result<()> {
    let (_dir, path, mut session) = move_scene(KEYED_MOVE_SOURCE)?;
    let extent = |session: &EditorSession| {
        session
            .inspection()
            .placement("V1:scene@0")
            .unwrap()
            .project
    };
    assert_eq!(extent(&session), [0, 25]);
    let held = drag_pose(&mut session, 24, [78., 38.], [8., 6.])?;
    assert_eq!(
        held["previewValues"][0]["values"],
        json!({"translate-x":76.,"translate-y":36.})
    );
    finish_move(&mut session)?;
    assert_eq!(extent(&session), [0, 25]);
    assert_eq!(move_position(&mut session, 1, 23, &layer(0))?[1], 30.);
    assert_eq!(move_position(&mut session, 1, 24, &layer(0))?, [76., 36.]);
    let mut reopened = EditorSession::open_saving(&path, Saving::Manual)?;
    assert_eq!(extent(&reopened), [0, 25]);
    assert_eq!(move_position(&mut reopened, 0, 24, &layer(0))?, [76., 36.]);
    Ok(())
}

#[test]
fn geometry_resize_at_the_end_preserves_standalone_duration() -> Result<()> {
    let keyed_width = KEYED_MOVE_SOURCE.replacen(
        "<rect anchor-u='0' anchor-v='0' width='20' height='16'/>",
        "<rect anchor-u='0' anchor-v='0' width='20' height='16'><animate attributeName='width' fill='freeze'><key frame='0' value='20' ease='linear'/><key frame='24' value='20'/></animate></rect>",
        1,
    );
    for source in [KEYED_MOVE_SOURCE, keyed_width.as_str()] {
        let (_dir, path, mut session) = move_scene(source)?;
        let extent = |session: &EditorSession| {
            session
                .inspection()
                .placement("V1:scene@0")
                .unwrap()
                .project
        };
        assert_eq!(extent(&session), [0, 25]);
        run(
            &mut session,
            json!({"op":"setResizeMode","revision":0,"mode":"geometryAtPlayhead"}),
        )?;
        let held = run(
            &mut session,
            json!({"op":"beginTransform","revision":0,"frame":24,"point":[88,38]}),
        )?;
        assert_eq!(held["transform"]["kind"], "resizeGeometry", "{held}");
        run(
            &mut session,
            json!({"op":"updateTransform","revision":0,"point":[96,38]}),
        )?;
        finish_move(&mut session)?;
        assert_eq!(extent(&session), [0, 25]);
        let mut reopened = EditorSession::open_saving(&path, Saving::Manual)?;
        assert_eq!(extent(&reopened), [0, 25]);
        for (frame, width) in [(23, 20.), (24, 28.)] {
            let reply = run(
                &mut reopened,
                json!({"op":"properties","revision":0,"frame":frame,"layer":layer(0)}),
            )?;
            assert_eq!(
                field(&reply["layers"][0]["properties"], "width")["value"],
                width
            );
        }
    }
    Ok(())
}

#[test]
fn keyed_hud_move_inverts_parent_and_camera_at_exact_nested_time() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("art.nothing");
    let master = dir.path().join("composition.timeline");
    let index = "composition fps 24/1 size 192x160\n[8,32) V1 art.nothing in 2\n";
    fs::write(&master, index)?;
    let source = r##"<scene width='192' height='160' frame-rate='24' camera='close'>
  <camera id='close' center-x='96' center-y='80' zoom='2'/>
  <sequence begin='3f' dur='24f' source-start='1/5s'>
    <group translate-x='134' translate-y='24' rotate='90'>
      <shape translate-x='20' translate-y='30'>
        <rect anchor-u='0' anchor-v='0' width='20' height='16'/>
        <fill><paint><solid color='#FF0000FF'/></paint></fill>
        <animate attributeName='translate-y' fill='freeze'>
          <key frame='0' value='30' ease='linear'/>
          <key frame='24' value='30'/>
        </animate>
      </shape>
    </group>
  </sequence>
</scene>
"##;
    fs::write(&scene, source)?;
    let mut session = EditorSession::open_saving(&master, Saving::Manual)?;
    let target = json!({"occurrence":"V1:art.nothing@8","layers":[1,0,0]});
    select_move_target(&mut session, &target)?;
    assert_eq!(move_position(&mut session, 0, 12, &target)?, [20., 30.]);
    // The scene time is (12 - 8 + 2)/24. The inner clock subtracts 3/24 and adds 1/5.
    // Parent rotation maps local -Y to screen +X, and the camera doubles the displacement.
    let held = drag_pose(&mut session, 12, [96., 28.], [16., 0.])?;
    let values = held["previewValues"][0]["values"].as_object().unwrap();
    assert_eq!(values.len(), 1);
    let y = values["translate-y"].as_f64().unwrap();
    assert!((y - 22.).abs() < 1e-10);
    finish_move(&mut session)?;
    assert_eq!(move_position(&mut session, 1, 12, &target)?, [20., y]);
    let inserted = format!(
        "<key time=\"13/40s\" value=\"{y}\" ease=\"linear\"/>\n          <key frame='24' value='30'/>"
    );
    assert_eq!(
        fs::read_to_string(&scene)?,
        source.replace("<key frame='24' value='30'/>", &inserted)
    );
    assert_eq!(fs::read_to_string(&master)?, index);
    Ok(())
}

fn assert_move_unavailable(session: &mut EditorSession) -> Result<()> {
    let point = [54., 38.];
    let hit = run(
        session,
        json!({"op":"handleAt","revision":0,"frame":12,"point":point}),
    )?;
    assert!(hit["handle"].is_null(), "{hit}");
    let held = run(
        session,
        json!({"op":"beginTransform","revision":0,"frame":12,"point":point}),
    )?;
    assert!(held["transform"].is_null(), "{held}");
    assert_eq!(held["revision"], 0);
    assert_eq!(held["dirty"], false);
    run(session, json!({"op":"save","revision":0}))?;
    Ok(())
}

#[test]
fn keyed_hud_move_refuses_repeated_or_overlapping_tracks_and_shared_sources() -> Result<()> {
    let repeated = KEYED_MOVE_SOURCE.replace(
        "attributeName='translate-x' fill=",
        "attributeName='translate-x' repeatCount='2' fill=",
    );
    let overlapping = KEYED_MOVE_SOURCE.replace(
        KEYED_MOVE_TRACK,
        &(KEYED_MOVE_TRACK.to_owned()
            + "    <animate attributeName='translate-x' fill='freeze'><key frame='6' value='32' ease='linear'/><key frame='18' value='56'/></animate>\n"),
    );
    for source in [repeated, overlapping] {
        let (_dir, path, mut session) = move_scene(&source)?;
        assert_move_unavailable(&mut session)?;
        assert_eq!(fs::read_to_string(path)?, source);
    }

    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("art.nothing");
    let master = dir.path().join("composition.timeline");
    fs::write(&scene, KEYED_MOVE_SOURCE)?;
    for (file, child) in [
        ("wrapper.nothing", "inner.nothing"),
        ("inner.nothing", "art.nothing"),
    ] {
        fs::write(
            dir.path().join(file),
            format!(
                "<scene width='160' height='96' frame-rate='24'><sequence href='./{child}' begin='0f' dur='24f' source-start='0s'/></scene>"
            ),
        )?;
    }
    let other_uses = ["art.nothing", "wrapper.nothing"].into_iter();
    #[cfg(unix)]
    let other_uses = {
        std::os::unix::fs::symlink("art.nothing", dir.path().join("alias.nothing"))?;
        fs::write(
            dir.path().join("wrapper-alias.nothing"),
            "<scene width='160' height='96' frame-rate='24'><sequence href='./alias.nothing' begin='0f' dur='24f' source-start='0s'/></scene>",
        )?;
        other_uses.chain(["alias.nothing", "wrapper-alias.nothing"])
    };
    for second in other_uses {
        let index = format!(
            "composition fps 24/1 size 160x96\n[0,24) V1 art.nothing\n[24,48) V1 {second}\n"
        );
        fs::write(&master, &index)?;
        let mut session = EditorSession::open_saving(&master, Saving::Manual)?;
        select_move_target(
            &mut session,
            &json!({"occurrence":"V1:art.nothing@0","layers":[0]}),
        )?;
        assert_move_unavailable(&mut session)?;
        assert_eq!(fs::read_to_string(&scene)?, KEYED_MOVE_SOURCE);
        assert_eq!(fs::read_to_string(&master)?, index);
    }
    Ok(())
}

#[test]
fn keyed_hud_move_preserves_the_static_move_baseline() -> Result<()> {
    let source = KEYED_MOVE_SOURCE.replace(KEYED_MOVE_TRACK, "");
    let (_dir, path, mut session) = move_scene(&source)?;
    let held = drag_pose(&mut session, 0, [30., 38.], [8., 6.])?;
    assert_eq!(
        held["previewValues"][0]["values"],
        json!({"translate-x":28.,"translate-y":36.})
    );
    finish_move(&mut session)?;
    assert_eq!(move_position(&mut session, 1, 0, &layer(0))?, [28., 36.]);
    assert_eq!(
        fs::read_to_string(&path)?,
        source.replace(
            "translate-x='20.00' translate-y='30'",
            "translate-x='28' translate-y='36'"
        )
    );
    Ok(())
}

#[test]
fn placement_trim_owns_the_draft_until_point_edits_can_commit() -> Result<()> {
    let (dir, artwork) = scene()?;
    let timeline = dir.path().join("composition.timeline");
    fs::write(
        &timeline,
        "composition fps 24/1 size 64x48\n[0,12) V1 art.nothing\n",
    )?;
    let mut session = EditorSession::open(&timeline)?;
    let occurrence = "V1:art.nothing@0";
    select_move_target(&mut session, &json!({"occurrence":occurrence,"layers":[0]}))?;
    run(
        &mut session,
        json!({"op":"beginPlacementMove","revision":0,"occurrence":occurrence,"edge":"end"}),
    )?;
    for edit in [
        json!({"op":"centerPivot","revision":0}),
        json!({"op":"setGeometryAnchor","revision":0,"anchor":[0.5,0.5]}),
    ] {
        assert_eq!(send(&mut session, edit).unwrap_err().code, "gestureActive");
    }
    let state = run(&mut session, json!({"op":"getState"}))?;
    assert_eq!(state["revision"], 0);
    assert_eq!(state["placementMove"]["occurrence"], occurrence);
    assert_eq!(fs::read_to_string(&artwork)?, SOURCE);
    run(
        &mut session,
        json!({"op":"cancelPlacementMove","revision":0}),
    )?;
    for (revision, edit) in [
        json!({"op":"centerPivot","revision":0}),
        json!({"op":"setGeometryAnchor","revision":1,"anchor":[0.5,0.5]}),
    ]
    .into_iter()
    .enumerate()
    {
        assert_eq!(run(&mut session, edit)?["state"]["revision"], revision + 1);
    }
    Ok(())
}

#[test]
fn hud_pivot_edit_holds_the_parked_picture_and_preserves_the_authored_key() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("pivot.nothing");
    let source = r##"<scene width='160' height='110' frame-rate='24' xmlns:host='urn:n4:fixture'>
  <group translate-x='10' scale-x='2' scale-y='2'>
    <shape translate-x='30' translate-y='30' rotate='90'>
      <rect anchor-u='0' anchor-v='0' width='18' height='10'/>
      <fill><paint><solid color='#FF0000FF'/></paint></fill>
      <animate attributeName='pivot-x' fill='freeze'>
        <key frame='0' value='2' ease='linear'/>
        <key time='0.250s' value='8' ease='linear' host:label='hinge'/>
        <key frame='12' value='14'/>
      </animate>
    </shape>
  </group>
</scene>
"##;
    fs::write(&path, source)?;
    let mut session = EditorSession::open_saving(&path, Saving::Manual)?;
    let target = json!({"occurrence":"V1:scene@0","layers":[0,0]});
    select_move_target(&mut session, &target)?;
    let at = |state: &Value, point: [f64; 2]| {
        let actual = state["pointControls"]["pivot"]["point"].as_array().unwrap();
        for (axis, expect) in point.into_iter().enumerate() {
            assert!(
                (actual[axis].as_f64().unwrap() - expect).abs() < 1e-5,
                "{state}"
            );
        }
    };
    at(
        &run(&mut session, json!({"op":"seek","frame":12}))?,
        [98., 60.],
    );
    at(
        &run(&mut session, json!({"op":"seek","frame":6}))?,
        [86., 60.],
    );
    run(
        &mut session,
        json!({"op":"setPointTool","revision":0,"tool":"pivot"}),
    )?;
    let held = run(
        &mut session,
        json!({"op":"beginTransform","revision":0,"frame":6,"point":[86,60]}),
    )?;
    assert_eq!(held["transform"]["kind"], "editPivot");
    let updated = run(
        &mut session,
        json!({"op":"updateTransform","revision":0,"point":[86,68]}),
    )?;
    at(&updated["state"], [86., 68.]);
    let held = &updated["state"]["transform"];
    let probe = json!([[73, 50], [76, 60], [90, 77], [103, 80], [110, 85]]);
    let before = run(
        &mut session,
        json!({"op":"render","revision":0,"frame":6,"points":probe}),
    )?;
    let preview = run(
        &mut session,
        json!({"op":"editorPreview","revision":0,"frame":6,
        "gesture":held["gesture"],"sequence":held["sequence"],"points":probe}),
    )?;
    assert_eq!(preview["pixels"], before["pixels"]);
    finish_move(&mut session)?;
    let saved = fs::read_to_string(&path)?;
    assert!(
        saved.contains("time='0.250s' value='12' ease='linear' host:label='hinge'"),
        "{saved}"
    );
    assert!(saved.contains("frame='0' value='2'") && saved.contains("frame='12' value='14'"));
    let mut reopened = EditorSession::open_saving(&path, Saving::Manual)?;
    select_move_target(&mut reopened, &target)?;
    at(
        &run(&mut reopened, json!({"op":"seek","frame":6}))?,
        [86., 68.],
    );
    let after = run(
        &mut reopened,
        json!({"op":"render","revision":0,"frame":6,"points":probe}),
    )?;
    assert_eq!(after["pixels"], before["pixels"]);
    run(&mut session, json!({"op":"undo","revision":1}))?;
    run(&mut session, json!({"op":"save","revision":2}))?;
    assert_eq!(fs::read_to_string(&path)?, source);
    Ok(())
}

#[test]
fn a_default_rectangle_turns_about_its_moved_center_and_reopens_in_place() -> Result<()> {
    let source = r##"<scene width='160' height='110' frame-rate='24'>
  <shape translate-x='80' translate-y='55'>
    <rect width='30' height='20'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
  </shape>
</scene>
"##;
    let (_dir, path, mut session) = move_scene(source)?;
    drag_pose(&mut session, 0, [80., 55.], [-28., -11.])?;
    finish_move(&mut session)?;
    let moved = source.replace(
        "translate-x='80' translate-y='55'",
        "translate-x='52' translate-y='44'",
    );
    assert_eq!(fs::read_to_string(&path)?, moved);
    let held = run(
        &mut session,
        json!({"op":"beginTransform","revision":1,"frame":0,"point":[78,65]}),
    )?;
    assert_eq!(held["transform"]["kind"], "rotate");
    assert_eq!(held["transform"]["center"], json!([52., 44.]));
    let updated = run(
        &mut session,
        json!({"op":"updateTransform","revision":1,"point":[31,70]}),
    )?;
    let held = &updated["state"]["transform"];
    let points = [[52, 44], [40, 44], [52, 57]];
    let preview = run(
        &mut session,
        json!({"op":"editorPreview","revision":1,"frame":0,
        "gesture":held["gesture"],"sequence":held["sequence"],"points":points}),
    )?;
    assert_eq!(
        preview["pixels"],
        json!([[255, 0, 0, 255], [0, 0, 0, 0], [255, 0, 0, 255]])
    );
    run(&mut session, json!({"op":"finishTransform","revision":1}))?;
    run(&mut session, json!({"op":"save","revision":2}))?;
    let saved = fs::read_to_string(&path)?;
    let xml = roxmltree::Document::parse(&saved)?;
    let shape = xml.root_element().first_element_child().unwrap();
    let angle = shape.attribute("rotate").unwrap();
    assert!((angle.parse::<f64>()? - 90.).abs() < 1e-9);
    assert_eq!(
        saved.replacen(&format!(" rotate=\"{angle}\""), "", 1),
        moved
    );
    let mut reopened = EditorSession::open_saving(&path, Saving::Manual)?;
    let after = run(
        &mut reopened,
        json!({"op":"render","revision":0,"frame":0,"points":points}),
    )?;
    assert_eq!(after["pixels"], preview["pixels"]);
    Ok(())
}
