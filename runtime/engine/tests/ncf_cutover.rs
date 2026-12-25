#![cfg(feature = "host-audio")]

use anyhow::{Context, Result, ensure};
use nothing_engine::{
    Engine, Project,
    editor::{EditorCommand, EditorSession, EditorTransition, Saving, hud::HudImage},
    export,
    transport::Transport,
};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const SCENE: &str = r##"<?xml version='1.0'?>
<scene xmlns:host='urn:n4:fixture' width='48' height='40' frame-rate='16'>
  <!-- Keep this comment and the spelling of every unrelated attribute. -->
  <shape host:label='Panel &amp; matte'>
    <rect anchor-u='0' anchor-v='0' offset-x='0' offset-y='0' width='16.00' height='12' />
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
    <mask type='geometry'><shape><rect anchor-u='0' anchor-v='0' offset-x='2' offset-y='2' width='18' height='8'/></shape></mask>
  </shape>
  <shape host:label='Caption'>
    <text x='4' y='22' font-family='NCF Arithmetic' font-size='10' inline-size='17' line-height='10'>AA AA</text>
    <fill><paint><solid color='#FFFFFFFF'/></paint></fill>
  </shape>
  <sequence begin='2f' dur='0.125s' source-start='0s'>
    <sequence begin='1/16s' dur='1f' source-start='0s'>
      <shape><rect anchor-u='0' anchor-v='0' offset-x='30' offset-y='4' width='12' height='8'/><fill><paint><solid color='#00FF00FF'/></paint></fill></shape>
    </sequence>
  </sequence>
</scene>
"##;
const FONT: &[u8] = include_bytes!("../../../ncf/conformance/attached-drawables/arithmetic.ttf");
const BACKDROP_PANEL: &str = include_str!("../../../ncf/conformance/backdrop/panel.nothing");
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const CLEAR: [u8; 4] = [0; 4];
const BLACK: [u8; 4] = [0, 0, 0, 255];
const HOVER_SCENE: &str = r##"<scene width='160' height='96' frame-rate='24'>
  <shape>
    <rect anchor-u='0' anchor-v='0' offset-x='52' offset-y='36' width='56' height='24'/>
    <fill><paint><solid color='#008000FF'/></paint></fill>
  </shape>
  <shape translate-x='0.00'>
    <rect anchor-u='0' anchor-v='0' offset-x='12' offset-y='12' width='136' height='72'/>
    <fill><paint><solid color='#FF0000FF'/></paint></fill>
  </shape>
</scene>"##;
const HOVER_INDEX: &str = "composition fps 24/1 size 160x96\n[0,3) V1 overlap.nothing\n";

fn hover_fixture() -> Result<tempfile::TempDir> {
    let dir = tempfile::tempdir()?;
    fs::write(dir.path().join("composition.timeline"), HOVER_INDEX)?;
    fs::write(dir.path().join("overlap.nothing"), HOVER_SCENE)?;
    Ok(dir)
}

fn hover_layer(index: usize) -> Value {
    json!({"occurrence":"V1:overlap.nothing@0","layers":[index]})
}

#[test]
fn deep_scenes_open_even_when_the_inspector_omits_descendants() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("nested.nothing");
    fs::write(
        &path,
        format!(
            "<scene width='64' height='64'>{}{}</scene>",
            "<group>".repeat(8192),
            "</group>".repeat(8192)
        ),
    )?;
    let mut session = EditorSession::open(&path)?;
    let inspection = session.dispatch(EditorCommand::Inspect)?;
    let definitions = inspection["definitions"]
        .as_object()
        .context("definitions")?;
    let mut layer = &definitions.values().next().context("scene")?["layers"][0];
    while let Some(child) = layer["children"].get(0) {
        layer = child;
    }
    assert_eq!(layer["authoredPath"].as_array().unwrap().len(), 256);
    assert!(layer["info"][0].as_str().unwrap().contains("omitted"));
    Ok(())
}

fn hud_pixel(image: &HudImage, [x, y]: [u32; 2]) -> [u8; 4] {
    let x = x - image.origin[0];
    let y = y - image.origin[1];
    assert!(x < image.size[0] && y < image.size[1]);
    let offset = (4 * (y * image.size[0] + x)) as usize;
    image.rgba[offset..offset + 4].try_into().unwrap()
}

#[test]
fn addressed_hover_shows_an_occluded_layer_on_its_displayed_frame() -> Result<()> {
    let dir = hover_fixture()?;
    let mut session = EditorSession::open_saving(dir.path(), Saving::Manual)?;
    let command = |session: &mut EditorSession, request| -> Result<Value> {
        let reply = session.dispatch_with_picture(serde_json::from_value(request)?)?;
        assert!(reply.transition.is_none());
        Ok(reply.result)
    };
    let set = |revision, frame, layer| json!({"op":"setHover","revision":revision,"frame":frame,"layer":layer});
    let clear = json!({"op":"clearHover","revision":0});
    let back = hover_layer(0);
    let front = hover_layer(1);
    let pick = command(
        &mut session,
        json!({"op":"hitTest","revision":0,"frame":1,"point":[80,48]}),
    )?;
    assert_eq!(pick["hits"][0], front);
    let selected = command(
        &mut session,
        json!({"op":"select","revision":0,"target":{"kind":"layer","occurrence":front["occurrence"],"layers":front["layers"]}}),
    )?;
    let selection_only = session.render_hud(1, None)?.context("selection HUD")?;
    let selection_pixel = hud_pixel(&selection_only, [80, 12]);
    assert_ne!(selection_pixel, CLEAR);
    assert_eq!(hud_pixel(&selection_only, [52, 48]), CLEAR);
    command(
        &mut session,
        json!({"op":"viewportInput","revision":0,"frame":1,"phase":"hover","point":[6,6],"pixel":1,"alt":true}),
    )?;
    let measuring = session.render_hud(1, None)?.context("measurement HUD")?;
    assert_ne!(measuring.rgba, selection_only.rgba);

    let hovered = command(&mut session, set(0, 1, back.clone()))?;
    let image = session.render_hud(1, None)?.context("hover HUD")?;
    assert_eq!(hud_pixel(&image, [80, 12]), selection_pixel);
    assert_ne!(hud_pixel(&image, [52, 48]), CLEAR);
    let other_frame = session.render_hud(0, None)?.context("other frame HUD")?;
    assert_eq!(hud_pixel(&other_frame, [52, 48]), CLEAR);
    assert_eq!(hovered["hover"], back);
    assert_ne!(hovered["hudVersion"], selected["hudVersion"]);
    for field in [
        "frame",
        "selection",
        "selections",
        "revision",
        "dirty",
        "canUndo",
        "canRedo",
    ] {
        assert_eq!(hovered[field], selected[field], "{field}");
    }
    assert_eq!(command(&mut session, set(0, 1, back.clone()))?, hovered);
    for (request, code) in [
        (set(1, 1, back.clone()), "staleRevision"),
        (set(0, 3, back.clone()), "invalidFrame"),
        (set(0, 1, hover_layer(20)), "invalidTarget"),
        (json!({"op":"clearHover","revision":1}), "staleRevision"),
    ] {
        assert_eq!(
            session
                .dispatch(serde_json::from_value(request)?)
                .unwrap_err()
                .code,
            code
        );
        assert_eq!(serde_json::to_value(session.state())?, hovered);
    }
    assert!(command(&mut session, set(0, 1, front))?["hover"].is_null());
    command(&mut session, set(0, 1, back.clone()))?;
    let cleared = command(&mut session, clear.clone())?;
    assert!(cleared["hover"].is_null());
    assert_eq!(command(&mut session, clear.clone())?, cleared);
    let image = session.render_hud(1, None)?.context("cleared HUD")?;
    assert_eq!(hud_pixel(&image, [52, 48]), CLEAR);

    command(&mut session, set(0, 1, back.clone()))?;
    let left = command(
        &mut session,
        json!({"op":"viewportInput","revision":0,"frame":1,"phase":"leave"}),
    )?;
    assert!(left["state"]["hover"].is_null());
    command(&mut session, set(0, 0, back.clone()))?;
    let held = command(
        &mut session,
        json!({"op":"viewportInput","revision":0,"frame":0,"phase":"down","pointer":1,"point":[12,12],"pixel":1,"time":1}),
    )?;
    let held = &held["state"];
    assert_eq!(held["viewportGesture"]["kind"], "transform");
    assert!(held["hover"].is_null());
    assert_eq!(&command(&mut session, set(0, 0, back))?, held);
    assert_eq!(&command(&mut session, clear)?, held);
    assert_eq!(
        fs::read_to_string(dir.path().join("overlap.nothing"))?,
        HOVER_SCENE
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("composition.timeline"))?,
        HOVER_INDEX
    );
    Ok(())
}

#[test]
fn addressed_hover_defers_writeback_and_expires_at_a_metadata_revision() -> Result<()> {
    let dir = hover_fixture()?;
    let mut session = EditorSession::open(dir.path())?;
    let artwork = dir.path().join("overlap.nothing");
    let set_property = |revision, value| json!({"op":"setProperty","revision":revision,"layer":hover_layer(1),"property":"translate-x","value":value,"continues":true});
    let set_hover =
        |revision| json!({"op":"setHover","revision":revision,"frame":1,"layer":hover_layer(0)});
    session.dispatch(serde_json::from_value(set_property(0, 8))?)?;
    for request in [set_hover(1), json!({"op":"clearHover","revision":1})] {
        let reply = session.dispatch_with_picture(serde_json::from_value(request)?)?;
        assert!(reply.transition.is_none());
        assert_eq!(reply.result["dirty"], true);
        assert_eq!(fs::read_to_string(&artwork)?, HOVER_SCENE);
    }
    session.dispatch(serde_json::from_value(set_property(1, 9))?)?;
    assert_eq!(fs::read_to_string(&artwork)?, HOVER_SCENE);
    session.dispatch(serde_json::from_value(json!({"op":"endRun","revision":2}))?)?;
    assert_ne!(fs::read_to_string(&artwork)?, HOVER_SCENE);
    let undone = session.dispatch(serde_json::from_value(json!({"op":"undo","revision":2}))?)?;
    assert_eq!(undone["state"]["canUndo"], false);
    assert_eq!(fs::read_to_string(&artwork)?, HOVER_SCENE);

    let hovered = session.dispatch(serde_json::from_value(set_hover(3))?)?;
    assert_eq!(hovered["hover"], hover_layer(0));
    let marker = session.dispatch_with_picture(serde_json::from_value(json!({
        "op":"addMarker","revision":3,"scope":"root","markerId":"cue",
        "span":{"kind":"point","at":{"kind":"frames","frame":1}}
    }))?)?;
    assert!(matches!(
        marker.transition,
        Some(EditorTransition::Metadata(_))
    ));
    assert_eq!(marker.result["state"]["revision"], 4);
    assert!(marker.result["state"]["hover"].is_null());
    Ok(())
}

fn fixture(root: &Path) -> Result<()> {
    fs::write(root.join("art.nothing"), SCENE)?;
    fs::write(root.join("arithmetic.ttf"), FONT)?;
    fs::write(
        root.join("ncf-fonts.json"),
        r#"[{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf","face-index":0}]"#,
    )?;
    Ok(())
}

#[test]
fn a_geometry_resize_does_not_offer_shot_scope_for_linked_or_placed_artwork() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::write(
        root.join("card.nothing"),
        r##"<scene width="160" height="96" frame-rate="24">
          <shape translate-x="24" translate-y="24"><rect anchor-u="0" anchor-v="0" width="72" height="32"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape>
        </scene>"##,
    )?;
    for (file, source) in [
        ("wrapper.nothing", "nest.nothing"),
        ("nest.nothing", "card.nothing"),
    ] {
        fs::write(
            root.join(file),
            format!(
                r#"<scene width="160" height="96" frame-rate="24">
                  <sequence href="./{source}" begin="0f" dur="12f" source-start="0s"/>
                </scene>"#
            ),
        )?;
    }

    let wanted = json!({"kind":"layer","occurrence":"V1:card.nothing@0","layers":[0]});
    let run = |session: &mut EditorSession, command: Value| -> Result<Value> {
        let command: EditorCommand = serde_json::from_value(command)?;
        session
            .dispatch(command)
            .map_err(|error| anyhow::anyhow!("{}: {}", error.code, error.message))
    };
    for second in [None, Some("card.nothing"), Some("wrapper.nothing")] {
        let index = "composition fps 24/1 size 160x96\n[0,12) V1 card.nothing\n";
        let trial = second.map_or_else(
            || index.to_owned(),
            |name| format!("{index}[12,24) V1 {name}\n"),
        );
        let path = root.join("composition.timeline");
        fs::write(&path, trial)?;
        let mut session = EditorSession::open_saving(&path, Saving::Manual)?;
        run(
            &mut session,
            json!({"op":"select","revision":0,"target":wanted}),
        )?;
        for mode in ["geometryAtPlayhead", "geometryWholeShot"] {
            run(
                &mut session,
                json!({"op":"setResizeMode","revision":0,"mode":mode}),
            )?;
            let hit = run(
                &mut session,
                json!({"op":"handleAt","revision":0,"frame":6,"point":[96,40]}),
            )?;
            assert_eq!(
                hit["handle"]["kind"] == "resizeGeometry",
                second.is_none(),
                "{second:?} {mode}: {hit}"
            );
        }
    }
    Ok(())
}

fn run(command: &mut Command) -> Result<Vec<u8>> {
    let output = command.output()?;
    ensure!(
        output.status.success(),
        "{command:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(output.stdout)
}

fn editor(path: &Path, requests: &[Value]) -> Result<Vec<Value>> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_nothing"));
    let mut child = command
        .args(["editor", "--manual-save"])
        .arg(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().context("editor input pipe")?;
    for (index, request) in requests.iter().enumerate() {
        let mut request = request.clone();
        request["id"] = json!(index);
        writeln!(input, "{request}")?;
    }
    drop(input);
    let output = child.wait_with_output()?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let mut replies = Vec::new();
    for line in std::str::from_utf8(&output.stdout)?.lines() {
        let reply: Value = serde_json::from_str(line)?;
        if reply.get("id").is_some() {
            ensure!(reply.get("error").is_none(), "{reply}");
            assert_eq!(reply["id"], json!(replies.len()));
            replies.push(reply["result"].clone());
        }
    }
    assert_eq!(replies.len(), requests.len());
    Ok(replies)
}

fn read_png_at_size(path: &Path, size: [u32; 2]) -> Result<Vec<u8>> {
    let mut reader =
        png::Decoder::new(std::io::BufReader::new(fs::File::open(path)?)).read_info()?;
    assert_eq!([reader.info().width, reader.info().height], size);
    let mut rgba = vec![0; reader.output_buffer_size().context("PNG byte count")?];
    reader.next_frame(&mut rgba)?;
    Ok(rgba)
}

fn read_png(path: &Path) -> Result<Vec<u8>> {
    read_png_at_size(path, [48, 40])
}

fn render_caption(project: &Path, output: &Path) -> Result<(Vec<u8>, String)> {
    let result = Command::new(env!("CARGO_BIN_EXE_nothing"))
        .arg("render")
        .arg(project)
        .args(["--frames", "0", "--out"])
        .arg(output)
        .output()?;
    let stderr = String::from_utf8(result.stderr)?;
    ensure!(
        result.status.success(),
        "render {}: {stderr}",
        project.display()
    );
    Ok((
        read_png_at_size(&output.join("000-f0000.png"), [120, 80])?,
        stderr,
    ))
}

#[test]
fn measurement_uses_the_opened_entry_fonts_even_with_offline_media() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let edit = root.join("edit");
    fs::create_dir(&edit)?;
    fs::write(
        edit.join("composition.timeline"),
        "composition fps 24/1 size 480x96\n[0,1) V1 offline.mp4\n",
    )?;
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/fonts");
    for (folder, face) in [
        (root, "N4GridSans.ttf"),
        (edit.as_path(), "Aileron-Black.otf"),
    ] {
        fs::write(
            folder.join("master.nothing"),
            r#"<scene width="480" height="96"/>"#,
        )?;
        fs::copy(fixture.join(face), folder.join("face"))?;
        fs::write(
            folder.join("ncf-fonts.json"),
            r#"[{"family":"Arial","weight":900,"path":"face"}]"#,
        )?;
    }
    let query = |entry: Option<&str>, family: &str| -> Result<Value> {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nothing"));
        command.current_dir(root).arg("measure-text");
        if let Some(path) = entry {
            command.args(["--entry", path]);
        }
        let mut child = command
            .args(["--font-family", family])
            .args(["--font-size", "42", "--font-weight", "900"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        child.stdin.take().unwrap().write_all(b"Double Cherry")?;
        let output = child.wait_with_output()?;
        if !output.status.success() {
            assert!(output.stdout.is_empty());
            anyhow::bail!("{}", String::from_utf8_lossy(&output.stderr));
        }
        Ok(serde_json::from_slice(&output.stdout)?)
    };
    let measure = |entry: &str, family: &str| query(Some(entry), family);
    let line = measure("edit", "Arial")?;
    assert_eq!(line, measure("edit/composition.timeline", "Arial")?);
    assert_eq!(line, measure("edit/master.nothing", "Arial")?);
    assert_eq!(line["clusters"][0]["start"], 0);
    assert_eq!(line["clusters"][12]["end"], 13);
    let grid = measure("master.nothing", "Arial")?;
    assert!((line["advance"].as_f64().unwrap() - 301.938).abs() < 1e-6);
    assert!((grid["advance"].as_f64().unwrap() - 291.270).abs() < 1e-6);

    let moved = root.join("moved");
    fs::rename(&edit, &moved)?;
    assert_eq!(line, measure("moved", "Arial")?);
    for bad in ["edit/master.nothing", "face", "."] {
        assert!(
            measure(bad, "Arial")
                .unwrap_err()
                .to_string()
                .contains("entry")
        );
    }
    let missing = measure("moved", "Unbound").unwrap_err();
    assert!(
        missing.to_string().contains("missing font family"),
        "{missing}"
    );
    fs::rename(moved.join("face"), moved.join("offline"))?;
    let missing = measure("moved", "Arial").unwrap_err();
    assert!(missing.to_string().contains("read font"), "{missing}");

    // Even an empty manifest is authoritative. A host face becomes eligible
    // only after removing the manifest altogether.
    let manifest = moved.join("ncf-fonts.json");
    fs::write(&manifest, "[]")?;
    let empty = measure("moved", "Arial").unwrap_err();
    assert!(empty.to_string().contains("missing font family"), "{empty}");
    #[cfg(target_os = "macos")]
    {
        fs::rename(&manifest, moved.join("saved.json"))?;
        let installed = query(None, "Helvetica Neue")?;
        assert_eq!(measure("moved", "Helvetica Neue")?, installed);
    }
    Ok(())
}

#[test]
fn project_font_report_groups_authored_sites_and_preserves_source() -> Result<()> {
    const INDEX: &str = "composition fps 24/1 size 48x40\n[0,1) V1 nested\n[1,2) V1 nested\n";
    const NESTED: &str = "composition fps 24/1 size 48x40\ntrack V2 off\n[0,1) V1 wrapper.nothing\n[0,1) V2 caption.nothing\n";
    const WRAPPER: &str = r#"<scene width="48" height="40" frame-rate="24">
  <sequence href="caption.nothing" begin="0f" dur="1f" source-start="0s"/>
</scene>"#;
    const CAPTION: &str = r##"<scene width="48" height="40" frame-rate="24">
  <shape>
    <text x="4" y="18" font-size="10" font-family="Absent Caption">A<span font-weight="700">A</span></text>
    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
  </shape>
  <shape>
    <text x="4" y="32" font-size="10" font-family="NCF Arithmetic" font-weight="900">A<animate attributeName="font-weight">
      <key frame="0" value="850" ease="hold"/>
      <key frame="1" value="700"/>
    </animate></text>
    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
  </shape>
</scene>"##;
    const ARITHMETIC: &str = r#"{"family":"NCF Arithmetic","weight":400,"path":"arithmetic.ttf"}"#;
    const CAPTION_FACE: &str =
        r#"{"family":"Absent Caption","weight":400,"path":"arithmetic.ttf"}"#;

    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let nested = root.join("nested");
    fs::create_dir(&nested)?;
    fs::write(root.join("composition.timeline"), INDEX)?;
    fs::write(nested.join("composition.timeline"), NESTED)?;
    fs::write(nested.join("wrapper.nothing"), WRAPPER)?;
    fs::write(nested.join("caption.nothing"), CAPTION)?;
    fs::write(root.join("arithmetic.ttf"), FONT)?;
    let manifest = root.join("ncf-fonts.json");
    fs::write(&manifest, format!("[{ARITHMETIC}]"))?;

    let font_report = || -> Result<Value> {
        let output = Command::new(env!("CARGO_BIN_EXE_nothing"))
            .arg("fonts")
            .arg(root)
            .output()?;
        let stderr = String::from_utf8(output.stderr)?;
        ensure!(output.status.success(), "fonts: {stderr}");
        assert!(stderr.is_empty(), "{stderr}");
        Ok(serde_json::from_slice(&output.stdout)?)
    };
    let report = font_report()?;
    let families = report["missingFamilies"]
        .as_array()
        .context("missingFamilies")?;
    assert_eq!(families.len(), 1, "{report}");
    assert_eq!(families[0]["family"], "Absent Caption");
    let uses = families[0]["uses"].as_array().context("uses")?;
    assert_eq!(uses.len(), 2, "{report}");
    for (site, (element, weight)) in uses.iter().zip([("text", 400), ("span", 700)]) {
        assert_eq!(site["file"], "nested/caption.nothing");
        assert_eq!(site["line"], 3);
        assert!(site["column"].as_u64().is_some_and(|column| column > 0));
        assert_eq!(site["element"], element);
        assert_eq!(site["weight"], weight);
        assert_eq!(site["substitute"], "NCF Arithmetic");
    }

    let validation = Command::new(env!("CARGO_BIN_EXE_nothing"))
        .arg("check")
        .arg(root)
        .output()?;
    let stderr = String::from_utf8(validation.stderr)?;
    ensure!(validation.status.success(), "check: {stderr}");
    assert_eq!(stderr.matches("missing font family").count(), 1, "{stderr}");
    let validated: Value = serde_json::from_slice(&validation.stdout)?;
    assert_eq!(validated["missingFamilies"], report["missingFamilies"]);
    assert!(validated["details"].is_array());
    assert!(validated["detail_files"].is_object());

    let output = Command::new(env!("CARGO_BIN_EXE_nothing"))
        .arg("render")
        .arg(root)
        .args(["--frames", "0,1", "--out"])
        .arg(root.join("frames"))
        .output()?;
    let stderr = String::from_utf8(output.stderr)?;
    ensure!(output.status.success(), "render: {stderr}");
    assert_eq!(
        stderr.matches("[missing_font_family]").count(),
        2,
        "{stderr}"
    );
    assert!(stderr.contains("Absent Caption"), "{stderr}");
    assert!(stderr.contains("nested/caption.nothing:3:"), "{stderr}");
    assert!(stderr.contains("NCF Arithmetic"), "{stderr}");
    assert!(!stderr.contains("missing glyph"), "{stderr}");

    let receipt: Value = serde_json::from_slice(&fs::read(root.join("frames/receipt.json"))?)?;
    assert_eq!(receipt["diagnostics"].as_array().unwrap().len(), 2);
    assert_eq!(receipt["diagnostics"][0]["ranges"], json!([[0, 2]]));
    for frame in receipt["frames"].as_array().unwrap() {
        assert_eq!(frame["diagnostics"][0]["code"], "missing_font_family");
        assert_eq!(frame["diagnostics"][0]["recovery"], "font_substitute");
    }

    let thumbnail = root.join("thumbnail.png");
    let output = Command::new(env!("CARGO_BIN_EXE_nothing"))
        .arg("thumbnail")
        .arg(root)
        .args(["--frame", "0", "--width", "48", "--out"])
        .arg(&thumbnail)
        .output()?;
    let stderr = String::from_utf8(output.stderr)?;
    ensure!(output.status.success(), "thumbnail: {stderr}");
    assert_eq!(
        stderr.matches("[missing_font_family]").count(),
        2,
        "{stderr}"
    );
    assert!(
        read_png(&thumbnail)?
            .chunks_exact(4)
            .any(|pixel| pixel[0] > 0)
    );

    let movie = root.join("film.mp4");
    let output = Command::new(env!("CARGO_BIN_EXE_nothing"))
        .arg("export")
        .arg(root)
        .arg("--out")
        .arg(&movie)
        .output()?;
    let stderr = String::from_utf8(output.stderr)?;
    ensure!(output.status.success(), "export: {stderr}");
    assert_eq!(
        stderr.matches("[missing_font_family]").count(),
        2,
        "{stderr}"
    );
    let receipt: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(receipt["diagnostics"][0]["ranges"], json!([[0, 2]]));
    assert!(movie.metadata()?.len() > 0);

    for (command, options, file) in [
        ("render", vec!["--frames", "0"], "strict-frames"),
        ("thumbnail", vec!["--frame", "0"], "strict-thumbnail.png"),
        ("export", vec![], "strict-film.mp4"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_nothing"))
            .arg(command)
            .arg(root)
            .args(options)
            .args(["--strict", "--out"])
            .arg(root.join(file))
            .output()?;
        let stderr = String::from_utf8(output.stderr)?;
        assert!(
            !output.status.success(),
            "{command} accepted a substituted family"
        );
        assert!(stderr.contains("error [missing_font_family]"), "{stderr}");
        assert!(!root.join(file).exists());
    }

    fs::write(&manifest, format!("[{ARITHMETIC},{CAPTION_FACE}]"))?;
    assert_eq!(font_report()?, json!({"missingFamilies": []}));
    assert_eq!(
        fs::read(nested.join("caption.nothing"))?,
        CAPTION.as_bytes()
    );
    assert_eq!(
        fs::read(nested.join("wrapper.nothing"))?,
        WRAPPER.as_bytes()
    );
    assert_eq!(
        fs::read(nested.join("composition.timeline"))?,
        NESTED.as_bytes()
    );
    assert_eq!(
        fs::read(root.join("composition.timeline"))?,
        INDEX.as_bytes()
    );

    // Font inspection should still work if the movie would fail media preflight.
    fs::write(root.join("unavailable.mov"), b"not a movie")?;
    fs::write(
        root.join("composition.timeline"),
        format!("{INDEX}[2,3) V1 unavailable.mov\n"),
    )?;
    assert_eq!(font_report()?, json!({"missingFamilies": []}));
    fs::remove_file(root.join("unavailable.mov"))?;
    fs::write(&manifest, format!("[{ARITHMETIC}]"))?;
    fs::write(
        nested.join("caption.nothing"),
        CAPTION.replace(
            "</scene>",
            r#"<shape><rect width="12" height="12"/>
<fill><paint><image href="offline.png"/></paint></fill></shape>
</scene>"#,
        ),
    )?;
    assert_eq!(font_report()?, report);
    Ok(())
}

#[test]
fn pinned_caption_fallback_survives_save_reopen_and_project_move() -> Result<()> {
    const CAPTION: &str = include_str!("../../../ncf/conformance/fonts/caption.nothing");
    const TIMELINE: &str = "composition fps 24/1 size 120x80\n[0,1) V1 artwork/caption.nothing\n";
    const ARITHMETIC: &str =
        r#"{"family":"NCF Arithmetic","weight":400,"path":"fonts/arithmetic.ttf"}"#;
    const SERIF: &str = r#"{"family":"PT Serif","weight":400,"path":"fonts/serif.ttf"}"#;

    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let project = root.join("original");
    fs::create_dir_all(project.join("artwork"))?;
    fs::create_dir_all(project.join("fonts"))?;
    let index = project.join("composition.timeline");
    let scene = project.join("artwork/caption.nothing");
    let manifest = project.join("ncf-fonts.json");
    let both = format!("[{ARITHMETIC},{SERIF}]");
    fs::write(&index, TIMELINE)?;
    fs::write(&scene, CAPTION)?;
    fs::write(&manifest, &both)?;
    fs::write(project.join("fonts/arithmetic.ttf"), FONT)?;
    fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf"),
        project.join("fonts/serif.ttf"),
    )?;

    let (original, stderr) = render_caption(&project, &root.join("original-frames"))?;
    assert!(!stderr.contains("missing font family"), "{stderr}");
    assert!(!stderr.contains("missing glyph"), "{stderr}");
    let ink_in_rows = |rgba: &[u8], first: usize, end: usize| {
        rgba[first * 120 * 4..end * 120 * 4]
            .chunks_exact(4)
            .any(|pixel| pixel[0] > 0)
    };
    assert!(ink_in_rows(&original, 4, 25));
    assert!(ink_in_rows(&original, 30, 52));
    let control = CAPTION.replace("ЖЖ", r#"<span font-family="PT Serif">ЖЖ</span>"#);
    fs::write(&scene, control)?;
    let (explicit, _) = render_caption(&project, &root.join("explicit-frames"))?;
    assert_eq!(
        original, explicit,
        "coverage fallback should match the authored span"
    );
    let cluster = "A\u{301}";
    fs::write(&scene, CAPTION.replace("ЖЖ", cluster))?;
    let (combining, stderr) = render_caption(&project, &root.join("combining-frames"))?;
    assert!(!stderr.contains("missing glyph"), "{stderr}");
    let span = format!(r#"<span font-family="PT Serif">{cluster}</span>"#);
    fs::write(&scene, CAPTION.replace("ЖЖ", &span))?;
    let (explicit_cluster, _) = render_caption(&project, &root.join("explicit-cluster-frames"))?;
    assert_eq!(
        combining, explicit_cluster,
        "use one face for the whole grapheme"
    );
    fs::write(&scene, CAPTION)?;

    fs::write(&manifest, format!("[{ARITHMETIC}]"))?;
    let (exhausted, stderr) = render_caption(&project, &root.join("exhausted-frames"))?;
    assert!(
        stderr.contains("missing glyph") && stderr.contains("Ж"),
        "{stderr}"
    );
    assert!(
        stderr.contains("3..5") && stderr.contains("5..7"),
        "{stderr}"
    );
    assert_eq!(&exhausted[..30 * 120 * 4], &original[..30 * 120 * 4]);
    assert!(
        ink_in_rows(&exhausted, 30, 52),
        "missing-glyph marks should be visible"
    );
    assert_ne!(
        exhausted, original,
        "uncovered Cyrillic should produce missing-glyph marks"
    );

    let serif_only = format!("[{SERIF}]");
    fs::write(&manifest, &serif_only)?;
    let (substitute, stderr) = render_caption(&project, &root.join("substitute-frames"))?;
    assert!(
        stderr.contains("missing font family") && stderr.contains("NCF Arithmetic"),
        "{stderr}"
    );
    assert!(stderr.contains("caption.nothing"), "{stderr}");
    assert!(!stderr.contains("missing glyph"), "{stderr}");
    assert!(ink_in_rows(&substitute, 4, 25));
    assert_ne!(substitute, original);
    fs::write(&scene, CAPTION.replace("NCF Arithmetic", "PT Serif"))?;
    let (explicit_serif, _) = render_caption(&project, &root.join("explicit-serif-frames"))?;
    assert_eq!(substitute, explicit_serif);
    fs::write(&scene, CAPTION)?;

    editor(&index, &[json!({"op":"save","revision":0})])?;
    assert_eq!(fs::read(&scene)?, CAPTION.as_bytes());
    assert_eq!(fs::read(&index)?, TIMELINE.as_bytes());
    assert_eq!(fs::read(&manifest)?, serif_only.as_bytes());
    let (reopened, _) = render_caption(&project, &root.join("reopened-frames"))?;
    assert_eq!(reopened, substitute);

    fs::write(&manifest, both)?;
    let (recovered, _) = render_caption(&project, &root.join("recovered-frames"))?;
    assert_eq!(recovered, original);
    let relocated = root.join("relocated");
    fs::rename(project, &relocated)?;
    let (moved, _) = render_caption(&relocated, &root.join("relocated-frames"))?;
    assert_eq!(moved, original);
    Ok(())
}

#[cfg(target_os = "macos")]
#[test]
fn unbound_caption_resolves_an_installed_font() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("caption.nothing");
    let source = include_str!("../../../ncf/conformance/fonts/caption.nothing")
        .replace("NCF Arithmetic", "Helvetica")
        .replace("AA ЖЖ", "Hello");
    fs::write(&scene, &source)?;
    let (pixels, stderr) = render_caption(&scene, &dir.path().join("frames"))?;
    assert!(!stderr.contains("missing font family"), "{stderr}");
    assert!(!stderr.contains("missing glyph"), "{stderr}");
    assert!(pixels.chunks_exact(4).any(|pixel| pixel == [255; 4]));

    fs::write(
        &scene,
        source.replace("Helvetica", "Absent NCF Test Family"),
    )?;
    let (substitute, stderr) = render_caption(&scene, &dir.path().join("substitute-frames"))?;
    assert!(
        stderr.contains("missing font family \"Absent NCF Test Family\""),
        "{stderr}"
    );
    assert!(substitute.chunks_exact(4).any(|pixel| pixel == [255; 4]));
    Ok(())
}

fn pixel(rgba: &[u8], [x, y]: [usize; 2]) -> [u8; 4] {
    pixel_at_width(rgba, 48, [x, y])
}

fn pixel_at_width(rgba: &[u8], width: usize, [x, y]: [usize; 2]) -> [u8; 4] {
    let start = (y * width + x) * 4;
    rgba[start..start + 4].try_into().unwrap()
}

fn render_receipt(source: &Path, output: &Path, frames: &str) -> Result<Value> {
    run(Command::new(env!("CARGO_BIN_EXE_nothing"))
        .arg("render")
        .arg(source)
        .args(["--frames", frames, "--out"])
        .arg(output))?;
    Ok(serde_json::from_slice(&fs::read(
        output.join("receipt.json"),
    )?)?)
}

#[test]
fn choosing_between_two_painters_is_an_error_that_says_so() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("still.nothing");
    fs::write(&scene, r##"<scene width="8" height="8"/>"##)?;
    for value in ["0", "1"] {
        let output = dir.path().join("frames");
        let result = Command::new(env!("CARGO_BIN_EXE_nothing"))
            .env("NOTHING_SKIA_GPU", value)
            .arg("render")
            .arg(&scene)
            .args(["--frames", "0", "--out"])
            .arg(&output)
            .output()?;
        assert!(!result.status.success());
        let said = String::from_utf8(result.stderr)?;
        assert!(
            said.contains("NOTHING_SKIA_GPU") && said.contains("only one now"),
            "{said}"
        );
        assert!(!output.exists());
    }
    Ok(())
}

#[test]
fn gradients_keep_all_stops_and_local_coordinates() -> Result<()> {
    use std::fmt::Write as _;

    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("ramps.nothing");
    let mut xml = String::from("<scene width='80' height='240' frame-rate='24'>");
    // Pixel centers land exactly on the eight intervals. The final two
    // colors have different alpha, so premultiplying before mixing is visible.
    let colors: [u32; 9] = [
        0xFF0000FF, 0x00FF00FF, 0x0000FFFF, 0xFFFF00FF, 0xFF00FFFF, 0x00FFFFFF, 0xFFFFFFFF,
        0xFF000040, 0x0000FFC0,
    ];
    for (row, (geometry, stops)) in [
        ("type='linear' x1='8.5' y1='0' x2='72.5' y2='0'", 0..9),
        // Endpoint padding takes seven and eight authored stops to nine.
        ("type='radial' cx='40.5' cy='24.5' r='40'", 1..8),
        ("type='sweep' cx='40.5' cy='24.5'", 0..8),
        ("type='diamond' cx='40.5' cy='24.5' rx='32' ry='16'", 0..9),
    ]
    .into_iter()
    .enumerate()
    {
        write!(
            xml,
            "<shape translate-y='{}'><rect anchor-u='0' anchor-v='0' width='80' height='48'/>
             <fill><paint><gradient gradientUnits='userSpaceOnUse' {geometry}>",
            row * 48
        )?;
        for i in stops {
            // On the diamond, cyan crosses magenta and is clamped to .5.
            let offset = if row == 3 && i == 5 {
                0.25
            } else {
                i as f32 / 8.
            };
            let color = colors[i];
            write!(xml, "<stop offset='{offset}' stop-color='#{color:08X}'/>")?;
        }
        xml.push_str("</gradient></paint></fill></shape>");
    }
    // The red and blue stops straddle the table's first row boundary.
    // They are only 1/4096 apart. A pixel halfway between needs both.
    xml.push_str(
        "<shape translate-y='192'><rect anchor-u='0' anchor-v='0' width='80' height='48'/>
         <fill><paint><gradient type='linear' gradientUnits='userSpaceOnUse'
          x1='-2008' y1='0' x2='2088' y2='0'>",
    );
    for i in 0..1023 {
        write!(
            xml,
            "<stop offset='{}' stop-color='#000000FF'/>",
            i as f32 / 4096.
        )?;
    }
    xml.push_str(
        "<stop offset='0.5' stop-color='#FF0000FF'/>
         <stop offset='0.500244140625' stop-color='#0000FFFF'/>
         <stop offset='1' stop-color='#0000FFFF'/></gradient></paint></fill></shape>",
    );
    xml.push_str("</scene>");
    fs::write(&scene, xml)?;

    let output = dir.path().join("frames");
    run(Command::new(env!("CARGO_BIN_EXE_nothing"))
        .arg("render")
        .arg(&scene)
        .args(["--strict", "--frames", "0", "--out"])
        .arg(&output))?;
    let receipt: Value = serde_json::from_slice(&fs::read(output.join("receipt.json"))?)?;
    assert_eq!(receipt["frames"][0]["render"]["painter"], "gpu");
    let rgba = read_png_at_size(&output.join("000-f0000.png"), [80, 240])?;
    let check = |row: usize, x: usize, y: usize, color: u32| {
        let actual = pixel_at_width(&rgba, 80, [x, row * 48 + y]);
        let expected = color.to_be_bytes();
        assert!(
            actual
                .into_iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(b) <= 2),
            "row {row} ({x}, {y}): {actual:?}, expected {expected:?}"
        );
    };
    for (i, color) in colors.into_iter().enumerate() {
        check(0, 8 + 8 * i, 24, color);
    }
    check(0, 68, 24, 0x80008080); // Straight RGBA halfway to the ninth stop.
    check(1, 40, 24, colors[1]); // Before the first radial stop.
    check(1, 46, 32, colors[2]); // Distance 10 over radius 40.
    check(1, 2, 24, colors[7]); // Beyond the last radial stop.
    check(2, 40, 24, colors[0]); // Sweep origin.
    check(2, 40, 34, colors[2]); // Clockwise quarter turn.
    check(2, 40, 14, colors[6]);
    // Approach the diamond's .5 with magenta, then leave with cyan.
    check(3, 34, 28, 0xFF8080FF);
    check(3, 32, 28, colors[5]);
    check(3, 28, 28, 0x80FFFFFF);
    check(4, 39, 24, 0xFF0000FF);
    check(4, 40, 24, 0x800080FF);
    check(4, 41, 24, 0x0000FFFF);
    Ok(())
}

#[test]
fn blends_masks_and_motion_show_the_pixels_worked_out_by_hand() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let scene = root.join("parity.nothing");
    fs::write(
        &scene,
        r##"<scene width="48" height="40" frame-rate="16">
  <shape>
    <rect anchor-u="0" anchor-v="0" offset-x="2" offset-y="2" width="44" height="10"/>
    <fill>
      <paint><gradient type="linear" gradientUnits="userSpaceOnUse" x1="8" y1="0" x2="40" y2="0">
        <stop offset="0" stop-color="#40C080FF"/>
        <stop offset="1" stop-color="#C04040FF"/>
      </gradient></paint>
      <paint blend-mode="multiply"><solid color="#FF4080FF"/></paint>
      <paint blend-mode="screen"><solid color="#004000FF"/></paint>
    </fill>
  </shape>
  <shape>
    <rect anchor-u="0" anchor-v="0" offset-x="2" offset-y="16" width="12" height="12"/>
    <fill><paint><solid color="#FF0000FF"/></paint></fill>
    <mask type="alpha"><shape>
      <rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="18" width="6" height="8"/>
      <fill><paint><solid color="#00000080"/></paint></fill>
    </shape></mask>
  </shape>
  <shape>
    <rect anchor-u="0" anchor-v="0" offset-x="17" offset-y="16" width="12" height="12"/>
    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
    <mask type="luminance"><shape>
      <rect anchor-u="0" anchor-v="0" offset-x="19" offset-y="18" width="6" height="8"/>
      <fill><paint><solid color="#00FF0080"/></paint></fill>
    </shape></mask>
  </shape>
  <shape translate-x="0">
    <rect anchor-u="0" anchor-v="0" offset-x="32" offset-y="18" width="5" height="8"/>
    <fill><paint><solid color="#0000FFFF"/></paint></fill>
    <animate attributeName="translate-x" fill="freeze">
      <key frame="0" value="0" ease="linear"/><key frame="2" value="8"/>
    </animate>
  </shape>
  <sequence href="cut.gif" begin="0f" dur="3f" source-start="0s" translate-x="2" translate-y="34"/>
  <shape>
    <rect anchor-u="0" anchor-v="0" offset-x="8" offset-y="34" width="2" height="1"/>
    <fill><paint><image href="swatch.png"/></paint></fill>
  </shape>
</scene>"##,
    )?;
    {
        let file = fs::File::create(root.join("cut.gif"))?;
        let mut gif = gif::Encoder::new(file, 2, 1, &[0, 0, 0, 255, 0, 0, 0, 255, 0])?;
        for color in [1, 2] {
            gif.write_frame(&gif::Frame {
                delay: 10,
                width: 2,
                height: 1,
                transparent: Some(0),
                dispose: gif::DisposalMethod::Background,
                buffer: std::borrow::Cow::Borrowed(&[color, 0]),
                ..Default::default()
            })?;
        }
    }
    {
        let mut png = png::Encoder::new(fs::File::create(root.join("swatch.png"))?, 2, 1);
        png.set_color(png::ColorType::Rgba);
        png.write_header()?
            .write_image_data(&[255, 255, 0, 255, 0, 0, 0, 0])?;
    }

    let output = root.join("frames");
    let receipt = render_receipt(&scene, &output, "0,2,1,0")?;
    let graphics = |index: usize| receipt["frames"][index]["trace"]["graphics"].clone();
    for index in 0..3 {
        assert_eq!(graphics(index)["ncf_gpu_paints"], 1, "frame {index}");
    }
    for index in 1..3 {
        assert_eq!(
            graphics(index)["ncf_part_hits"],
            1,
            "a moving frame keeps the unchanged artwork behind it"
        );
    }

    // Everything stands on whole pixels, so each can be worked out by hand.
    let expected = |frame: u32, [x, y]: [usize; 2]| -> [f64; 4] {
        let [x, y] = [x, y].map(|at| at as f64 + 0.5);
        let within = |[left, top]: [f64; 2], [right, bottom]: [f64; 2]| {
            (left..right).contains(&x) && (top..bottom).contains(&y)
        };
        let moved = 4. * f64::from(frame);
        if within([2., 2.], [46., 12.]) {
            let part = ((x - 8.) / 32.).clamp(0., 1.);
            let mix = |from: f64, to: f64| from + (to - from) * part;
            let bare = 255. - mix(192., 64.) * 64. / 255.;
            [
                mix(64., 192.),
                255. - bare * (255. - 64.) / 255.,
                mix(128., 64.) * 128. / 255.,
                255.,
            ]
        } else if within([4., 18.], [10., 26.]) {
            [255., 0., 0., 128.]
        } else if within([19., 18.], [25., 26.]) {
            [255., 255., 255., 0.7152 * 128.]
        } else if within([32. + moved, 18.], [37. + moved, 26.]) {
            [0., 0., 255., 255.]
        } else if within([2., 34.], [3., 35.]) {
            // The first picture of the movie holds for a tenth of a second.
            if frame < 2 { RED } else { GREEN }.map(f64::from)
        } else if within([8., 34.], [9., 35.]) {
            [255., 255., 0., 255.]
        } else {
            [0.; 4]
        }
    };
    for (name, frame) in [
        ("000-f0000.png", 0),
        ("001-f0002.png", 2),
        ("002-f0001.png", 1),
        ("003-f0000.png", 0),
    ] {
        let actual = read_png(&output.join(name))?;
        for (index, actual) in actual.chunks_exact(4).enumerate() {
            let at = [index % 48, index / 48];
            let expected = expected(frame, at);
            assert!(
                (actual.iter().zip(expected)).all(|(a, b)| (f64::from(*a) - b).abs() <= 2.),
                "{name} at {at:?}: {actual:?}, expected {expected:?}"
            );
        }
    }

    let opening = read_png(&output.join("000-f0000.png"))?;
    let moving = read_png(&output.join("001-f0002.png"))?;
    for (point, expected) in [
        ([5, 5], [64, 100, 64, 255]),
        ([43, 5], [192, 76, 32, 255]),
        ([5, 20], [255, 0, 0, 128]),
        ([20, 20], [255, 255, 255, 92]),
    ] {
        let actual = pixel(&opening, point);
        assert!(
            actual
                .into_iter()
                .zip(expected)
                .all(|(a, b)| a.abs_diff(b) <= 2),
            "at {point:?}: {actual:?}, expected {expected:?}"
        );
    }
    for point in [[12, 20], [27, 20], [3, 34], [47, 39]] {
        assert_eq!(pixel(&opening, point), CLEAR, "at {point:?}");
    }
    assert_eq!(pixel(&opening, [34, 20]), [0, 0, 255, 255]);
    assert_eq!(pixel(&moving, [34, 20]), CLEAR);
    assert_eq!(pixel(&moving, [42, 20]), [0, 0, 255, 255]);
    assert_eq!(pixel(&opening, [2, 34]), RED);
    assert_eq!(pixel(&moving, [2, 34]), GREEN);
    assert_eq!(pixel(&opening, [8, 34]), [255, 255, 0, 255]);
    assert_eq!(pixel(&opening, [9, 34]), CLEAR);
    assert_eq!(opening, read_png(&output.join("003-f0000.png"))?);
    Ok(())
}

#[test]
fn still_ncf_texture_is_reused_across_distinct_frames_and_placements() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::write(
        root.join("still.nothing"),
        r##"<scene width="48" height="40"><shape><rect anchor-u="0" anchor-v="0" offset-x="4" offset-y="4" width="12" height="8"/>
           <fill><paint><solid color="#FF0000FF"/></paint></fill></shape></scene>"##,
    )?;
    let index = root.join("composition.timeline");
    fs::write(
        &index,
        "composition fps 32/1 size 48x40\n[0,3) V1 still.nothing\n[3,8) V1 still.nothing in 2\n",
    )?;
    let output = root.join("frames");
    let receipt = render_receipt(&index, &output, "0,1,3,7")?;
    let frames = receipt["frames"].as_array().context("rendered frames")?;
    assert_eq!(frames.len(), 4);
    assert!(
        frames[0]["trace"]["graphics"]["ncf_gpu_paints"]
            .as_u64()
            .unwrap_or(0)
            > 0
    );
    let pixels = read_png(&output.join("000-f0000.png"))?;
    assert_eq!(pixel(&pixels, [6, 6]), RED);
    for frame in &frames[1..] {
        let stats = &frame["trace"]["graphics"];
        assert_eq!(stats["raster_paints"], 0);
        assert_eq!(stats["graphic_uploads"], 0);
        assert!(stats["raster_hits"].as_u64().unwrap_or(0) > 0);
        assert_eq!(
            pixels,
            read_png(&output.join(frame["file"].as_str().context("frame file")?))?
        );
    }
    Ok(())
}

#[test]
fn cli_keeps_backdrop_blur_and_source_shadow_independently_editable() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("panel.nothing");
    fs::write(&scene, BACKDROP_PANEL)?;
    let sample = |revision| json!({"op":"render","revision":revision,"frame":0,"points":[[21,2],[21,14],[25,14],[28,14],[51,16]]});
    let edit = |revision, elements: &[usize], attribute, value| json!({"op":"setNcfAttribute","revision":revision,"occurrence":"V1:scene@0","elements":elements,"attribute":attribute,"value":value});
    let opening = editor(
        &scene,
        &[
            sample(0),
            edit(0, &[1, 1, 0], "sigma", "3"),
            json!({"op":"save","revision":0}),
            edit(0, &[0, 1, 0, 0], "color", "#000000FF"),
            sample(1),
        ],
    )?;
    assert_eq!(fs::read_to_string(&scene)?, BACKDROP_PANEL);
    let original: [[u8; 4]; 5] = serde_json::from_value(opening[0]["pixels"].clone())?;
    assert_eq!(original[0], [255, 255, 255, 255]);
    assert_eq!(original[3], [255, 255, 0, 255]);
    let shadow = original[4];
    assert!(shadow[0] > 20 && shadow[1..3] == [0, 0] && shadow[3] == 255);
    let revised: [[u8; 4]; 5] = serde_json::from_value(opening[4]["pixels"].clone())?;
    assert_eq!(revised[0], BLACK);
    assert!(
        revised[1][2] < original[1][2],
        "repaint the changed backdrop"
    );

    let edited = editor(
        &scene,
        &[
            edit(0, &[1, 1, 0], "sigma", "0"),
            json!({"op":"save","revision":1}),
            sample(1),
        ],
    )?;
    let sharp: [[u8; 4]; 5] = serde_json::from_value(edited[2]["pixels"].clone())?;
    assert_eq!(
        fs::read_to_string(&scene)?,
        BACKDROP_PANEL.replace("sigma=\"3\"", "sigma=\"0\"")
    );
    assert!(original[1][2] < sharp[1][2]);
    assert!(original[2][2] > sharp[2][2]);
    for point in [0, 3, 4] {
        assert_eq!(original[point], sharp[point]);
    }
    let moved_shadow = editor(&scene, &[edit(0, &[1, 3, 0], "dx", "0"), sample(1)])?;
    assert_eq!(moved_shadow[1]["pixels"][0], json!(sharp[0]));
    assert_eq!(moved_shadow[1]["pixels"][1], json!(sharp[1]));
    assert_eq!(moved_shadow[1]["pixels"][4], json!(BLACK));
    Ok(())
}

/// The pixels of the scene in the next test while its white stripe is moved
/// this far, worked out from `ncf/spec/filters.md` alone. Every edge in it lies
/// between two pixels.
fn worked_out(moved: usize) -> Vec<[f64; 3]> {
    const WIDTH: usize = 64;
    const HEIGHT: usize = 32;
    let light = |stored: f64| {
        if stored <= 0.04045 {
            stored / 12.92
        } else {
            ((stored + 0.055) / 1.055).powf(2.4)
        }
    };
    let stored = |light: f64| {
        if light <= 0.0031308 {
            light * 12.92
        } else {
            1.055 * light.powf(1. / 2.4) - 0.055
        }
    };
    let within = |at: [usize; 2], from: [usize; 2], to: [usize; 2]| {
        (0..2).all(|axis| (from[axis]..to[axis]).contains(&at[axis]))
    };
    // What stands behind the glass, as light. All of it is black or full, and
    // so it is stored like that, too.
    let behind = |at: [usize; 2]| {
        if within(at, [20 + moved, 0], [24 + moved, HEIGHT]) {
            [1.; 3]
        } else if within(at, [2, 27], [6, 30]) {
            [1., 0., 0.]
        } else {
            [0.; 3]
        }
    };
    let glass = |at: [usize; 2]| within(at, [10, 6], [50, 24]);
    // The glass softens it with a Gaussian. Past the edges of the scene its
    // outermost pixels go on.
    let softened = |[x, y]: [usize; 2]| {
        let mut sum = [0.; 3];
        let mut all = 0.;
        for down in -15..=15_i32 {
            for across in -15..=15_i32 {
                let weight = (-f64::from(across.pow(2) + down.pow(2)) / (2. * 3. * 3.)).exp();
                let there = [
                    x.saturating_add_signed(across as isize).min(WIDTH - 1),
                    y.saturating_add_signed(down as isize).min(HEIGHT - 1),
                ];
                all += weight;
                for (sum, light) in sum.iter_mut().zip(behind(there)) {
                    *sum += weight * light;
                }
            }
        }
        sum.map(|light| stored(light / all))
    };
    let share = f64::from(0x30) / 255.;
    let tint = [0x30, 0x80, 0xC0].map(|part| light(f64::from(part) / 255.));
    let pixels = (0..WIDTH * HEIGHT).map(|pixel| {
        let at @ [x, y] = [pixel % WIDTH, pixel / WIDTH];
        if within(at, [28, 0], [30, HEIGHT]) {
            return [255., 255., 0.];
        }
        let below = if glass(at) { softened(at) } else { behind(at) };
        // The tint lies on its own red shadow. Both are mixed as light.
        let tinted = if glass(at) { share } else { 0. };
        let shaded = x >= 4 && y >= 2 && glass([x - 4, y - 2]);
        let shaded = if shaded { share * (1. - tinted) } else { 0. };
        let alpha = tinted + shaded;
        let mixed = [0, 1, 2].map(|part| {
            let red = if part == 0 { shaded } else { 0. };
            let light = tint[part] * tinted + red;
            let own = if alpha > 0. {
                stored(light / alpha)
            } else {
                0.
            };
            own * alpha + below[part] * (1. - alpha)
        });
        mixed.map(|part| part * 255.)
    });
    pixels.collect()
}

#[test]
fn a_moving_backdrop_reads_the_current_frame_and_reuses_the_static_prefix() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("moving.nothing");
    // Place a still patch before the moving stripe to exercise prefix reuse
    // and keep the stripe behind the backdrop reader at both instants.
    let motion = BACKDROP_PANEL.replacen(
        "<shape>",
        r##"<shape><rect anchor-u="0" anchor-v="0" offset-x="2" offset-y="27" width="4" height="3"/><fill><paint><solid color="#FF0000FF"/></paint></fill></shape>
        <shape>
          <animate attributeName="translate-x" fill="freeze">
            <key frame="0" value="0" ease="linear"/><key frame="2" value="12"/>
          </animate>"##,
        1,
    );
    // A round corner would split pixels.
    let motion = motion.replace("corner-radius=\"3\"", "corner-radius=\"0\"");
    fs::write(&scene, motion)?;
    let output = dir.path().join("frames");
    let receipt = render_receipt(&scene, &output, "0,2,1,0")?;
    let frames = receipt["frames"].as_array().context("rendered frames")?;
    assert_eq!(frames.len(), 4);
    let mut sampled = Vec::new();
    for (frame, number) in frames.iter().zip([0, 2, 1, 0]) {
        let name = frame["file"].as_str().context("frame file")?;
        let actual = read_png_at_size(&output.join(name), [64, 32])?;
        let expected = worked_out(number * 6);
        for (index, (actual, expected)) in actual.chunks_exact(4).zip(expected).enumerate() {
            let [red, green, blue] = expected;
            let expected = [red, green, blue, 255.];
            let mut parts = actual.iter().zip(expected);
            assert!(
                parts.all(|(&actual, expected)| (f64::from(actual) - expected).abs() <= 3.),
                "{name} at ({}, {}): {actual:?} instead of {expected:?}",
                index % 64,
                index / 64
            );
        }
        // Another program that has seen no other frame paints the same one.
        let alone = dir.path().join(format!("alone-{}", sampled.len()));
        render_receipt(&scene, &alone, &number.to_string())?;
        let alone = alone.join(format!("000-f{number:04}.png"));
        assert_eq!(actual, read_png_at_size(&alone, [64, 32])?, "{name}");
        sampled.push(pixel_at_width(&actual, 64, [21, 14])[2]);
    }
    assert_eq!(sampled[0], sampled[3]);
    assert!(sampled[0] > sampled[2] && sampled[2] > sampled[1]);
    for frame in &frames[1..] {
        let graphics = &frame["trace"]["graphics"];
        assert_eq!(graphics["ncf_part_hits"], 1, "the still patch is kept");
        assert_eq!(graphics["ncf_gpu_paints"], 1);
    }
    Ok(())
}

fn tone(root: &Path) -> Result<()> {
    run(Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "aevalsrc=0.25|-0.25:s=48000:d=1",
            "-c:a",
            "pcm_f32le",
        ])
        .arg(root.join("tone.wav")))?;
    Ok(())
}

fn stereo(pcm: &[u8], index: usize) -> [f32; 2] {
    [index * 8, index * 8 + 4]
        .map(|start| f32::from_le_bytes(pcm[start..start + 4].try_into().unwrap()))
}

#[test]
fn standalone_cli_samples_masks_text_and_nested_cuts_and_saves_source_bytes() -> Result<()> {
    let dir = tempfile::tempdir()?;
    fixture(dir.path())?;
    let scene = dir.path().join("art.nothing");
    let output = dir.path().join("frames");
    run(Command::new(env!("CARGO_BIN_EXE_nothing"))
        .arg("render")
        .arg(&scene)
        .args(["--fps", "32", "--frames", "0,5,6,7,0", "--out"])
        .arg(&output))?;
    let opening = read_png(&output.join("000-f0000.png"))?;
    assert_eq!(pixel(&opening, [5, 5]), RED);
    assert_eq!(pixel(&opening, [1, 5]), CLEAR, "left of the geometry mask");
    assert_eq!(pixel(&opening, [5, 18]), [255; 4], "first caption line");
    assert_eq!(pixel(&opening, [5, 28]), [255; 4], "wrapped caption line");
    assert_eq!(pixel(&opening, [21, 18]), CLEAR, "the second word wraps");
    for (name, expected) in [
        ("001-f0005.png", CLEAR),
        ("002-f0006.png", GREEN),
        ("003-f0007.png", GREEN),
    ] {
        assert_eq!(
            pixel(&read_png(&output.join(name))?, [32, 6]),
            expected,
            "{name}"
        );
    }
    assert_eq!(opening, read_png(&output.join("004-f0000.png"))?);

    editor(
        &scene,
        &[
            json!({"op":"setProperty","revision":0,"layer":{"occurrence":"V1:scene@0","layers":[0]},"property":"width","value":16}),
            json!({"op":"seek","frame":3}),
            json!({"op":"save","revision":0}),
        ],
    )?;
    assert_eq!(fs::read(&scene)?, SCENE.as_bytes());

    editor(
        &scene,
        &[
            json!({"op":"setNcfAttribute","revision":0,"occurrence":"V1:scene@0","elements":[2,0],"attribute":"begin","value":"0s"}),
            json!({"op":"save","revision":1}),
        ],
    )?;
    assert_eq!(
        fs::read_to_string(&scene)?,
        SCENE.replacen("begin='1/16s'", "begin='0s'", 1)
    );
    let mut reopened = Engine::new(Project::load(&scene)?)?;
    assert_eq!(pixel(&reopened.render(2)?.rgba, [32, 6]), GREEN);
    assert_eq!(pixel(&reopened.render(3)?.rgba, [32, 6]), CLEAR);
    Ok(())
}

#[test]
fn the_editor_picks_and_renders_the_authored_camera_cut() -> Result<()> {
    let camera_fixture =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/cameras/index.nothing");
    let replies = editor(
        &camera_fixture,
        &[
            json!({"op":"render","revision":0,"frame":0,"points":[[32,22],[80,22]]}),
            json!({"op":"render","revision":0,"frame":12,"points":[[32,22],[44,44]]}),
            json!({"op":"hitTest","revision":0,"frame":12,"point":[44,44]}),
            json!({"op":"render","revision":0,"frame":24,"points":[[32,58],[0,0]]}),
            json!({"op":"render","revision":0,"frame":48,"points":[[50,40],[32,22]]}),
        ],
    )?;
    let red = json!([233, 52, 52, 255]);
    let ground = json!([16, 24, 32, 255]);
    assert_eq!(replies[0]["pixels"][0], red);
    assert_ne!(replies[0]["pixels"][1], ground);
    assert_eq!(replies[1]["pixels"][0], ground);
    assert_eq!(replies[1]["pixels"][1], red);
    assert_eq!(replies[2]["hits"][0]["layers"], json!([5]));
    assert_eq!(replies[3]["pixels"][0], red);
    assert_eq!(replies[3]["pixels"][1], ground);
    assert_eq!(replies[4]["pixels"][0], json!([69, 207, 128, 255]));
    assert_eq!(replies[4]["pixels"][1], ground);
    Ok(())
}

fn next_picture(transport: &Transport) -> Result<nothing_engine::Frame> {
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        if let Some(picture) = transport.try_next()? {
            return Ok(picture);
        }
        thread::sleep(Duration::from_millis(2));
    }
    anyhow::bail!("timed out waiting for the native transport")
}

#[test]
fn revised_catch_reaches_the_same_tip_on_a_cut_and_a_cold_seek() -> Result<()> {
    use nothing_format::ncf::motion::{Sample, frame_time, rate};

    let dir = tempfile::tempdir()?;
    let parent = dir.path().join("cut.nothing");
    fs::write(
        &parent,
        r#"<scene width="128" height="100" frame-rate="24">
          <sequence href="arm.nothing" begin="0f" dur="1f" source-start="0s"/>
          <sequence href="arm.nothing" begin="1f" dur="2f" source-start="5/6s"/>
        </scene>"#,
    )?;
    // Reuse the same arm, cutting from rest to action frame 8 at source frame 20.
    for mix in [0.5_f64, 0.75] {
        let child = format!(
            r##"<scene width="128" height="100" frame-rate="24">
          <group>
            <ik bones="upper fore" tip-x="0" tip-y="30" target="goal" bend="cw" mix="0">
              <animate attributeName="mix" action="catch">
                <key frame="0" value="0" ease="linear"/>
                <key frame="8" value="{mix}" ease="linear"/>
                <key frame="16" value="1"/>
              </animate>
            </ik>
            <group id="upper" translate-x="36" translate-y="20">
              <group id="fore" translate-y="30">
                <shape translate-y="30"><circle r="4"/>
                  <fill><paint><solid color="#FF0000FF"/></paint></fill>
                </shape>
              </group>
            </group>
            <group id="goal" translate-x="66" translate-y="50"/>
          </group>
          <action id="catch" dur="16f"><play begin="12f"/></action>
        </scene>"##
        );
        fs::write(dir.path().join("arm.nothing"), &child)?;
        let doc = roxmltree::Document::parse(&child)?;
        let sample = Sample::new(&doc, None, &[])
            .unwrap()
            .at(Some(frame_time("20", &rate("24").unwrap()).unwrap()));
        let arm = doc.descendants().find(|n| n.has_tag_name("ik")).unwrap();
        assert_eq!(sample.scalar(arm, "mix", None).unwrap(), mix);
        // The upper arm stays vertical. The forearm turns a fraction of 90 degrees.
        let angle = mix * std::f64::consts::FRAC_PI_2;
        let x = 36. + 30. * angle.sin();
        let y = 50. + 30. * angle.cos();
        let local = |id| {
            let bone = doc
                .descendants()
                .find(|n| n.attribute("id") == Some(id))
                .unwrap();
            sample.transform(bone).unwrap()
        };
        let tip = local("upper") * local("fore") * kurbo::Point::new(0., 30.);
        assert!((tip.x - x).abs() < 1e-6 && (tip.y - y).abs() < 1e-6);

        let cold = Transport::open(Project::load(&parent)?)?;
        cold.seek(1)?;
        let target = next_picture(&cold)?;
        assert_eq!(
            pixel_at_width(&target.rgba, 128, [x as usize, y as usize]),
            [255, 0, 0, 255]
        );
        drop(cold);
        let advancing = Transport::open(Project::load(&parent)?)?;
        advancing.play_from(0)?;
        let first = next_picture(&advancing)?;
        assert_eq!(pixel_at_width(&first.rgba, 128, [36, 80]), [255, 0, 0, 255]);
        let second = next_picture(&advancing)?;
        assert_eq!(second.trace.request.timeline_frame, 1);
        assert!(second.rgba == target.rgba);
    }
    Ok(())
}

#[test]
fn backdrop_reads_its_placement_scope_and_direct_seek_matches_playback() -> Result<()> {
    let scene =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/backdrop/scopes.nothing");
    let transport = Transport::open(Project::load(&scene)?)?;
    transport.seek(1)?;
    let sought = next_picture(&transport)?;
    assert_eq!(sought.size, [32, 32]);
    let pixel = |point| pixel_at_width(&sought.rgba, 32, point);
    assert_eq!(
        pixel([6, 16]),
        BLACK,
        "reference reads its transparent scope"
    );
    assert_eq!(pixel([6, 15]), [255; 4]);
    assert_eq!(pixel([29, 16]), BLACK, "outside the placement mask");
    let [r, g, b, a] = pixel([22, 16]);
    assert!(r > 100 && r < 240 && r == g && g == b && a == 255);

    transport.play_from(0)?;
    let first = next_picture(&transport)?;
    assert_eq!(first.trace.request.timeline_frame, 0);
    assert_eq!(pixel_at_width(&first.rgba, 32, [22, 16]), BLACK);
    let second = next_picture(&transport)?;
    assert_eq!(second.trace.request.timeline_frame, 1);
    assert_eq!(second.rgba, sought.rgba);
    Ok(())
}

#[test]
fn backdrop_sigma_follows_camera_zoom_and_clamps_viewport_alpha() -> Result<()> {
    let scene =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/backdrop/camera.nothing");
    let replies = editor(
        &scene,
        &[json!({"op":"render","revision":0,"frame":0,"points":[[0,16],[35,16],[63,16]]})],
    )?;
    let pixels: [[u8; 4]; 3] = serde_json::from_value(replies[0]["pixels"].clone())?;
    assert_eq!(pixels[0], [255, 255, 255, 128]);
    // Unpremultiplication at this alpha may round white down by one byte.
    assert!(pixels[1][..3].iter().all(|&channel| channel >= 254));
    assert!(pixels[1][3].abs_diff(24) <= 5, "{:?}", pixels[1]);
    assert_eq!(pixels[2], CLEAR);
    Ok(())
}

#[test]
fn backdrop_clamps_at_the_viewport_whatever_the_filters_around_it_show() -> Result<()> {
    let scene =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/backdrop/edge.nothing");
    let replies = editor(
        &scene,
        &[json!({"op":"render","revision":0,"frame":0,"points":[[0,16],[24,16],[62,16]]})],
    )?;
    let pixels: [[u8; 4]; 3] = serde_json::from_value(replies[0]["pixels"].clone())?;
    assert_eq!(pixels, [[255; 4], [255, 0, 0, 255], CLEAR]);
    Ok(())
}

#[test]
fn backdrop_uses_group_isolation_and_replaces_through_mask_and_opacity_once() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("coverage.nothing");
    fs::write(
        &scene,
        r##"<scene width="64" height="40">
  <shape>
    <rect anchor-u="0" anchor-v="0" width="64" height="12"/>
    <fill><paint><solid color="#FFFFFF80"/></paint></fill>
  </shape>
  <shape>
    <rect anchor-u="0" anchor-v="0" offset-y="4" width="12" height="24"/>
    <backdrop-filter><blur sigma="2"/></backdrop-filter>
  </shape>
  <group opacity="0.5">
    <backdrop-filter><blur sigma="2"/></backdrop-filter>
    <mask type="alpha"><shape>
      <rect anchor-u="0" anchor-v="0" offset-x="16" offset-y="4" width="12" height="24"/>
      <fill><paint><solid color="#FFFFFF80"/></paint></fill>
    </shape></mask>
  </group>
  <group blend-mode="normal">
    <shape>
      <rect anchor-u="0" anchor-v="0" offset-x="32" offset-y="4" width="12" height="24"/>
      <backdrop-filter><blur sigma="2"/></backdrop-filter>
    </shape>
  </group>
  <group opacity="0.5">
    <mask type="alpha"><shape>
      <rect anchor-u="0" anchor-v="0" offset-x="48" offset-y="4" width="12" height="24"/>
      <fill><paint><solid color="#FFFFFF80"/></paint></fill>
    </shape></mask>
    <shape>
      <rect anchor-u="0" anchor-v="0" offset-x="48" offset-y="4" width="12" height="24"/>
      <backdrop-filter><blur sigma="2"/></backdrop-filter>
    </shape>
  </group>
</scene>"##,
    )?;
    let replies = editor(
        &scene,
        &[
            json!({"op":"render","revision":0,"frame":0,"points":[[6,11],[22,11],[38,11],[6,12],[22,12],[38,12],[54,11],[54,12]]}),
        ],
    )?;
    let pixels: [[u8; 4]; 8] = serde_json::from_value(replies[0]["pixels"].clone())?;
    assert_eq!(pixels[2], [255, 255, 255, 128]);
    assert_eq!(pixels[5], CLEAR, "a child cannot read outside its group");
    assert!(pixels[0][3] < 128 && pixels[3][3] > 0);
    for [full, partial, original] in [[0, 1, 2], [3, 4, 5]] {
        let base = f32::from(pixels[original][3]);
        let filtered = f32::from(pixels[full][3]);
        let mixed = (base + (filtered - base) * 0.5 * 128. / 255.).round() as u8;
        assert!(
            mixed.abs_diff(pixels[partial][3]) <= 2,
            "expected coverage alpha {mixed}, got {:?}",
            pixels[partial]
        );
    }
    assert_eq!(pixels[6], pixels[1]);
    assert_eq!(pixels[7], pixels[4]);
    Ok(())
}

#[test]
fn timeline_reuses_editable_artwork_and_only_trims_its_edit_row() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fixture(root)?;
    run(Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "color=blue:s=48x40:r=32:d=0.25",
            "-c:v",
            "ffv1",
            "-pix_fmt",
            "bgr0",
        ])
        .arg(root.join("plate.mkv")))?;
    tone(root)?;
    let index = root.join("composition.timeline");
    let scene = root.join("art.nothing");
    let timeline = concat!(
        "composition fps 32/1 size 48x40\n",
        "[0,8) V1 art.nothing\n",
        "[1,19) A1 tone.wav in 1\n",
        "[8,16) V1 art.nothing in 2\n",
        "[16,20) V1 plate.mkv\n"
    );
    fs::write(&index, timeline)?;
    let project = Project::load(&index)?;
    let transport = Transport::open(project.clone())?;
    transport.seek(12)?;
    let sought = next_picture(&transport)?;
    assert_eq!(pixel(&sought.rgba, [32, 6]), GREEN);
    transport.play_from(0)?;
    let mut raw = Vec::new();
    for number in 0..20 {
        let frame = next_picture(&transport)?;
        assert_eq!(frame.trace.request.timeline_frame, number);
        if number == 12 {
            assert_eq!(frame.rgba, sought.rgba);
        }
        if number < 16 {
            assert_eq!(
                pixel(&frame.rgba, [32, 6]),
                if matches!(number, 6 | 7 | 12 | 13) {
                    GREEN
                } else {
                    BLACK
                }
            );
        } else {
            assert!(pixel(&frame.rgba, [32, 6])[2] >= 250, "footage at {number}");
        }
        raw.extend_from_slice(&frame.rgba);
    }
    let raw_picture = root.join("playback.rgba");
    fs::write(&raw_picture, raw)?;
    let digest = run(Command::new("shasum").args(["-a", "256"]).arg(&raw_picture))?;
    let digest = std::str::from_utf8(&digest)?
        .split_ascii_whitespace()
        .next()
        .unwrap();
    let export: Value = serde_json::from_slice(&run(Command::new(env!("CARGO_BIN_EXE_nothing"))
        .arg("export")
        .arg(&index)
        .arg("--out")
        .arg(root.join("delivery.mp4")))?)?;
    assert_eq!(export["rgba_sha256"], digest);
    assert_eq!(export["audio_sample_frames"], 30_000);

    let mix_path = root.join("mix.f32le");
    export::write_pcm(&project, &mix_path)?;
    let pcm = fs::read(&mix_path)?;
    let sample = |index| stereo(&pcm, index);
    assert_eq!(sample(1499), [0.; 2]);
    assert_eq!(sample(1500), [0.25, -0.25]);
    assert_eq!(sample(28_499), [0.25, -0.25]);
    assert_eq!(sample(28_500), [0.; 2]);

    let targets = |frame, revision| json!({"op":"render", "revision":revision, "frame":frame,"points":[[18,5]]});
    let replies = editor(
        &index,
        &[
            json!({"op":"inspect"}),
            json!({"op":"hitTest","revision":0,"frame":0,"point":[5,5]}),
            json!({"op":"setProperty","revision":0,"layer":{"occurrence":"V1:art.nothing@0","layers":[0]},"property":"width","value":20}),
            targets(0, 1),
            targets(8, 1),
            json!({"op":"undo","revision":1}),
            targets(8, 2),
            json!({"op":"redo","revision":2}),
            json!({"op":"movePlacement","revision":3,"occurrence":"V1:art.nothing@8","edge":"end","end":14}),
            json!({"op":"save","revision":4}),
        ],
    )?;
    assert_eq!(
        replies[0]["placements"][0]["definition"],
        replies[0]["placements"][2]["definition"]
    );
    assert_eq!(
        replies[1]["hits"][0],
        json!({"occurrence":"V1:art.nothing@0","layers":[0]})
    );
    assert_eq!(replies[3]["pixels"][0], json!(RED));
    assert_eq!(replies[4]["pixels"][0], json!(RED));
    assert_eq!(replies[6]["pixels"][0], json!(BLACK));
    assert_eq!(
        fs::read_to_string(&index)?,
        timeline.replacen("[8,16)", "[8,14)", 1)
    );
    assert_eq!(
        fs::read_to_string(&scene)?,
        SCENE.replacen("width='16.00'", "width='20'", 1)
    );
    let mut reopened = Engine::new(Project::load(&index)?)?;
    for (number, expected) in [(7, RED), (13, RED), (14, BLACK)] {
        assert_eq!(
            pixel(&reopened.render(number)?.rgba, [18, 5]),
            expected,
            "reopened frame {number}"
        );
    }
    Ok(())
}

#[test]
fn nested_ncf_audio_composes_exact_sample_windows_and_per_use_source_time() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    tone(root)?;
    let outer = root.join("outer.nothing");
    fs::write(
        &outer,
        "<scene width='48' height='40' frame-rate='16'><sequence href='inner.nothing' begin='1f' dur='1/8s' source-start='1/96s' gain='0.5'/></scene>",
    )?;
    fs::write(
        root.join("inner.nothing"),
        "<scene frame-rate='24'><sequence href='tone.wav' begin='1f' dur='1/24s' source-start='1/4000s' gain='0.5'/></scene>",
    )?;
    fs::write(
        root.join("composition.timeline"),
        "composition fps 32/1 size 48x40\n[0,8) V1 outer.nothing\n[8,16) V1 outer.nothing in 2\n",
    )?;
    run(Command::new(env!("CARGO_BIN_EXE_nothing"))
        .current_dir(root)
        .args(["check", "composition.timeline"]))?;

    for (path, name, windows) in [
        (outer.as_path(), "standalone", &[[4500, 6500]][..]),
        (root, "placed", &[[4500, 6500], [13500, 15500]][..]),
    ] {
        let project = Project::load(path)?;
        let spool = root.join(format!("{name}.f32le"));
        export::write_pcm(&project, &spool)?;
        let pcm = fs::read(spool)?;
        for &[start, end] in windows {
            assert_eq!(stereo(&pcm, start - 1), [0.; 2], "{name} before cut");
            assert_eq!(
                stereo(&pcm, start),
                [0.0625, -0.0625],
                "{name} first sample"
            );
            assert_eq!(
                stereo(&pcm, end - 1),
                [0.0625, -0.0625],
                "{name} last sample"
            );
            assert_eq!(stereo(&pcm, end), [0.; 2], "{name} at half-open end");
        }
        let mut engine = Engine::new(project)?;
        let picture = engine.render(2)?;
        assert_eq!(
            pixel(&picture.rgba, [5, 5]),
            if name == "standalone" { CLEAR } else { BLACK }
        );
    }
    Ok(())
}

#[test]
fn ncf_canvas_gesture_is_tentative_then_writes_shared_artwork_once() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let index = root.join("composition.timeline");
    let art = root.join("badge.nothing");
    let timeline =
        "composition fps 16/1 size 128x96\n[0,4) V1 badge.nothing\n[4,8) V1 badge.nothing in 2\n";
    let source = r##"<scene width='128' height='96' frame-rate='16' camera='detail' xmlns:host='urn:n4:fixture'>
  <camera id='detail' zoom='2'/>
  <!-- This group has another origin and the selected shape has a mask. -->
  <group translate-x='3'>
    <shape host:label='Badge' translate-x='0.00'>
      <rect anchor-u='0' anchor-v='0' offset-x='35' offset-y='30' width='16' height='14'/>
      <fill><paint><solid color='#FF0000FF'/></paint></fill>
      <mask type='geometry'><shape><rect anchor-u='0' anchor-v='0' offset-x='35' offset-y='31' width='12' height='12'/></shape></mask>
    </shape>
  </group>
</scene>
"##;
    fs::write(&index, timeline)?;
    fs::write(&art, source)?;
    let mut session = EditorSession::open_saving(&index, Saving::Manual)?;
    let mut command = |request: Value| -> Result<Value> {
        let command: EditorCommand = serde_json::from_value(request)?;
        session
            .dispatch(command)
            .map_err(|error| anyhow::anyhow!("{}: {}", error.code, error.message))
    };
    let run = |phase, x, travel, deep| {
        json!({
            "op":"viewportInput", "revision":0, "frame":0,
            "phase":phase, "pointer":3, "point":[x,21], "pixel":0.1,
            "travel":travel, "time":500, "deep":deep
        })
    };
    let layer = json!({"occurrence":"V1:badge.nothing@0", "layers":[1,0]});
    let target = json!({"kind":"layer","occurrence":"V1:badge.nothing@0","layers":[1,0]});
    let sample = |revision, frame| {
        json!({
            "op":"render", "revision":revision, "frame":frame, "points":[[25,21],[55,21]]
        })
    };
    let original = json!([RED, BLACK]);
    let moved = json!([BLACK, RED]);
    assert_eq!(command(sample(0, 0))?["pixels"], original);
    command(run("down", 25, 0, true))?;
    assert_eq!(
        command(run("up", 25, 0, false))?["state"]["selection"],
        target
    );
    let pose = command(json!({"op":"layerGeometry","revision":0,"frame":0,"layer":layer}))?;
    assert_eq!(
        pose["localToComposition"],
        json!([[2., 0., -58.], [0., 2., -48.]])
    );
    command(run("down", 25, 0, false))?;
    let first_drag = command(run("move", 43, 18, false))?;
    let in_drag = command(run("move", 55, 30, false))?;
    let state = &in_drag["state"];
    let held = &state["transform"];
    assert_eq!(state["viewportGesture"]["kind"], "transform");
    assert_eq!(state["revision"], 0);
    assert_eq!(state["dirty"], false);
    assert_eq!(held["previewMatrix"], json!([[1., 0., 30.], [0., 1., 0.]]));
    assert!(state["hudVersion"].as_u64() > first_drag["state"]["hudVersion"].as_u64());
    assert!(held["sequence"].as_u64() > first_drag["state"]["transform"]["sequence"].as_u64());
    assert_eq!(state["hud"]["compositionQuad"][0], json!([42., 12.]));

    let preview = command(json!({
        "op":"editorPreview","revision":0,"frame":0,"gesture":held["gesture"],
        "sequence":held["sequence"],"points":[[25,21],[55,21]]
    }))?;
    assert_eq!(preview["pixels"], moved);
    assert_eq!(command(sample(0, 0))?["pixels"], original);
    assert_eq!(fs::read_to_string(&art)?, source);

    command(json!({"op":"viewportInput","revision":0,"frame":0,"phase":"cancel","pointer":3}))?;
    assert_eq!(command(sample(0, 0))?["pixels"], original);
    command(run("down", 25, 0, false))?;
    let finished = command(run("up", 55, 30, false))?;
    assert_eq!(finished["state"]["revision"], 1);
    assert_eq!(finished["state"]["selection"], target);
    for frame in [0, 4] {
        assert_eq!(command(sample(1, frame))?["pixels"], moved);
    }
    command(json!({"op":"undo","revision":1}))?;
    assert_eq!(command(sample(2, 4))?["pixels"], original);
    command(json!({"op":"redo","revision":2}))?;
    assert_eq!(command(sample(3, 4))?["pixels"], moved);
    command(json!({"op":"save","revision":3}))?;
    assert_eq!(fs::read_to_string(&index)?, timeline);
    assert_eq!(
        fs::read_to_string(&art)?,
        source.replacen("translate-x='0.00'", "translate-x='15'", 1)
    );
    assert_eq!(editor(&index, &[sample(0, 4)])?[0]["pixels"], moved);
    Ok(())
}

#[test]
fn ncf_overlap_marquee_and_transform_controls_use_sampled_geometry() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("controls.nothing");
    fs::write(
        &scene,
        r##"<scene width='128' height='112' frame-rate='24'>
  <shape><rect anchor-u='0' anchor-v='0' offset-x='30' offset-y='24' width='58' height='52'/><fill><paint><solid color='#008000FF'/></paint></fill></shape>
  <shape><rect anchor-u='0' anchor-v='0' offset-x='40' offset-y='32' width='40' height='30'/><fill><paint><solid color='#FF0000FF'/></paint></fill>
    <mask type='geometry'><shape><rect anchor-u='0' anchor-v='0' offset-x='40' offset-y='32' width='20' height='30'/></shape></mask>
  </shape>
</scene>"##,
    )?;
    let layer = json!({"occurrence":"V1:scene@0","layers":[1]});
    let target = json!({"kind":"layer","occurrence":"V1:scene@0","layers":[1]});
    let back = json!({"occurrence":"V1:scene@0","layers":[0]});
    let view = |revision| json!({"op":"layerGeometry","revision":revision,"frame":0,"layer":layer});
    let replies = editor(
        &scene,
        &[
            json!({"op":"hitTest","revision":0,"frame":0,"point":[52,42]}),
            json!({"op":"hitTest","revision":0,"frame":0,"point":[71,42]}),
            json!({"op":"beginMarquee","revision":0,"frame":0,"point":[68,38]}),
            json!({"op":"finishMarquee","revision":0,"point":[77,51]}),
            json!({"op":"beginMarquee","revision":0,"frame":0,"point":[44,38]}),
            json!({"op":"finishMarquee","revision":0,"point":[54,51]}),
            json!({"op":"select","revision":0,"target":target}),
            json!({"op":"handleAt","revision":0,"frame":0,"point":[80,62],"pixel":0.5}),
            json!({"op":"beginTransform","revision":0,"frame":0,"point":[80,62],"pixel":0.5}),
            json!({"op":"updateTransform","revision":0,"point":[100,92]}),
            json!({"op":"finishTransform","revision":0}),
            view(1),
            json!({"op":"transformLayer","revision":1,"frame":0,"layer":layer,"matrix":[[0,-1,132],[1,0,-8]]}),
            view(2),
            json!({"op":"nudgeSelection","revision":2,"frame":0,"delta":[2,-1]}),
            view(3),
        ],
    )?;
    assert_eq!(replies[0]["hits"], json!([layer, back]));
    assert_eq!(replies[1]["hits"], json!([back]));
    assert_eq!(replies[3]["selections"].as_array().unwrap().len(), 1);
    assert_eq!(replies[3]["selection"]["layers"], json!([0]));
    assert_eq!(replies[5]["selections"].as_array().unwrap().len(), 2);
    assert_eq!(
        replies[5]["pointControls"]["pivot"]["point"],
        json!([59., 50.])
    );
    assert_eq!(replies[5]["pointControls"]["pivot"]["editable"], false);
    assert_eq!(replies[7]["handle"]["kind"], "scale");
    let expected = |reply: usize, quad: [[f64; 2]; 4]| {
        for (actual, expected) in replies[reply]["compositionQuad"]
            .as_array()
            .unwrap()
            .iter()
            .zip(quad)
        {
            for axis in 0..2 {
                assert!((actual[axis].as_f64().unwrap() - expected[axis]).abs() < 0.001);
            }
        }
    };
    expected(11, [[40., 32.], [100., 32.], [100., 92.], [40., 92.]]);
    expected(13, [[100., 32.], [100., 92.], [40., 92.], [40., 32.]]);
    expected(15, [[102., 31.], [102., 91.], [42., 91.], [42., 31.]]);
    Ok(())
}

#[test]
fn live_ncf_resize_reuses_untouched_prefix_and_matches_commit() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let art = dir.path().join("resize.nothing");
    let source = r##"<scene width="160" height="120" frame-rate="24" xmlns:host="urn:n4:test">
  <shape><rect anchor-u="0" anchor-v="0" width="160" height="120"/><fill><paint><solid color="#00FF00FF"/></paint></fill>
    <animate attributeName="opacity" fill="freeze"><key frame="0" value="0.5" ease="hold"/><key frame="1" value="1"/></animate>
  </shape>
  <shape host:label="resize"><rect anchor-u="0" anchor-v="0" offset-x="40" offset-y="28" width="50" height="38"/>
    <fill><paint><solid color="#FF0000FF"/></paint></fill>
  </shape>
</scene>"##;
    fs::write(&art, source)?;
    let mut session = EditorSession::open_saving(&art, Saving::Manual)?;
    let dispatch = |session: &mut EditorSession, request: Value| -> Result<Value> {
        let command: EditorCommand = serde_json::from_value(request)?;
        session
            .dispatch(command)
            .map_err(|error| anyhow::anyhow!("{}: {}", error.code, error.message))
    };
    let layer = json!({"kind":"layer","occurrence":"V1:scene@0","layers":[1]});
    dispatch(
        &mut session,
        json!({"op":"select","revision":0,"target":layer}),
    )?;
    let held = dispatch(
        &mut session,
        json!({"op":"beginTransform","revision":0,"frame":1,"point":[90,66]}),
    )?;
    let gesture = &held["transform"]["gesture"];
    let mut version = held["hudVersion"].as_u64().unwrap();
    let mut previous_edge = 90.;
    let points = [[99, 70], [117, 81]];
    let final_pixels = json!([RED, RED]);
    for (sequence, [x, y], pixels) in [
        (1, [105., 76.], json!([RED, GREEN])),
        (2, [125., 91.], final_pixels.clone()),
    ] {
        let held = dispatch(
            &mut session,
            json!({"op":"updateTransform","revision":0,"point":[x,y]}),
        )?;
        let state = &held["state"];
        let transform = session.hud_transform(1).unwrap();
        assert_eq!(transform.sequence, sequence);
        assert_eq!(transform.gesture, gesture.as_u64().unwrap());
        let edge = state["hud"]["compositionQuad"][2][0].as_f64().unwrap();
        assert!(edge > previous_edge && (edge - x).abs() < 0.001);
        previous_edge = edge;
        let next = state["hudVersion"].as_u64().unwrap();
        assert!(next > version);
        version = next;
        let sampled = dispatch(
            &mut session,
            json!({
                "op":"editorPreview","revision":0,"frame":1,"gesture":gesture,
                "sequence":sequence,"points":points
            }),
        )?;
        assert_eq!(sampled["pixels"], pixels);
        if sequence == 2 {
            assert_eq!(sampled["trace"]["graphics"]["ncf_part_hits"], 1);
        }
    }
    assert_eq!(fs::read_to_string(&art)?, source);
    let accepted = dispatch(
        &mut session,
        json!({"op":"render","revision":0,"frame":1,"points":points}),
    )?;
    assert_eq!(accepted["pixels"], json!([GREEN, GREEN]));
    dispatch(&mut session, json!({"op":"finishTransform","revision":0}))?;
    assert!(session.hud_transform(1).is_none());
    let new = dispatch(
        &mut session,
        json!({"op":"render","revision":1,"frame":1,"points":points}),
    )?;
    assert_eq!(new["pixels"], final_pixels);
    Ok(())
}

#[test]
fn a_source_filter_isolates_pass_through_at_zero_and_during_animation() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let scene = dir.path().join("source-filter.nothing");
    let source = include_str!("../../../ncf/conformance/blending/source-filter.nothing");
    fs::write(&scene, source)?;

    let render = |frame| json!({"op":"render","revision":0,"frame":frame,"points":[[20,4],[44,4],[20,20],[44,20],[20,13],[31,31],[32,31]]});
    let replies = editor(&scene, &[render(0), render(1), render(4), render(0)])?;
    let pixels = |reply: &serde_json::Value| -> Result<[[u8; 4]; 7]> {
        Ok(serde_json::from_value(reply["pixels"].clone())?)
    };
    let zero = pixels(&replies[0])?;
    let positive = pixels(&replies[1])?;
    let full = pixels(&replies[2])?;
    let yellow = [255, 255, 0, 255];
    let blue = [0, 0, 255, 255];
    let white = [255; 4];
    assert_eq!(zero, [BLACK, yellow, yellow, yellow, blue, blue, white]);
    assert_eq!(zero, pixels(&replies[3])?);
    assert_eq!(positive[..4], zero[..4]);
    assert!(positive[4][0] > 0 && full[4][0] > positive[4][0]);
    assert_eq!(full[5][2], full[6][2]);
    assert!(full[6][0].saturating_sub(full[5][0]) > 100);

    let (start, finish) = (
        source.find("<filter>").unwrap(),
        source.find("</filter>").unwrap(),
    );
    let empty = format!(
        "{}<filter/>{}",
        &source[..start],
        &source[finish + "</filter>".len()..]
    );
    fs::write(&scene, empty)?;
    let empty = editor(&scene, &[render(0)])?;
    assert_eq!(pixels(&empty[0])?[2..4], [BLACK, yellow]);
    Ok(())
}

#[test]
fn pass_through_shape_paints_read_parent_and_group_opacity_applies_once() -> Result<()> {
    let scene =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/blending/plate.nothing");
    let replies = editor(
        &scene,
        &[
            json!({"op":"render","revision":0,"frame":0,"points":[[8,4],[24,4],[40,4],[8,20],[24,20],[40,20]]}),
        ],
    )?;
    let pixels: [[u8; 4]; 6] = serde_json::from_value(replies[0]["pixels"].clone())?;
    for (pixel, expected) in pixels.into_iter().zip([64, 128, 192, 96, 96, 96]) {
        assert!(
            pixel[..3]
                .iter()
                .all(|&value| value.abs_diff(expected) <= 1),
            "{pixel:?}, expected gray {expected}"
        );
        assert_eq!(pixel[3], 255);
    }
    Ok(())
}

#[test]
fn reference_placement_holds_blend_mode_on_the_parent_clock() -> Result<()> {
    let scene = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../ncf/conformance/blending/placement.nothing");
    let requests = [0, 1, 2, 1]
        .map(|frame| json!({"op":"render","revision":0,"frame":frame,"points":[[24,4]]}));
    let replies = editor(&scene, &requests)?;
    for (reply, expected) in replies.iter().zip([64, 64, 192, 64]) {
        let [pixel]: [[u8; 4]; 1] = serde_json::from_value(reply["pixels"].clone())?;
        assert!(
            pixel[..3]
                .iter()
                .all(|&value| value.abs_diff(expected) <= 1),
            "{pixel:?}, expected gray {expected}"
        );
        assert_eq!(pixel[3], 255);
    }
    Ok(())
}
