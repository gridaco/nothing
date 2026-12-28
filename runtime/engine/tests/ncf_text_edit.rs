#![cfg(feature = "host-audio")]

use anyhow::{Context, Result};
use nothing_engine::{
    Frame,
    editor::{EditorSession, Saving},
};
use serde_json::{Value, json};
use std::{
    fs, thread,
    time::{Duration, Instant},
};

fn command(editor: &mut EditorSession, input: Value) -> Result<Value> {
    editor
        .dispatch(serde_json::from_value(input)?)
        .map_err(|error| anyhow::anyhow!("{}: {}", error.code, error.message))
}

fn preview(editor: &mut EditorSession, state: &Value) -> Result<Frame> {
    let edit = &state["textEdit"];
    let session = edit["session"].as_u64().context("text session")?;
    let sequence = edit["sequence"].as_u64().context("text sequence")?;
    let revision = state["revision"].as_u64().context("text revision")?;
    let frame = state["frame"].as_u64().context("parked frame")? as u32;
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        if let Some(result) =
            editor.take_editor_preview(revision, frame, session, sequence - 1, false)
        {
            let (actual, picture) =
                result.map_err(|error| anyhow::anyhow!("{}: {}", error.code, error.message))?;
            assert_eq!(actual, sequence);
            return Ok(picture);
        }
        thread::sleep(Duration::from_millis(1));
    }
    anyhow::bail!("NCF text preview did not arrive")
}

#[test]
fn editing_ncf_copy_uses_its_painted_wrap_and_one_source_transaction() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let art = root.join("caption.nothing");
    let index = root.join("composition.timeline");
    let timeline = "composition fps 16/1 size 96x72\n[0,3) V1 caption.nothing\n[3,6) V1 caption.nothing in 2\n";
    let source = r##"<scene width='96' height='72' frame-rate='16' xmlns:host='urn:nothing:fixture'>
  <!-- Preserve the owning shape and unrelated geometry. -->
  <shape translate-x='6' translate-y='4' host:label='Caption'>
    <text x='5' y='17' font-family='NCF Arithmetic' font-size='10' inline-size='17' line-height='12'>AA AA</text>
    <fill><paint><solid color='#FFFFFFFF'/></paint></fill>
  </shape>
  <shape><text x='50' y='17' font-family='NCF Arithmetic' font-size='10'><span>A</span>A</text>
    <fill><paint><solid color='#FFFFFFFF'/></paint></fill>
  </shape>
</scene>
"##;
    fs::write(&art, source)?;
    fs::write(&index, timeline)?;
    fs::write(
        root.join("arithmetic.ttf"),
        include_bytes!("../../../ncf/conformance/attached-drawables/arithmetic.ttf"),
    )?;
    fs::write(
        root.join("ncf-fonts.json"),
        r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}]"#,
    )?;
    let mut editor = EditorSession::open_saving(&index, Saving::Manual)?;
    let layer = json!({"occurrence":"V1:caption.nothing@0","layers":[0]});
    let original = editor.render(0, 0)?;
    let begin = command(
        &mut editor,
        json!({"op":"beginTextEdit","revision":0,"frame":0,"layer":layer}),
    )?;
    let held = &begin["state"];
    let text = &held["textEdit"];
    assert_eq!(text["selectedText"], "AA AA");
    assert_eq!(text["selection"].as_array().unwrap().len(), 2);
    assert_eq!(text["bounds"][0][0], 11.);
    assert!(editor.render_hud(0, None).unwrap().is_none());
    assert_eq!(preview(&mut editor, held)?.rgba, original.rgba);
    let session = text["session"].clone();
    let input = |kind| json!({"op":"textEditInput","revision":0,"session":session,"action":kind});

    command(&mut editor, input(json!({"kind":"compositionStart"})))?;
    let composed = command(
        &mut editor,
        input(json!({"kind":"compositionUpdate","text":"A"})),
    )?;
    let state = &composed["state"];
    assert_eq!(state["textEdit"]["text"], "AA AA");
    assert!(!state["textEdit"]["preedit"].as_array().unwrap().is_empty());
    assert_ne!(preview(&mut editor, state)?.rgba, original.rgba);
    assert_eq!(editor.render(0, 0)?.rgba, original.rgba);
    assert_eq!(fs::read_to_string(&art)?, source);
    command(&mut editor, input(json!({"kind":"compositionCancel"})))?;

    let changed = command(&mut editor, input(json!({"kind":"insert","text":"A"})))?;
    let state = &changed["state"];
    assert_eq!(state["revision"], 0);
    assert_eq!(state["dirty"], false);
    assert_eq!(state["textEdit"]["text"], "A");
    let draft = preview(&mut editor, state)?;
    let result = command(
        &mut editor,
        json!({"op":"finishTextEdit","revision":0,"session":session,"commit":true}),
    )?;
    assert!(result["state"]["textEdit"].is_null());
    assert_eq!(result["state"]["revision"], 1);
    assert_eq!(editor.render(1, 0)?.rgba, draft.rgba);
    assert_eq!(editor.render(1, 3)?.rgba, draft.rgba);
    assert_eq!(fs::read_to_string(&art)?, source);
    command(&mut editor, json!({"op":"undo","revision":1}))?;
    assert_eq!(editor.render(2, 0)?.rgba, original.rgba);
    command(&mut editor, json!({"op":"redo","revision":2}))?;
    command(&mut editor, json!({"op":"save","revision":3}))?;
    assert_eq!(fs::read_to_string(&art)?, source.replacen("AA AA", "A", 1));
    assert_eq!(fs::read_to_string(&index)?, timeline);

    let mut reopened = EditorSession::open_saving(&index, Saving::Manual)?;
    let denied = command(
        &mut reopened,
        json!({
            "op":"beginTextEdit","revision":0,"frame":0,"layer":{"occurrence":"V1:caption.nothing@0","layers":[1]}
        }),
    )?;
    assert_eq!(denied["feedback"]["code"], "unsupportedCanvasText");
    assert!(denied["state"]["textEdit"].is_null());
    let begin = command(
        &mut reopened,
        json!({"op":"beginTextEdit","revision":0,"frame":0,"layer":layer}),
    )?;
    assert_eq!(begin["state"]["textEdit"]["selectedText"], "A");
    let session = begin["state"]["textEdit"]["session"].clone();
    command(
        &mut reopened,
        json!({"op":"textEditInput","revision":0,"session":session,"action":{"kind":"insert","text":"AAAA"}}),
    )?;
    let outside = source.replacen("AA AA", "AA", 1);
    fs::write(&art, &outside)?;
    let reloaded = command(&mut reopened, json!({"op":"reload","revision":0}))?;
    assert_eq!(reloaded["state"]["textEdit"]["detached"], true);
    assert_eq!(reloaded["state"]["textEdit"]["text"], "AAAA");
    assert!(
        command(
            &mut reopened,
            json!({"op":"finishTextEdit","revision":1,"session":session,"commit":true})
        )
        .is_err()
    );
    command(
        &mut reopened,
        json!({"op":"finishTextEdit","revision":1,"session":session,"commit":false}),
    )?;
    assert_eq!(fs::read_to_string(&art)?, outside);
    Ok(())
}
