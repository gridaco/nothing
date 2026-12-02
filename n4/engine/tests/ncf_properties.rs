#![cfg(feature = "host-audio")]

use anyhow::{Result, anyhow};
use n4_engine::editor::{EditorError, EditorSession, Saving};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const SOURCE: &str = r##"<scene width='64' height='48' frame-rate='24' xmlns:host='urn:n4:fixture'>
  <!-- Keep the quotes, numeric spelling, namespace, and unrelated artwork. -->
  <shape host:label='Card &amp; plate' translate-x='2.00'>
    <rect x='6' y='4' width='6' height='5'/>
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
      <rect x='6' y='4' width='6' height='5'/>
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
    <rect x='6' y='4' width='6' height='5'/>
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
