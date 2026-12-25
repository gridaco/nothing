//! The shaders of a project that is open: who lets them run, and what an edit
//! of their files does.
#![cfg(all(feature = "host-audio", unix))]

use anyhow::{Context, Result, ensure};
use nothing_engine::{
    Frame,
    editor::{EditorError, EditorOpening, EditorSession, OpeningCancellation, Saving},
    host::{OpenOptions, Viewer},
    render_runtime::RenderSize,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::Path,
    thread,
    time::{Duration, Instant},
};

const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const RED: [u8; 4] = [255, 0, 0, 255];

/// The first frame of the shot that has a shader.
const SHADED: u32 = 4;

const ALLOWED: OpenOptions = OpenOptions {
    render_policy: nothing_engine::render_policy::RenderPolicy::BestEffort,
    allow_shaders: true,
};

/// A shader that paints everything in one color. Its second function gives
/// `far` as the distance, so that a mistake can also be in a value.
fn shader(color: &str, far: &str) -> String {
    format!(
        "fn effect(p: vec2f, color: vec4f) -> vec4f {{\n    return vec4f({color}, 1.0);\n}}\n\
         fn reach() -> f32 {{\n    return {far};\n}}\n"
    )
}

fn scene(shader: Option<&str>) -> String {
    let filter = shader.map_or(String::new(), |file| {
        format!(r#"<filter><shader href="{file}"/></filter>"#)
    });
    format!(
        r##"<scene width="16" height="8" frame-rate="24">
<shape><rect width="64" height="64"/><fill><paint><solid color="#FF0000FF"/></paint></fill>{filter}</shape>
</scene>"##
    )
}

/// Four plain frames and four with a shader.
fn film(root: &Path) -> Result<()> {
    fs::write(
        root.join("composition.timeline"),
        "composition fps 24/1 size 16x8\n[0,4) V1 plain.nothing\n[4,8) V1 shaded.nothing\n",
    )?;
    fs::write(root.join("plain.nothing"), scene(None))?;
    fs::write(root.join("shaded.nothing"), scene(Some("paint.wgsl")))?;
    fs::write(root.join("paint.wgsl"), shader("0.0, 1.0, 0.0", "0.0"))?;
    Ok(())
}

fn color(picture: &Frame) -> [u8; 4] {
    picture.rgba[..4].try_into().unwrap()
}

fn is_refusal(error: &EditorError) -> bool {
    error.diagnostics.iter().any(|found| {
        found.code == "shader_refused"
            && found
                .source
                .as_ref()
                .is_some_and(|source| source.file.ends_with("paint.wgsl"))
    })
}

fn send(session: &mut EditorSession, command: Value) -> Result<Value> {
    Ok(session.dispatch(serde_json::from_value(command)?)?)
}

/// What the session does once it notices that a file has changed.
fn next_change(session: &mut EditorSession) -> Result<Result<Value, EditorError>> {
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(result) = session.poll_changes() {
            return Ok(result);
        }
        ensure!(Instant::now() < deadline, "no change was noticed");
        thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn consent_counts_from_the_next_revision_and_leaves_the_steps_to_undo() -> Result<()> {
    let folder = tempfile::tempdir()?;
    film(folder.path())?;
    let mut session = EditorSession::open_unpresented(folder.path(), Saving::Manual)?;
    let name = send(&mut session, json!({"op": "inspect"}))?["name"].clone();
    let reload = |revision: u64| json!({"op": "reload", "revision": revision});

    // All but the picture that needs one is there, and nothing changes by itself.
    assert_eq!(color(&session.render(0, 0)?), RED);
    let refused = session.render(0, SHADED);
    assert!(refused.is_err_and(|error| is_refusal(&error)));
    send(
        &mut session,
        json!({"op": "renameTimeline", "revision": 0, "name": "Other"}),
    )?;
    send(&mut session, reload(1))?;
    assert_eq!(session.state().revision, 1);

    session.viewer().snapshot.allow_shaders();
    assert!(
        session
            .render(1, SHADED)
            .is_err_and(|error| is_refusal(&error))
    );
    send(&mut session, reload(1))?;
    assert_eq!(session.state().revision, 2);
    assert_eq!(color(&session.render(2, SHADED)?), GREEN);
    assert!(session.state().dirty && session.state().can_undo);
    // There is nothing more to load.
    send(&mut session, reload(2))?;
    assert_eq!(session.state().revision, 2);

    send(&mut session, json!({"op": "undo", "revision": 2}))?;
    assert_eq!(send(&mut session, json!({"op": "inspect"}))?["name"], name);
    assert_eq!(color(&session.render(3, SHADED)?), GREEN);

    // A session that only reads takes it over in the same way.
    let mut viewer = Viewer::open_unpresented(folder.path(), 0)?;
    assert!(viewer.reopen(folder.path(), Some(SHADED)).is_err());
    viewer.snapshot.allow_shaders();
    let (picture, _) = viewer.reopen(folder.path(), Some(SHADED))?;
    assert_eq!(color(&picture), GREEN);
    Ok(())
}

#[test]
fn the_opening_picture_has_the_shaders_only_with_consent() -> Result<()> {
    let folder = tempfile::tempdir()?;
    film(folder.path())?;
    for (options, expected) in [(OpenOptions::default(), None), (ALLOWED, Some(GREEN))] {
        let mut first = None;
        let mut session = EditorOpening::prepare(
            folder.path(),
            options,
            SHADED,
            RenderSize::Native,
            &OpeningCancellation::default(),
            |picture| {
                first = picture.as_ref().map(color);
                Ok(())
            },
        )?
        .accept(Saving::Manual)?;
        assert_eq!(first, expected);
        let picture = session.render(0, SHADED);
        assert_eq!(picture.ok().as_ref().map(color), expected);

        // So do the pictures of files that the film can place.
        let listed = session.media_picture("shaded.nothing", 0, 16);
        let listed = listed.ok().flatten();
        let listed = listed.map(|picture| <[u8; 4]>::try_from(&picture.rgba[..4]).unwrap());
        assert_eq!(listed, expected);
    }
    Ok(())
}

#[test]
fn a_mistake_keeps_the_last_good_picture_until_its_file_is_repaired() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    film(root)?;
    let mut session = EditorSession::open_unpresented_with(root, Saving::Auto, ALLOWED)?;
    session.set_playhead(SHADED)?;
    assert_eq!(color(&session.render(0, SHADED)?), GREEN);

    // One mistake is found as the file is read, one as the picture is painted.
    let mistakes = [
        ("0.0, 1.0, nowhere", "0.0", "paint.wgsl:2:"),
        ("0.0, 1.0, 0.0", "-1.0", "`reach` gives -1"),
    ];
    for (color_text, far, words) in mistakes {
        fs::write(root.join("paint.wgsl"), shader(color_text, far))?;
        let error = next_change(&mut session)?.expect_err("a mistake was accepted");
        assert!(error.message.contains("paint.wgsl"), "{error}");
        assert!(error.message.contains(words), "{error}");
        assert_eq!(session.state().revision, 0);
        // Also a frame that nobody has seen before.
        assert_eq!(color(&session.render(0, SHADED + 1)?), GREEN);
        assert_eq!(color(&session.render(0, SHADED)?), GREEN);
    }
    fs::write(root.join("paint.wgsl"), shader("0.0, 0.0, 1.0", "0.0"))?;
    next_change(&mut session)??;
    assert_eq!(color(&session.render(1, SHADED)?), BLUE);

    // A file that comes with the mistake is watched from then on, too.
    fs::write(root.join("new.wgsl"), shader("0.0, 1.0, 0.0", "-1.0"))?;
    fs::write(root.join("shaded.nothing"), scene(Some("new.wgsl")))?;
    let error = next_change(&mut session)?.expect_err("a mistake was accepted");
    assert!(error.message.contains("new.wgsl"), "{error}");
    assert_eq!(color(&session.render(1, SHADED)?), BLUE);
    fs::write(root.join("new.wgsl"), shader("0.0, 1.0, 0.0", "0.0"))?;
    next_change(&mut session)??;
    assert_eq!(color(&session.render(2, SHADED)?), GREEN);

    // A file that went away is a mistake as well, and it may come back.
    fs::rename(root.join("new.wgsl"), root.join("elsewhere.wgsl"))?;
    let error = next_change(&mut session)?.expect_err("a missing file was accepted");
    assert!(error.message.contains("new.wgsl"), "{error}");
    assert_eq!(color(&session.render(2, SHADED)?), GREEN);
    fs::rename(root.join("elsewhere.wgsl"), root.join("new.wgsl"))?;
    next_change(&mut session)??;
    assert_eq!(color(&session.render(3, SHADED)?), GREEN);

    // Wherever the playhead is, a file that can't be read isn't accepted. What
    // only a picture shows is told by the picture.
    session.set_playhead(0)?;
    fs::write(root.join("new.wgsl"), shader("0.0, 1.0, nowhere", "0.0"))?;
    let error = next_change(&mut session)?.expect_err("a mistake was accepted");
    assert!(error.message.contains("new.wgsl:2:"), "{error}");
    fs::write(root.join("new.wgsl"), shader("0.0, 1.0, 0.0", "-1.0"))?;
    next_change(&mut session)??;
    assert_eq!(color(&session.render(4, 0)?), RED);
    let error = session.render(4, SHADED).err().context("a mistake")?;
    assert!(error.message.contains("`reach` gives -1"), "{error}");
    Ok(())
}

#[test]
fn an_export_stops_at_a_shader_and_leaves_nothing_behind() -> Result<()> {
    let folder = tempfile::tempdir()?;
    let root = folder.path();
    let out = tempfile::tempdir()?;
    film(root)?;
    let finish = |mut viewer: Viewer, name: &str| -> Result<()> {
        let job = viewer.export_mp4(out.path().join(name))?;
        let deadline = Instant::now() + Duration::from_secs(60);
        while job.poll()?.is_none() {
            ensure!(Instant::now() < deadline, "the export takes too long");
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    };
    let export = |options: OpenOptions, name: &str| -> Result<()> {
        finish(Viewer::open_unpresented_with(root, 0, options)?, name)
    };
    let refused = export(OpenOptions::default(), "refused.mp4");
    let refused = format!("{:#}", refused.err().context("a shader ran unasked")?);
    assert!(refused.contains("paint.wgsl"), "{refused}");
    fs::write(root.join("paint.wgsl"), shader("0.0, 1.0, 0.0", "-1.0"))?;
    let wrong = export(ALLOWED, "wrong.mp4");
    let wrong = format!("{:#}", wrong.err().context("a mistake was exported")?);
    assert!(wrong.contains("`reach` gives -1"), "{wrong}");
    assert_eq!(fs::read_dir(out.path())?.count(), 0);

    fs::write(root.join("paint.wgsl"), shader("0.0, 1.0, 0.0", "0.0"))?;
    export(ALLOWED, "film.mp4")?;
    // An edit of the file is for whoever opens the project next.
    let viewer = Viewer::open_unpresented_with(root, 0, ALLOWED)?;
    fs::write(root.join("paint.wgsl"), "half of a shader")?;
    finish(viewer, "same.mp4")?;
    let bytes = |name: &str| fs::read(out.path().join(name));
    assert!(bytes("film.mp4")? == bytes("same.mp4")?);
    assert_eq!(fs::read_dir(out.path())?.count(), 2);
    Ok(())
}
