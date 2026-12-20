#![cfg(target_os = "macos")]

//! Keep old captures alive while changing one input at a time on one renderer.
//! The only artwork is a solid 8 × 8 PNG made in the test's temporary directory.
use anyhow::{Context, Result, bail};
use nothing_engine::{
    Frame, Project, ProjectDamage,
    project_watch::ProjectInputs,
    render_policy::RenderPolicy,
    render_runtime::{
        RenderBackend, RenderInstance, RenderOutcome, RenderPainter, RenderSession, RenderSize,
        RenderSnapshot, RenderSource, SampleTime,
    },
};
use std::{fs, path::Path};

const BLACK: [u8; 4] = [0, 0, 0, 255];
const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];

const SLIDE: &str = r##"<scene width="32" height="16" frame-rate="24" background="#000000FF">
  <group>
    <morph id="slide" min="0" max="1">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="linear"/>
        <key frame="2" value="1"/>
      </animate>
    </morph>
    <mesh href="tile.png" x="2" y="4" points="0,0 8,0 8,8 0,8" triangles="0 1 2 0 2 3">
      <morph-target morph="slide" x="22"/>
    </mesh>
  </group>
</scene>"##;

fn tile(path: &Path, color: [u8; 4]) -> Result<()> {
    let mut encoder = png::Encoder::new(fs::File::create(path)?, 8, 8);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&color.repeat(64))?;
    writer.finish()?;
    Ok(())
}

fn scene(xml: &str) -> Result<tempfile::TempDir> {
    let dir = tempfile::tempdir()?;
    tile(&dir.path().join("tile.png"), RED)?;
    // Keep every observed dependency present for the picture damage comparison.
    fs::write(dir.path().join("ncf-fonts.json"), "[]")?;
    fs::write(dir.path().join("actor.nothing"), xml)?;
    Ok(dir)
}

fn renderer() -> Result<(RenderInstance, RenderSession)> {
    let engine = RenderInstance::new_with_policy(
        RenderBackend::Metal,
        RenderPainter::Auto,
        1,
        RenderPolicy::Strict,
    )?;
    let session = engine.open_session()?;
    Ok((engine, session))
}

fn render(session: &RenderSession, snapshot: &RenderSnapshot, frame: u32) -> Result<Frame> {
    let result = session
        .submit(snapshot, SampleTime::Frame(frame), RenderSize::Native)?
        .wait();
    assert_eq!(result.snapshot, snapshot.id());
    match result.outcome {
        RenderOutcome::Picture(picture) => Ok(picture),
        RenderOutcome::Failed(error) => Err(error.context(format!("render frame {frame}"))),
        RenderOutcome::Cancelled => bail!("frame {frame} cancelled"),
    }
}

fn pixel(frame: &Frame, x: u32) -> [u8; 4] {
    let [width, height] = frame.size;
    assert!(x < width && height == 16);
    let start = ((8 * width + x) * 4) as usize;
    frame.rgba[start..start + 4].try_into().unwrap()
}

#[test]
fn editing_and_restoring_a_morph_key_preserves_both_earlier_snapshots() -> Result<()> {
    let dir = scene(SLIDE)?;
    let path = dir.path().join("actor.nothing");
    let (_engine, session) = renderer()?;
    let (original, inputs) = ProjectInputs::load(&path)?;
    let first = session.snapshot(&original.project, 0, RenderSource::Project)?;
    let before = render(&session, &first, 2)?;
    assert_eq!([pixel(&before, 6), pixel(&before, 26)], [BLACK, RED]);

    // The address is group → morph → animate → second key. Keep the disk source untouched.
    let key = [0, 0, 0, 1];
    let doc = original.ncf_source("actor.nothing").context("actor")?;
    let edit = doc.edit_attributes(&key, &[("value", "0")])?;
    let (changed, changed_inputs) =
        ProjectInputs::load_with_index(&path, edit.source().as_bytes())?;
    assert_ne!(
        original.project.shots[0].graphics,
        changed.project.shots[0].graphics
    );
    let damage = ProjectDamage::between(&original, &inputs, &changed, &changed_inputs);
    assert!(damage.picture.contains(2));
    let second = session.snapshot(&changed.project, 1, RenderSource::Project)?;
    let after = render(&session, &second, 2)?;
    assert_eq!([pixel(&after, 6), pixel(&after, 26)], [RED, BLACK]);

    let undo = edit.edit_attributes(&key, &[("value", "1")])?;
    assert_eq!(undo.source(), SLIDE);
    let (restored, _) = ProjectInputs::load_with_index(&path, undo.source().as_bytes())?;
    let third = session.snapshot(&restored.project, 2, RenderSource::Project)?;
    assert!(render(&session, &third, 2)?.rgba == before.rgba);
    assert!(render(&session, &second, 2)?.rgba == after.rgba);
    assert!(render(&session, &first, 2)?.rgba == before.rgba);
    assert_eq!(fs::read_to_string(path)?, SLIDE);
    Ok(())
}

#[test]
fn changing_the_mesh_property_on_a_target_invalidates_the_held_picture() -> Result<()> {
    let dir = scene(SLIDE)?;
    let path = dir.path().join("actor.nothing");
    let (original, inputs) = ProjectInputs::load(&path)?;
    // The target inherits x from its mesh. No key, ID or source image changes.
    let edit = original
        .ncf_source("actor.nothing")
        .context("actor")?
        .edit_attributes(&[0, 1, 0], &[("x", "12")])?;
    let (changed, changed_inputs) =
        ProjectInputs::load_with_index(&path, edit.source().as_bytes())?;
    assert_ne!(
        original.project.shots[0].graphics,
        changed.project.shots[0].graphics
    );
    let damage = ProjectDamage::between(&original, &inputs, &changed, &changed_inputs);
    assert!(
        damage.picture.contains(2),
        "missing target damage: {damage:?}"
    );

    let (_engine, session) = renderer()?;
    let before = session.snapshot(&original.project, 0, RenderSource::Project)?;
    let after = session.snapshot(&changed.project, 1, RenderSource::Project)?;
    assert_eq!(pixel(&render(&session, &before, 2)?, 26), RED);
    assert_eq!(pixel(&render(&session, &after, 2)?, 16), RED);
    Ok(())
}

#[test]
fn removing_a_host_control_restores_the_authored_keys() -> Result<()> {
    let dir = scene(SLIDE)?;
    let mut project = Project::load(&dir.path().join("actor.nothing"))?;
    let (_engine, session) = renderer()?;
    let authored = session.snapshot(&project, 0, RenderSource::Project)?;
    let first = render(&session, &authored, 0)?;
    assert_eq!(pixel(&first, 6), RED);

    project.set_rig_inputs(&["slide=0.5".into()])?;
    let driven = session.snapshot(&project, 1, RenderSource::Project)?;
    let middle = render(&session, &driven, 0)?;
    assert_eq!(pixel(&middle, 16), RED);
    project.set_rig_inputs(&[])?;
    let restored = session.snapshot(&project, 2, RenderSource::Project)?;
    assert!(render(&session, &restored, 0)?.rgba == first.rgba);
    assert_eq!(pixel(&render(&session, &restored, 2)?, 26), RED);
    assert!(render(&session, &driven, 2)?.rgba == middle.rgba);
    assert!(render(&session, &authored, 0)?.rgba == first.rgba);
    Ok(())
}

#[test]
fn rebinding_a_host_track_replays_earlier_spring_inputs() -> Result<()> {
    let dir = scene(
        r##"<scene width="40" height="16" frame-rate="24" background="#000000FF">
      <group>
        <morph id="head" min="0" max="1"/>
        <morph id="swing"/>
        <spring morphs="swing" frequency="2" damping="0.2" reach="48">
          <input morph="head" x="24"/>
        </spring>
        <mesh href="tile.png" x="2" y="4" points="0,0 8,0 8,8 0,8" triangles="0 1 2 0 2 3">
          <morph-target morph="swing" x="3"/>
        </mesh>
      </group>
    </scene>"##,
    )?;
    let mut project = Project::load(&dir.path().join("actor.nothing"))?;
    project.shots[0].duration = 3;
    let (_engine, session) = renderer()?;
    // The impulse at step 10 in NCF physics case 01 gives 28.64789° at frame 1.
    // One degree moves the tile by one pixel. Both tracks have head=1 at this frame.
    project.set_rig_inputs(&["head=0@0f,0@9/240s,1@1f".into()])?;
    let step = session.snapshot(&project, 0, RenderSource::Project)?;
    let moving = render(&session, &step, 1)?;
    assert_eq!([pixel(&moving, 6), pixel(&moving, 34)], [BLACK, RED]);
    project.set_rig_inputs(&["head=1".into()])?;
    let held = session.snapshot(&project, 1, RenderSource::Project)?;
    let still = render(&session, &held, 1)?;
    assert_eq!([pixel(&still, 6), pixel(&still, 34)], [RED, BLACK]);

    // A newly requested later frame on the old snapshot must retain the impulse.
    assert_eq!(pixel(&render(&session, &step, 2)?, 25), RED);
    assert!(render(&session, &step, 1)?.rgba == moving.rgba);
    assert!(project.set_rig_inputs(&["missing=1".into()]).is_err());
    let unchanged = session.snapshot(&project, 2, RenderSource::Project)?;
    assert!(render(&session, &unchanged, 1)?.rgba == still.rgba);
    assert!(render(&session, &held, 1)?.rgba == still.rgba);
    Ok(())
}

#[test]
fn a_reordered_clipped_group_fades_on_the_bound_host_clock() -> Result<()> {
    let dir = scene(
        r##"<scene width="32" height="16" frame-rate="24" background="#000000FF">
      <group>
        <morph id="select" min="0" max="1"/>
        <pose morph="select" parts="back front" fade="0.5s"/>
        <group id="front" order="1">
          <shape>
            <rect width="20" height="16" anchor-u="0" anchor-v="0"/>
            <fill><paint><solid color="#FF0000FF"/></paint></fill>
          </shape>
          <clip by="window"/>
        </group>
        <group id="back">
          <mesh href="tile.png" x="22" y="4" points="0,0 8,0 8,8 0,8" triangles="0 1 2 0 2 3"/>
        </group>
        <shape>
          <rect width="20" height="16" anchor-u="0" anchor-v="0"/>
          <fill><paint><solid color="#00FF00FF"/></paint></fill>
        </shape>
        <mesh id="window" href="tile.png" x="2" y="4" opacity="0"
              points="0,0 8,0 8,8 0,8" triangles="0 1 2 0 2 3"/>
      </group>
    </scene>"##,
    )?;
    let mut project = Project::load(&dir.path().join("actor.nothing"))?;
    project.shots[0].duration = 15;
    let (_engine, session) = renderer()?;
    project.set_rig_inputs(&["select=0@0f,0@9/240s,1@1f".into()])?;
    let fade = session.snapshot(&project, 0, RenderSource::Project)?;
    let probes = |frame: &Frame| [6, 16, 26].map(|x| pixel(frame, x));
    let end = [RED, GREEN, BLACK];
    assert_eq!(probes(&render(&session, &fade, 13)?), end);
    assert_eq!(probes(&render(&session, &fade, 0)?), [GREEN, GREEN, RED]);
    // At step 70 the front has risen for 61 of 120 steps. The outgoing
    // part is capped at 1 - 0.15 / (1 - 61/120), or 0.695.
    let mid = render(&session, &fade, 7)?;
    let [inside, outside, outgoing] = probes(&mid);
    assert!(inside[0].abs_diff(130) <= 2 && inside[1].abs_diff(125) <= 2);
    assert_eq!(outside, GREEN);
    assert!(outgoing[0].abs_diff(177) <= 2);

    project.set_rig_inputs(&["select=1".into()])?;
    let held = session.snapshot(&project, 1, RenderSource::Project)?;
    assert_eq!(probes(&render(&session, &held, 7)?), end);
    assert!(render(&session, &fade, 7)?.rgba == mid.rgba);
    Ok(())
}

#[test]
fn replacing_a_texture_at_the_same_path_only_changes_new_captures() -> Result<()> {
    let dir = scene(SLIDE)?;
    let path = dir.path().join("actor.nothing");
    let (_engine, session) = renderer()?;
    let (original, inputs) = ProjectInputs::load(&path)?;
    let old = session.snapshot(&original.project, 0, RenderSource::Project)?;
    let red = render(&session, &old, 0)?;
    assert_eq!(pixel(&red, 6), RED);

    let replacement = dir.path().join("replacement.png");
    tile(&replacement, GREEN)?;
    fs::rename(replacement, dir.path().join("tile.png"))?;
    assert!(inputs.check().is_err(), "the mesh texture must be observed");
    let (changed, current) = ProjectInputs::load(&path)?;
    assert!(
        ProjectDamage::between(&original, &inputs, &changed, &current)
            .picture
            .contains(0)
    );
    let new = session.snapshot(&changed.project, 1, RenderSource::Project)?;
    assert_eq!(pixel(&render(&session, &new, 0)?, 6), GREEN);
    assert!(render(&session, &old, 0)?.rgba == red.rgba);
    assert_eq!(pixel(&render(&session, &old, 1)?, 16), RED);
    assert_eq!(pixel(&render(&session, &new, 1)?, 16), GREEN);
    Ok(())
}

#[test]
fn placements_of_one_rig_sample_independent_source_clocks() -> Result<()> {
    let dir = scene(SLIDE)?;
    let path = dir.path().join("pair.nothing");
    fs::write(
        &path,
        r#"<scene width="64" height="16" frame-rate="24">
      <group>
        <morph id="slide" min="0" max="1"/>
        <morph id="other" min="0" max="1"/>
      </group>
      <sequence href="actor.nothing" begin="0f" dur="2f" source-start="0s"/>
      <sequence href="actor.nothing" begin="0f" dur="2f" source-start="1/24s" translate-x="32"/>
    </scene>"#,
    )?;
    let (_engine, session) = renderer()?;
    let pair = session.open_snapshot(&path, 0, RenderSource::Project)?;
    let first = render(&session, &pair, 0)?;
    let probes = |frame: &Frame| [6, 16, 26, 38, 48, 58].map(|x| pixel(frame, x));
    assert_eq!(probes(&first), [RED, BLACK, BLACK, BLACK, RED, BLACK]);
    assert_eq!(
        probes(&render(&session, &pair, 1)?),
        [BLACK, RED, BLACK, BLACK, BLACK, RED]
    );
    assert!(render(&session, &pair, 0)?.rgba == first.rgba);
    let mut project = Project::load(&path)?;
    project.set_rig_inputs(&["slide=1".into(), "other=0".into()])?;
    let driven = session.snapshot(&project, 1, RenderSource::Project)?;
    assert_eq!(
        probes(&render(&session, &driven, 0)?),
        [BLACK, BLACK, RED, BLACK, BLACK, RED]
    );
    assert!(render(&session, &pair, 0)?.rgba == first.rgba);
    Ok(())
}

#[test]
fn a_saved_performance_edit_changes_one_copy_and_preserves_the_old_snapshot() -> Result<()> {
    let dir = scene(SLIDE)?;
    let path = dir.path().join("pair.nothing");
    let pair = r#"<scene width="64" height="16" frame-rate="24"
        xmlns:p="urn:nothing:trial:performance">
      <sequence href="actor.nothing" begin="0f" dur="3f" source-start="0s" p:inputs="host data">
        <performance inputs="slide=0"/>
      </sequence>
      <sequence href="actor.nothing" begin="0f" dur="3f" source-start="0s" translate-x="32">
        <performance inputs="slide=1"/>
      </sequence>
    </scene>"#;
    fs::write(&path, pair)?;
    let (original, inputs) = ProjectInputs::load(&path)?;
    let metadata = pair.replace("host data", "slide=1");
    let (unchanged, _) = ProjectInputs::load_with_index(&path, metadata.as_bytes())?;
    assert_eq!(
        original.project.shots[0].graphics,
        unchanged.project.shots[0].graphics
    );
    let (_engine, session) = renderer()?;
    let before = session.snapshot(&original.project, 0, RenderSource::Project)?;
    let probes = |frame: &Frame| [6, 16, 38, 58].map(|x| pixel(frame, x));
    let old = [RED, BLACK, BLACK, RED];
    let new = [BLACK, RED, BLACK, RED];
    assert_eq!(probes(&render(&session, &before, 2)?), old);

    let edit = pair.replace("slide=0", "slide=0.5");
    let (changed, current) = ProjectInputs::load_with_index(&path, edit.as_bytes())?;
    let damage = ProjectDamage::between(&original, &inputs, &changed, &current);
    assert!(damage.picture.contains(2));
    let after = session.snapshot(&changed.project, 1, RenderSource::Project)?;
    assert_eq!(probes(&render(&session, &after, 2)?), new);
    assert_eq!(probes(&render(&session, &before, 0)?), old);

    fs::write(&path, edit)?;
    let reopened = session.open_snapshot(&path, 2, RenderSource::Project)?;
    assert_eq!(probes(&render(&session, &reopened, 0)?), new);
    assert_eq!(probes(&render(&session, &before, 2)?), old);
    Ok(())
}

#[test]
fn project_includes_the_final_frame_of_a_delayed_action() -> Result<()> {
    let source = SLIDE
        .replace(
            "<group>",
            r#"<action id="move" dur="2f"><play begin="12f" fill="freeze"/></action><group>"#,
        )
        .replace("<animate ", r#"<animate action="move" "#);
    let dir = scene(&source)?;
    let project = Project::load(&dir.path().join("actor.nothing"))?;
    assert_eq!(project.duration()?, 15);
    let (_engine, session) = renderer()?;
    let snapshot = session.snapshot(&project, 0, RenderSource::Project)?;
    assert_eq!(pixel(&render(&session, &snapshot, 11)?, 6), RED);
    assert_eq!(pixel(&render(&session, &snapshot, 14)?, 26), RED);
    Ok(())
}

#[test]
fn timing_and_constraint_edits_invalidate_the_picture_but_host_labels_do_not() -> Result<()> {
    let labeled = SLIDE.replace("<animate ", r#"<animate action="move" "#);
    let dir = scene(&labeled)?;
    let path = dir.path().join("actor.nothing");
    let (legacy, _) = ProjectInputs::load(&path)?;
    let relabeled = labeled.replace("move", "menu");
    let (other, _) = ProjectInputs::load_with_index(&path, relabeled.as_bytes())?;
    assert_eq!(
        legacy.project.shots[0].graphics,
        other.project.shots[0].graphics
    );

    let source = labeled.replace(
        "<group>",
        r#"<action id="move" dur="2f"><play begin="0f" fill="freeze"/></action>
           <action id="late" dur="2f"><play begin="1f" fill="freeze"/></action>
           <group id="target" translate-x="12"/>
           <group><follow target="target" axis="x"/></group>
           <group><aim target="target" mix="1"/></group>
           <group>"#,
    );
    fs::write(&path, &source)?;
    let (original, inputs) = ProjectInputs::load(&path)?;
    for (old, new) in [
        (r#"dur="2f""#, r#"dur="3f""#),
        (r#"action="move""#, r#"action="late""#),
        (r#"axis="x""#, r#"axis="y""#),
        (r#"mix="1""#, r#"mix="0""#),
    ] {
        let edit = source.replacen(old, new, 1);
        let (changed, _) = ProjectInputs::load_with_index(&path, edit.as_bytes())?;
        assert_ne!(
            original.project.shots[0].graphics, changed.project.shots[0].graphics,
            "{old}"
        );
    }

    let (_engine, session) = renderer()?;
    let before = session.snapshot(&original.project, 0, RenderSource::Project)?;
    assert_eq!(pixel(&render(&session, &before, 1)?, 16), RED);
    let retimed = source.replace(r#"begin="0f""#, r#"begin="1f""#);
    let (changed, current) = ProjectInputs::load_with_index(&path, retimed.as_bytes())?;
    assert_ne!(
        original.project.shots[0].graphics,
        changed.project.shots[0].graphics
    );
    assert!(
        ProjectDamage::between(&original, &inputs, &changed, &current)
            .picture
            .contains(1)
    );
    let after = session.snapshot(&changed.project, 1, RenderSource::Project)?;
    assert_eq!(pixel(&render(&session, &after, 1)?, 6), RED);
    assert_eq!(pixel(&render(&session, &before, 1)?, 16), RED);
    Ok(())
}
