//! Shaders of authors in whole projects: when they may run, and what a mistake
//! in one does to a film.
use crate::{
    AuthoringDocument, Engine, Project,
    render_policy::{RenderDiagnostic, RenderSourceLocation, diagnostics},
};
use anyhow::{Context, Result};
use nothing_paint_wgpu::Mistake;
use std::{collections::BTreeSet, fs, path::Path};

/// Paints a color over all that is there.
const FILL: &str = "fn effect(p: vec2f, color: vec4f, ink: vec4f) -> vec4f { return ink; }\n";
/// Changes nothing, and says how far it goes past the edge of what is there.
const FAR: &str = "fn effect(p: vec2f, color: vec4f, far: f32) -> vec4f { return color; }
fn reach(far: f32) -> f32 { return far; }
";

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

/// A red scene, with a filter on what is in it.
fn scene(filter: &str) -> String {
    format!(
        r##"<scene width="16" height="8" frame-rate="24">
<shape><rect width="64" height="64"/><fill><paint><solid color="#FF0000FF"/></paint></fill>{filter}</shape>
</scene>"##
    )
}

const GREEN_FILL: &str = r##"<filter><shader href="./looks/fill.wgsl"><param name="ink" value="#00FF00FF"/></shader></filter>"##;

/// A step that can't be painted in one of its frames.
fn wrong_at(frame: u32) -> String {
    let before = match frame {
        0 => "",
        _ => r#"<key frame="0" value="1" ease="hold"/>"#,
    };
    let after = frame + 1;
    format!(
        r##"<filter><shader href="./looks/far.wgsl"><param name="far" value="1">
<animate attributeName="value" fill="freeze">{before}<key frame="{frame}" value="-1" ease="hold"/><key frame="{after}" value="1"/></animate>
</param></shader></filter>"##
    )
}

/// Write the files of a project and open it. Nothing says yet that its shaders
/// may run.
fn project(root: &Path, rows: &str, scenes: &[(&str, String)]) -> Result<Project> {
    fs::create_dir_all(root.join("looks"))?;
    fs::write(root.join("looks/fill.wgsl"), FILL)?;
    fs::write(root.join("looks/far.wgsl"), FAR)?;
    let head = "composition fps 24/1 size 16x8";
    fs::write(root.join("composition.timeline"), format!("{head}\n{rows}"))?;
    for (name, scene) in scenes {
        fs::write(root.join(name), scene)?;
    }
    Ok(AuthoringDocument::load(root, None)?.project)
}

fn allowed(project: Project) -> Project {
    Project {
        allow_shaders: true,
        ..project
    }
}

/// The one thing that went wrong.
fn failure<T>(result: Result<T>) -> Result<RenderDiagnostic> {
    let error = result.err().context("a failure was hidden")?;
    let [diagnostic] = <[_; 1]>::try_from(diagnostics(&error))
        .map_err(|all| anyhow::anyhow!("{all:?} for {error:#}"))?;
    Ok(diagnostic)
}

#[test]
fn a_shader_runs_only_if_whoever_opened_the_project_says_so() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let scenes = [
        ("plain.nothing", scene("")),
        ("green.nothing", scene(GREEN_FILL)),
    ];
    let rows = "[0,4) V1 plain.nothing\n[4,8) V1 green.nothing\n";
    let refused = project(folder.path(), rows, &scenes)?;
    let allowed = allowed(refused.clone());
    let file = folder.path().join("looks/fill.wgsl");
    let is_refusal = |found: RenderDiagnostic| {
        assert_eq!(found.code, "shader_refused");
        assert_eq!(found.source.map(|source| source.file), Some(file.clone()));
        assert!(
            found.message.contains("looks/fill.wgsl"),
            "{}",
            found.message
        );
    };

    // Whoever wants to know doesn't have to come to a frame that shows one.
    is_refusal(failure(refused.check_shaders())?);
    allowed.check_shaders()?;
    let plain = project(folder.path(), "[0,4) V1 plain.nothing\n", &scenes)?;
    plain.check_shaders()?;

    let mut engine = Engine::new(refused.clone())?;
    for _ in 0..2 {
        // Everything else is painted, and nothing stays from when they might run.
        assert_eq!(engine.render(0)?.rgba[..4], RED);
        is_refusal(failure(engine.render(4))?);
        engine.replace_project(allowed.clone())?;
        assert_eq!(engine.render(4)?.rgba[..4], GREEN);
        engine.replace_project(refused.clone())?;
    }
    assert_eq!(engine.render_selection.device_generation, 0);
    Ok(())
}

#[test]
fn a_project_knows_the_shaders_of_every_scene_in_it() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    let placing = r#"<scene width="16" height="8" frame-rate="24">
<sequence href="./green.nothing" begin="0f" dur="4f" source-start="0s"/></scene>"#;
    let scenes = [
        ("green.nothing", scene(GREEN_FILL)),
        ("outer.nothing", placing.to_owned()),
        ("far.nothing", scene(&wrong_at(2))),
    ];
    let rows = "[0,4) V1 outer.nothing\n[4,8) V1 green.nothing\n";
    let film = project(root, rows, &scenes)?;
    let fill = root.join("looks/fill.wgsl");
    assert_eq!(film.shader_files(), BTreeSet::from([fill.as_path()]));

    // One composition in another.
    let inner = project(&root.join("inner"), "[0,8) V1 far.nothing\n", &scenes)?;
    let far = root.join("inner/looks/far.wgsl");
    assert_eq!(inner.shader_files(), BTreeSet::from([far.as_path()]));
    let both = project(root, &format!("{rows}[8,16) V1 inner\n"), &scenes)?;
    let files = BTreeSet::from([fill.as_path(), far.as_path()]);
    assert_eq!(both.shader_files(), files);
    Ok(())
}

#[test]
fn a_mistake_that_shows_while_painting_names_the_shader() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let rows = "[0,4) V1 far.nothing\n";
    let film = project(folder.path(), rows, &[("far.nothing", scene(&wrong_at(2)))])?;
    let mut engine = Engine::new(allowed(film))?;
    for _ in 0..2 {
        assert_eq!(engine.render(1)?.rgba[..4], RED);
        let found = failure(engine.render(2))?;
        assert_eq!(found.code, "shader_failed");
        let file = folder.path().join("looks/far.wgsl");
        let words = format!("{}:2:4: `reach` gives -1.", file.display());
        assert!(found.message.contains(&words), "{}", found.message);
        // And the scene, down to the link.
        let link = format!("{}:2:", folder.path().join("far.nothing").display());
        assert!(found.message.contains(&link), "{}", found.message);
        let source = found.source.context("a place in the file")?;
        assert_eq!(
            (source.file, source.line, source.column),
            (file, Some(2), Some(4))
        );
        assert_eq!(found.recovery, None);
        assert_eq!(engine.render(3)?.rgba[..4], RED);
    }
    // Nobody blamed the graphics card.
    assert_eq!(engine.render_selection.device_generation, 0);
    Ok(())
}

/// How many scenes a frame had to paint.
fn painted(engine: &mut Engine, frame: u32) -> Result<u32> {
    let frame = engine.render(frame)?;
    assert_eq!(frame.rgba[frame.rgba.len() - 4..], GREEN);
    Ok(frame.trace.graphics.raster_paints)
}

#[test]
fn a_picture_whose_shader_did_not_come_to_an_end_is_not_shown() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let rows = "[0,4) V1 green.nothing\n";
    let film = project(folder.path(), rows, &[("green.nothing", scene(GREEN_FILL))])?;
    let mut engine = Engine::new(allowed(film))?;
    let mistake = Mistake {
        file: folder.path().join("looks/fill.wgsl"),
        at: Some([1, 4]),
        words: "`effect` takes too long at (3, 4). Maybe a loop in it never ends".into(),
    };
    let words = mistake.to_string();
    let source = RenderSourceLocation {
        file: mistake.file.clone(),
        line: Some(1),
        column: Some(4),
    };
    crate::RENDER_TEST_ENDLESS_SHADER.set(Some(mistake));
    let found = failure(engine.render(0))?;
    assert_eq!(found.code, "shader_failed");
    assert_eq!(found.message, words);
    assert_eq!(found.source, Some(source));
    // Still scenes keep their picture, but not that one.
    assert_eq!(painted(&mut engine, 1)?, 1);
    assert_eq!(painted(&mut engine, 2)?, 0);
    assert_eq!(engine.render_selection.device_generation, 0);
    Ok(())
}

/// The first scene is painted before the second one fails. Then nobody waits for
/// the graphics card, so nobody knows whether the first shader came to an end.
#[test]
fn a_frame_that_broke_off_leaves_no_picture_behind() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let nothing = r#"<scene width="16" height="8"/>"#;
    let behind = scene(&wrong_at(0)).replace("width=\"64\"", "width=\"0.5\"");
    let scenes = [
        ("green.nothing", scene(GREEN_FILL)),
        ("behind.nothing", behind),
        ("empty.nothing", nothing.to_owned()),
    ];
    let rows = "[0,4) V1 green.nothing\n[0,4) V2 behind.nothing\n";
    let film = project(folder.path(), rows, &scenes)?;
    let mut engine = Engine::new(allowed(film))?;
    assert_eq!(failure(engine.render(0))?.code, "shader_failed");
    assert_eq!(painted(&mut engine, 1)?, 2);
    assert_eq!(painted(&mut engine, 2)?, 1);
    Ok(())
}
