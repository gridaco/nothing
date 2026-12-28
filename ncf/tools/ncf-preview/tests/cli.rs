use base64::{Engine, engine::general_purpose::STANDARD};
use kurbo::{BezPath, PathEl};
use roxmltree::Document;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SVG_NS: &str = "http://www.w3.org/2000/svg";

fn cli(input: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ncf-preview"));
    command.arg(input);
    command
}

fn specimen(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(relative)
}

fn svg_output(input: &Path, args: &[&str]) -> String {
    let output = cli(input).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn dash_streams_one_sample_without_replacing_a_file_named_dash() {
    let dir = tempfile::tempdir().unwrap();
    let dash = dir.path().join("-");
    fs::write(&dash, b"keep").unwrap();
    let scene = specimen("conformance/rectangle.nothing");
    for args in [vec![], vec!["--png"]] {
        let output = cli(&scene)
            .current_dir(dir.path())
            .args(&args)
            .args(["-o", "-"])
            .output()
            .unwrap();
        assert!(output.status.success());
        assert!(!output.stdout.is_empty());
        assert_eq!(
            output.stdout,
            cli(&scene).args(&args).output().unwrap().stdout
        );
        assert_eq!(fs::read(&dash).unwrap(), b"keep");
    }
}

#[test]
fn preview_requires_nothing_sources_and_protects_existing_scene_files() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("parent.nothing");
    let child = dir.path().join("child.nothing");
    let wrong_suffix = dir.path().join("child.xml");
    let still = r#"<scene width="16" height="16"/>"#;
    fs::write(&child, still).unwrap();
    fs::write(&wrong_suffix, still).unwrap();

    let output = cli(&wrong_suffix).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("expected a .nothing source"));

    let sequence = r#"<scene width="16" height="16" frame-rate="24">
      <sequence href="child.nothing" begin="0s" dur="1s" source-start="0s"/>
    </scene>"#;
    fs::write(&parent, sequence.replace("child.nothing", "child.xml")).unwrap();
    let output = cli(&parent).args(["--frame", "0"]).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("local relative .nothing references"));

    fs::write(&parent, sequence).unwrap();
    assert!(svg_output(&parent, &["--frame", "0"]).contains("<svg"));

    let destination = dir.path().join("unrelated.nothing");
    fs::write(&destination, still).unwrap();
    let output = cli(&parent)
        .args(["--frame", "0", "-o"])
        .arg(&destination)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains("refusing to replace an existing .nothing source")
    );
    assert_eq!(fs::read_to_string(destination).unwrap(), still);
}

#[test]
fn a_frame_output_cannot_replace_a_bound_font() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("scene.nothing");
    fs::write(&scene, r#"<scene width="20" height="20" frame-rate="24"/>"#).unwrap();
    let bytes = fs::read(specimen("../fixtures/fonts/PT_Serif/PTSerif-Regular.ttf")).unwrap();
    let font = dir.path().join("font01.ttf");
    fs::write(&font, &bytes).unwrap();
    let output = cli(&scene)
        .args(["--fonts-only", "--font"])
        .arg(format!("PT Serif@400={}", font.display()))
        .args(["--frames", "1..1", "-o"])
        .arg(dir.path().join("font{frame:02}.ttf"))
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("output would overwrite font"));
    assert_eq!(fs::read(font).unwrap(), bytes);
}

#[test]
fn exports_protect_inactive_textures_before_writing_any_frame() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("root.nothing");
    let texture = dir.path().join("take01.png");
    let bytes = fs::read(specimen("conformance/painted-meshes/half.png")).unwrap();
    fs::write(&texture, &bytes).unwrap();
    fs::write(
        &scene,
        r#"<scene width="32" height="32" frame-rate="24">
      <sequence begin="2f" dur="1f" source-start="0s">
        <mesh href="./take01.png" points="0,0 20,0 20,20" triangles="0 1 2"/>
      </sequence>
    </scene>"#,
    )
    .unwrap();
    for (flag, value, name) in [
        ("--frame", "0", "take01.png"),
        ("--frames", "0..2", "take{frame:02}.png"),
    ] {
        let result = cli(&scene)
            .current_dir(dir.path())
            .args([flag, value, "--png", "-o", name])
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("overwrite PNG"));
        assert!(!dir.path().join("take00.png").exists());
        assert_eq!(fs::read(&texture).unwrap(), bytes);
    }
    assert!(
        cli(&scene)
            .args(["--frame", "2", "--png"])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn an_output_cannot_replace_a_linked_shader() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("scene.nothing");
    fs::write(
        &scene,
        r#"<scene width="32" height="32" camera="view">
      <camera id="view"><filter><shader href="look.wgsl"/></filter></camera>
    </scene>"#,
    )
    .unwrap();
    let shader = dir.path().join("look.wgsl");
    fs::write(&shader, "original").unwrap();
    let output = cli(&scene)
        .args(["--best-effort", "-o"])
        .arg(&shader)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(
        error.contains(r#"<shader>: output would overwrite shader "look.wgsl""#),
        "{error}"
    );
    assert_eq!(fs::read_to_string(&shader).unwrap(), "original");
}

#[test]
fn output_protection_walks_placed_scenes_and_stops_at_cycles() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("root.nothing");
    let art = dir.path().join("art");
    fs::create_dir(&art).unwrap();
    fs::write(
        &scene,
        r#"<scene width="32" height="32" frame-rate="24">
      <sequence href="art/placed.nothing" begin="1f" dur="1f" source-start="0s"/>
      <sequence href="missing.nothing" begin="2f" dur="1f" source-start="0s"/>
    </scene>"#,
    )
    .unwrap();
    fs::write(
        art.join("placed.nothing"),
        r#"<scene>
      <sequence href="../root.nothing" begin="10s" dur="1s" source-start="0s"/>
      <shape><line x1="0" y1="0" x2="32" y2="32"/>
        <stroke stroke-width="2"><brush type="stretch" href="tip.svg"/></stroke>
      </shape>
    </scene>"#,
    )
    .unwrap();
    let tip = art.join("tip.svg");
    fs::write(&tip, "original").unwrap();
    let alias = dir.path().join("alias.svg");
    fs::hard_link(&tip, &alias).unwrap();
    let render = |path: &Path| {
        cli(&scene)
            .args(["--frame", "0", "-o"])
            .arg(path)
            .output()
            .unwrap()
    };
    assert!(!render(&tip).status.success());
    #[cfg(unix)]
    assert!(!render(&alias).status.success());
    assert_eq!(fs::read_to_string(&tip).unwrap(), "original");
    let unrelated = dir.path().join("tip.svg");
    fs::write(&unrelated, "old review").unwrap();
    assert!(render(&unrelated).status.success());
    assert!(fs::read_to_string(unrelated).unwrap().contains("<svg"));
}

#[test]
fn base_ignores_host_tracks_but_frame_zero_samples_them() {
    let scene = specimen("conformance/parameters/02-rest-and-drive.nothing");
    let base = svg_output(&scene, &[]);
    assert_eq!(base, svg_output(&scene, &["--set", "lean=1"]));
    assert!(base.contains("M 48 8L 60 8"));
    assert!(svg_output(&scene, &["--set", "lean=1", "--frame", "0"]).contains("M 66 8L 78 8"));
}

#[test]
fn host_inputs_move_the_bone_without_rebinding_the_skin() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("bone.nothing");
    fs::write(
        &scene,
        r##"<scene width="20" height="20" frame-rate="24">
      <group>
        <morph id="move" min="0" max="1"/>
        <group id="bone"><morph-target morph="move" translate-x="8"/></group>
        <shape>
          <path d="M1 1 L5 1 L5 5 Z"><skin bones="bone"/></path>
          <fill><paint><solid color="#000000FF"/></paint></fill>
        </shape>
      </group>
    </scene>"##,
    )
    .unwrap();
    let sample = |input| svg_output(&scene, &["--fonts-only", "--set", input, "--frame", "2"]);
    let held = sample("move=1");
    assert!(held.contains("M 9 1L 13 1L 13 5Z"), "{held}");
    assert_eq!(held, sample("move=0@0f,1@2f"));
}

#[test]
fn painted_meshes_and_warps_keep_their_point_counts_and_timeline() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("paint.nothing");
    fs::copy(
        specimen("conformance/clips/half.png"),
        dir.path().join("half.png"),
    )
    .unwrap();
    let mesh =
        r#"<mesh id="face" href="half.png" points="0,0 20,0 20,20 0,20" triangles="0 1 2 0 2 3">"#;
    let warp = r#"<warp width="20" height="20" columns="1" rows="1" points="0,0 20,0 0,20 20,20">"#;
    let track = r#"<animate attributeName="points">
        <key frame="0" value="0,0 20,0 0,20 20,20" ease="hold"/>
        <key frame="1" value="0,0 10,0 0,10 10,10"/>
      </animate>"#;
    let write = |body: &str| {
        fs::write(
            &scene,
            format!(r#"<scene width="20" height="20" frame-rate="24">{body}</scene>"#),
        )
        .unwrap();
    };
    let args = ["--fonts-only", "--frame", "0"];
    let refuse = |body: String, message: &str| {
        write(&body);
        let output = cli(&scene).args(args).output().unwrap();
        let report = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{body}: {report}");
        assert!(report.contains(message), "{body}: {report}");
    };
    write(&format!("{warp}{track}{mesh}{track}</mesh></warp>"));
    assert!(svg_output(&scene, &args).contains("<image"));
    // Check even the second key when the first, held key is being sampled.
    let short = track.replace(" 10,10", "");
    refuse(
        format!("{mesh}{short}</mesh>"),
        "a <mesh> points key has 3 pairs, expected 4",
    );
    refuse(
        format!("{warp}{short}{mesh}</mesh></warp>"),
        "a <warp> points key has 3 pairs, expected 4",
    );
    let implicit = r#"<warp width="20" height="20" columns="1" rows="1">"#;
    refuse(
        format!("{implicit}{track}</warp>"),
        "points needs an authored base on <warp>",
    );
    refuse(
        format!(
            r#"<group><morph id="m"/>{implicit}<morph-target morph="m" points="0,0 20,0 0,20 20,20"/></warp></group>"#
        ),
        "points needs an authored base on <warp>",
    );
    for (owner, start, name) in [
        ("mesh", mesh, "triangles"),
        ("mesh", mesh, "id"),
        ("warp", warp, "width"),
    ] {
        let invalid = track.replace("points", name);
        refuse(
            format!("{start}{invalid}</{owner}>"),
            &format!("invalid animation target {owner}.{name}"),
        );
    }
    let clip_track = track.replace("points", "by");
    refuse(
        format!(r#"{mesh}</mesh><group><clip by="face">{clip_track}</clip></group>"#),
        "invalid animation target clip.by",
    );
    let sequence = r#"<sequence begin="0s" dur="1s" source-start="0s">"#;
    for content in [
        r#"<shape><rect width="2" height="2"/></shape>"#.to_owned(),
        format!("{sequence}</sequence>"),
    ] {
        refuse(
            format!("{warp}<group>{content}</group></warp>"),
            "cannot be inside a <warp>",
        );
    }
    let inner = format!(r#"{mesh}<morph-target morph="m" opacity="0"/></mesh>"#);
    for content in [inner.clone(), format!("{warp}{inner}</warp>")] {
        let body = format!(r#"<group><morph id="m"/>{sequence}{content}</sequence></group>"#);
        refuse(body.clone(), "outside the sequence that holds this target");
        refuse(
            body.replace("<sequence ", r#"<sequence href="other.nothing" "#),
            "choose a reference or inline content",
        );
    }
    let camera = r#"<camera id="face"/>"#;
    refuse(
        format!("{mesh}</mesh>{camera}"),
        r#"<camera>: duplicate id "face""#,
    );
    refuse(
        format!("{camera}{mesh}</mesh>"),
        r#"<mesh>: duplicate id "face""#,
    );
}

#[test]
fn spatial_preview_diagnoses_camera_owners_and_interpolation() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("spatial.nothing");
    for (source, message) in [
        (
            r#"<camera id="shot" f-stop="2.8"/>"#,
            "f-stop is invalid for a 2d camera",
        ),
        (
            r#"<camera id="shot"/><plane/>"#,
            "a plane requires a spatial camera",
        ),
        (
            r#"<camera id="shot" projection="perspective"/><camera id="flat"/>"#,
            "cannot mix 2d and spatial cameras",
        ),
        (
            r#"<camera id="shot" projection="perspective">
                  <animate attributeName="f-stop">
                    <key frame="0" value="0" ease="linear"/>
                    <key frame="2" value="2.8"/>
                  </animate>
                </camera>"#,
            "positive f-stop values requires hold",
        ),
        (
            r#"<camera id="shot" projection="perspective" clip-far="2">
                  <animate attributeName="clip-near">
                    <key frame="0" value="1" ease="linear"/>
                    <key frame="2" value="5"/>
                  </animate>
                </camera>"#,
            "clip",
        ),
    ] {
        fs::write(
            &file,
            format!(
                r#"<scene width="16" height="16" frame-rate="24" camera="shot">{source}</scene>"#
            ),
        )
        .unwrap();
        let output = cli(&file).args(["--frame", "1"]).output().unwrap();
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{stderr}");
    }
}

#[test]
fn spatial_preview_validates_unselected_camera_source() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("spatial.nothing");
    for (camera, message) in [
        (
            r#"<camera id="other" projection="perspective" focus-distance="-1"/>"#,
            "focus-distance",
        ),
        (
            r#"<camera id="other" projection="perspective" clip-near="10" clip-far="5"/>"#,
            "clip-far must exceed clip-near",
        ),
        (
            r#"<camera id="other" projection="perspective">
                  <animate attributeName="f-stop">
                    <key frame="0" value="0" ease="linear"/>
                    <key frame="2" value="2.8"/>
                  </animate>
                </camera>"#,
            "positive f-stop values requires hold",
        ),
    ] {
        fs::write(
            &file,
            format!(
                r#"<scene width="16" height="16" frame-rate="24" camera="shot">
                     <camera id="shot" projection="perspective"/>
                     {camera}
                   </scene>"#
            ),
        )
        .unwrap();
        let output = cli(&file).args(["--frame", "1"]).output().unwrap();
        assert!(!output.status.success());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains(message), "{stderr}");
    }
}

#[test]
fn proposed_orthographic_width_remains_opaque_in_preview() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("spatial.nothing");
    for projection in ["2d", "perspective"] {
        let source = format!(
            r#"<scene width="16" height="16" camera="shot"><camera id="shot" projection="{projection}"/></scene>"#
        );
        fs::write(&file, &source).unwrap();
        let original = svg_output(&file, &[]);
        fs::write(&file, source.replace("/>", r#" view-width="host data"/>"#)).unwrap();
        assert_eq!(svg_output(&file, &[]), original);
    }
}

fn perspective_picture(svg: &str) -> resvg::tiny_skia::Pixmap {
    let doc = Document::parse(svg).unwrap();
    let image = doc.root_element().first_element_child().unwrap();
    let bytes = STANDARD
        .decode(
            image
                .attribute("href")
                .unwrap()
                .strip_prefix("data:image/png;base64,")
                .unwrap(),
        )
        .unwrap();
    resvg::tiny_skia::Pixmap::decode_png(&bytes).unwrap()
}

#[test]
fn perspective_backdrop_blur_extends_past_ordinary_plane_ink() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("backdrop.nothing");
    for adjustment in [
        r#"<shape>
             <rect offset-x="50" offset-y="50" width="80" height="80"/>
             <backdrop-filter><blur sigma="6"/></backdrop-filter>
           </shape>"#,
        r#"<group>
             <mask type="geometry">
               <shape><rect offset-x="50" offset-y="50" width="80" height="80"/></shape>
             </mask>
             <backdrop-filter><blur sigma="6"/></backdrop-filter>
           </group>"#,
    ] {
        fs::write(
            &file,
            format!(
                r##"<scene width="100" height="100" camera="shot">
                     <camera id="shot" projection="perspective" focal-length-mm="36" position-z="100"/>
                     <plane>
                       <shape>
                         <rect offset-x="50" offset-y="50" width="10" height="10"/>
                         <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                       </shape>
                       {adjustment}
                     </plane>
                   </scene>"##
            ),
        )
        .unwrap();
        let picture = perspective_picture(&svg_output(&file, &[]));
        let alpha = |x| picture.pixel(x, 50).unwrap().alpha();
        assert!(
            (26..=40).contains(&alpha(40)),
            "{adjustment}: {}",
            alpha(40)
        );
        assert_eq!(alpha(15), 0, "{adjustment}");
    }
}

#[test]
fn perspective_focus_moves_the_sharp_mark_without_shifting_the_picture() {
    let source = specimen("conformance/cameras/perspective-focus.nothing");
    let centers = [360.0, 1040.713, 1564.339];
    for (sharp, frame) in ["0", "12", "24"].into_iter().enumerate() {
        let svg = svg_output(&source, &["--frame", frame]);
        let pixmap = perspective_picture(&svg);
        for (index, center) in centers.into_iter().enumerate() {
            let mut peak = 0;
            let mut brightness = 0.0;
            let mut moment = 0.0;
            let from = center as u32 - 15;
            for x in from..from + 31 {
                let p = pixmap.pixel(x, 540).unwrap();
                let light = p.red().saturating_sub(16);
                peak = peak.max(light);
                brightness += f64::from(light);
                moment += f64::from(light) * (f64::from(x) + 0.5);
            }
            assert!(
                (moment / brightness - center).abs() < 0.65,
                "frame {frame}, mark {index}"
            );
            if index == sharp {
                assert!(peak > 235, "frame {frame}, sharp peak {peak}");
            } else {
                assert!(peak < 230, "frame {frame}, defocused peak {peak}");
            }
        }
    }
}

const SQUARE: &str = "M16 16 L48 16 L48 48 L16 48 Z";

fn write_trim_scene(file: &Path, contour: &str, trim: &str) {
    let scene = format!(
        r##"<scene width="64" height="64" frame-rate="24">
  <shape><path d="{contour}"/>
    <stroke stroke-width="8" stroke-linecap="butt" stroke-linejoin="miter">
      {trim}
      <paint><solid color="#FFFFFFFF"/></paint>
    </stroke>
  </shape>
</scene>"##
    );
    fs::write(file, scene).unwrap();
}

fn stroke_paths(file: &Path, args: &[&str]) -> Vec<BezPath> {
    let svg = svg_output(file, args);
    Document::parse(&svg)
        .unwrap()
        .descendants()
        .filter(|n| n.has_tag_name((SVG_NS, "path")))
        .map(|n| BezPath::from_svg(n.attribute("d").unwrap()).unwrap())
        .collect()
}

#[test]
fn horizontal_skew_rejects_singular_angles_and_transforms_boolean_operands() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("skew.nothing");
    for angle in ["-90", "90", "180"] {
        let scene = format!(r#"<scene width="16" height="16"><group skew-x="{angle}"/></scene>"#);
        fs::write(&file, scene).unwrap();
        let output = cli(&file).output().unwrap();
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("invalid skew-x"));
    }

    let cutout = fs::read_to_string(specimen("conformance/cutout.nothing")).unwrap();
    let skewed = cutout.replacen("<shape><rect", "<shape skew-x=\"20\"><rect", 1);
    assert_ne!(skewed, cutout);
    fs::write(&file, skewed).unwrap();
    let transformed = svg_output(&file, &[]);
    fs::write(&file, cutout).unwrap();
    assert_ne!(transformed, svg_output(&file, &[]));
}

#[test]
fn closed_trim_keeps_a_crossed_seam_in_one_subpath_and_paints_full_laps_once() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("trim.nothing");
    for (start, end, expected) in [
        ("0.875", "1.125", Some("M16 32 L16 16 L32 16")),
        ("1.875", "2.125", Some("M16 32 L16 16 L32 16")),
        ("-0.125", "0.125", Some("M16 32 L16 16 L32 16")),
        ("1.125", "1.25", Some("M32 16 L48 16")),
        ("0.4", "1.4", Some(SQUARE)),
        ("-1.4", "-0.4", Some(SQUARE)),
        ("0.75", "2.5", Some(SQUARE)),
        ("1.25", "1.25", None),
        ("1.25", "0.75", None),
    ] {
        write_trim_scene(
            &file,
            SQUARE,
            &format!(r#"<trim start="{start}" end="{end}"/>"#),
        );
        let expected: Vec<_> = expected
            .into_iter()
            .map(|d| BezPath::from_svg(d).unwrap())
            .collect();
        assert_eq!(stroke_paths(&file, &[]), expected, "{start} to {end}");
    }
    write_trim_scene(&file, SQUARE, r#"<trim start="0.4" end="1.399999999999"/>"#);
    let paths = stroke_paths(&file, &[]);
    assert_eq!(paths.len(), 1);
    assert!(matches!(
        paths[0].elements().last(),
        Some(PathEl::LineTo(_))
    ));
}

#[test]
fn closed_trim_samples_the_head_before_wrapping() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("trim.nothing");
    write_trim_scene(
        &file,
        SQUARE,
        r#"<trim start="0.875" end="0.875">
      <animate attributeName="end" fill="freeze">
        <key frame="0" value="0.875" ease="linear"/>
        <key frame="8" value="1.375"/>
      </animate>
    </trim>"#,
    );
    // The closing edge ends at frame 2. The head advances across the top edge next.
    for (frame, expected) in [("2", "M16 32 L16 16"), ("4", "M16 32 L16 16 L32 16")] {
        assert_eq!(
            stroke_paths(&file, &["--frame", frame]),
            vec![BezPath::from_svg(expected).unwrap()]
        );
    }
}

#[test]
fn open_and_compound_trims_diagnose_unbounded_base_values_and_future_keys() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("trim.nothing");
    // Returning to the first point geometrically does not close this contour.
    let open = "M16 16 L48 16 L48 48 L16 48 L16 16";
    for (trim, owner) in [
        (r#"<trim start="0.5" end="1.25"/>"#, "<trim>"),
        (r#"<trim start="-0.25" end="0.5"/>"#, "<trim>"),
        (
            r#"<trim start="0" end="1"><animate attributeName="end">
          <key frame="0" value="1" ease="linear"/>
          <key frame="8" value="1.25"/>
        </animate></trim>"#,
            "<key>",
        ),
    ] {
        for path in [open, "M2 2 H10 Z M20 20 H30 Z"] {
            write_trim_scene(&file, path, trim);
            let result = cli(&file).args(["--frame", "0"]).output().unwrap();
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert!(!result.status.success(), "{path} with {trim}");
            assert!(result.stdout.is_empty());
            assert!(stderr.contains(owner), "{stderr}");
        }
    }
}

#[test]
fn scene_diagnoses_invalid_background_colors_and_rejects_viewport_tracks() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("scene.nothing");
    for (base, property, end, message) in [
        ("green", "background", "#FFFFFFFF", "#RRGGBBAA"),
        ("#00000000", "background", "#fff", "#RRGGBBAA"),
        ("#00000000", "width", "32", "invalid animation target"),
    ] {
        fs::write(
            &file,
            format!(
                r##"<scene width="32" height="32" frame-rate="24" background="{base}">
                 <animate attributeName="{property}">
                   <key frame="8" value="#FFFFFFFF" ease="linear"/>
                   <key frame="16" value="{end}"/>
                 </animate></scene>"##
            ),
        )
        .unwrap();
        let output = cli(&file).args(["--frame", "0"]).output().unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && error.contains(message),
            "{error}"
        );
    }
}

#[test]
fn rectangle_writes_standalone_svg() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("output.svg");
    let output = cli(&specimen("conformance/rectangle.nothing"))
        .arg("-o")
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stdout.is_empty());

    let svg = fs::read_to_string(path).unwrap();
    let doc = Document::parse(&svg).unwrap();
    let root = doc.root_element();
    assert!(root.has_tag_name((SVG_NS, "svg")));
    assert_eq!(root.attribute("viewBox"), Some("0 0 64 64"));
    assert!(root.descendants().any(|n| {
        n.attribute("fill")
            .is_some_and(|fill| fill.eq_ignore_ascii_case("#cd6843"))
    }));
}

fn rasterized(svg: &str) -> resvg::tiny_skia::Pixmap {
    use resvg::usvg;
    let tree =
        usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default()).unwrap();
    let size = tree.size().to_int_size();
    let mut picture = resvg::tiny_skia::Pixmap::new(size.width(), size.height()).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::identity(),
        &mut picture.as_mut(),
    );
    picture
}

#[test]
fn rectangle_rotates_and_grows_about_its_placed_center() {
    let input = specimen("conformance/boxed-geometry/centered-rectangle.nothing");
    assert_eq!(
        svg_output(&input, &[]),
        svg_output(&input, &["--frame", "0"])
    );
    for (frame, primary) in [
        ("0", (26..38, 20..28)),
        ("4", (28..36, 18..30)),
        ("8", (28..36, 14..34)),
    ] {
        let picture = rasterized(&svg_output(&input, &["--frame", frame]));
        assert_eq!((picture.width(), picture.height()), (80, 56));
        let boxes = [primary, (56..66, 8..14), (56..66, 21..27), (51..61, 40..46)];
        for y in 0..picture.height() {
            for x in 0..picture.width() {
                let covered = boxes
                    .iter()
                    .any(|(xs, ys)| xs.contains(&x) && ys.contains(&y));
                let value = if covered { 255 } else { 0 };
                let pixel = picture.pixel(x, y).unwrap();
                assert_eq!(
                    [pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()],
                    [value; 4],
                    "frame {frame}, pixel ({x}, {y})"
                );
            }
        }
    }
}

#[test]
fn boxed_rectangle_clearance_follows_the_sampled_width() {
    let input = specimen("conformance/boxed-geometry/clearance.nothing");
    let base = svg_output(&input, &[]);
    assert_eq!(base, svg_output(&input, &["--frame", "0"]));
    let middle = svg_output(&input, &["--frame", "4"]);
    assert!(middle.contains(r#"d="M-60 0L-12 0L-12 16L-60 16Z""#));
    assert!(middle.contains(r#"d="M-56 0L-8 0L-8 16L-56 16Z""#));
    let end = rasterized(&svg_output(&input, &["--frame", "8"]));
    for (x, y, alpha) in [(20, 12, 255), (84, 36, 255), (20, 36, 0), (84, 12, 0)] {
        assert_eq!(end.pixel(x, y).unwrap().alpha(), alpha, "({x}, {y})");
    }
    let start = rasterized(&svg_output(&input, &["--frame", "0"]));
    for y in [12, 36] {
        assert_eq!(start.pixel(84, y).unwrap().alpha(), 255);
    }
}

#[test]
fn boxed_ellipse_resolves_tracks_before_placement() {
    let input = specimen("conformance/boxed-geometry/rotated-ellipse.nothing");
    for (frame, local_point, center, child) in [
        (None, "24 4", (60, 40), (60, 48)),
        (Some("0"), "12 4", (60, 40), (60, 36)),
        (Some("4"), "28 4", (60, 44), (60, 52)),
        (Some("8"), "28 4", (60, 36), (60, 52)),
    ] {
        let mut args = vec!["--inspect-attachments"];
        if let Some(frame) = frame {
            args.extend(["--frame", frame]);
        }
        let svg = svg_output(&input, &args);
        let xml = Document::parse(&svg).unwrap();
        let attached = xml
            .descendants()
            .find(|n| n.attribute("data-ncf-address") == Some("0/1"))
            .unwrap();
        assert_eq!(attached.attribute("data-ncf-point"), Some(local_point));
        let picture = rasterized(&svg);
        let pixel = |(x, y)| picture.pixel(x, y).unwrap();
        assert_eq!(pixel((64, 24)).red(), 255, "{frame:?}");
        assert_eq!(pixel(child).blue(), 255, "{frame:?}");
        assert_eq!(
            pixel(center).red(),
            if frame == Some("0") { 0 } else { 255 },
            "{frame:?}"
        );
    }
}

#[test]
fn boxed_geometry_diagnoses_legacy_names_wrong_owners_and_invalid_scalars() {
    let directory = tempfile::tempdir().unwrap();
    let input = directory.path().join("boxed.nothing");
    let check = |element: &str, diagnostic: &str| {
        fs::write(
            &input,
            format!(r#"<scene width="32" height="32" frame-rate="24">{element}</scene>"#),
        )
        .unwrap();
        let result = cli(&input).args(["--frame", "0"]).output().unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && stderr.contains(diagnostic),
            "{stderr}"
        );
    };
    for (owner, size, names) in [
        ("rect", r#"width="4" height="8""#, ["x", "y"]),
        ("circle", r#"r="4""#, ["cx", "cy"]),
        ("ellipse", r#"rx="4" ry="8""#, ["cx", "cy"]),
    ] {
        for name in names {
            check(
                &format!(r#"<shape><{owner} {size} {name}="1"/></shape>"#),
                &format!(r#"attribute "{name}" does not belong on <{owner}>"#),
            );
            check(
                &format!(
                    r#"<shape><{owner} {size}><animate attributeName="{name}"><key frame="0" value="1"/><key frame="1" value="2"/></animate></{owner}></shape>"#
                ),
                &format!("invalid animation target {owner}.{name}"),
            );
        }
    }
    check(
        r#"<shape anchor-u="0.5"><rect width="4" height="8"/></shape>"#,
        r#"attribute "anchor-u" does not belong on <shape>"#,
    );
    check(
        r#"<shape><line x1="0" y1="0" x2="4" y2="8"><animate attributeName="offset-y"><key frame="0" value="0"/><key frame="1" value="2"/></animate></line></shape>"#,
        "invalid animation target line.offset-y",
    );
    check(
        r#"<shape><circle r="4" offset-x="1e999"/></shape>"#,
        "finite",
    );
    check(
        r#"<shape><ellipse rx="4" ry="8"><animate attributeName="anchor-v"><key frame="0" value="0" ease="linear"/><key frame="1" value="NaN"/></animate></ellipse></shape>"#,
        "<key>",
    );
    fs::write(
        &input,
        r##"<scene xmlns:h="urn:host" width="32" height="32">
          <shape><rect width="4" height="8" h:x="16" h:anchor-u="0" h:offset-y="10"/>
            <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
          </shape>
        </scene>"##,
    )
    .unwrap();
    assert!(svg_output(&input, &[]).contains(r#"d="M-2 -4L2 -4L2 4L-2 4Z""#));
}

#[test]
fn boxed_registration_rejects_nonfinite_resolved_bounds() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("overflow.nothing");
    for geometry in [
        r#"<rect width="1e200" height="8" anchor-u="1e200"/>"#,
        r#"<rect width="1e308" height="8" anchor-u="0" offset-x="1e308" corner-radius="2"/>"#,
        r#"<ellipse rx="8" ry="1e200" anchor-v="1e200"/>"#,
    ] {
        fs::write(
            &input,
            format!(
                r##"<scene width="32" height="32" frame-rate="24">
                  <shape>{geometry}
                    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
                  </shape>
                </scene>"##
            ),
        )
        .unwrap();
        for args in [&[][..], &["--frame", "0", "--best-effort"][..]] {
            let output = cli(&input).args(args).output().unwrap();
            let stderr = String::from_utf8_lossy(&output.stderr);
            assert!(
                !output.status.success() && stderr.contains("registered box is not finite"),
                "{geometry} {args:?}: {stderr}"
            );
        }
    }
}

#[test]
fn rectangle_rejects_invalid_corner_bases_and_future_keys() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("corner.nothing");
    for name in [
        "corner-radius",
        "corner-top-left-radius",
        "corner-top-right-radius",
        "corner-bottom-right-radius",
        "corner-bottom-left-radius",
    ] {
        for (suffix, owner, reason) in [
            (format!(r#" {name}="-1"/>"#), "<rect>", name),
            (format!(r#" {name}="1e999"/>"#), "<rect>", "finite"),
            (
                format!(
                    r#">
      <animate attributeName="{name}" fill="freeze">
        <key frame="0" value="0" ease="linear"/>
        <key frame="24" value="-1"/>
      </animate>
    </rect>"#
                ),
                "<key>",
                name,
            ),
        ] {
            let scene = format!(
                r##"<scene width="16" height="16" frame-rate="24">
  <shape><rect offset-x="0" offset-y="0" width="16" height="16"{suffix}
    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
  </shape>
</scene>"##
            );
            fs::write(&file, scene).unwrap();
            let result = cli(&file).args(["--frame", "0"]).output().unwrap();
            let stderr = String::from_utf8(result.stderr).unwrap();
            assert!(!result.status.success(), "{name}: {suffix}");
            assert!(result.stdout.is_empty());
            assert!(
                stderr.contains(owner) && stderr.contains(reason),
                "{stderr}"
            );
        }
    }
}

#[test]
fn mask_declaration_can_move_past_its_content() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mask.nothing");
    let mask = r#"<mask type="geometry"><shape><circle anchor-u="0" offset-x="2" offset-y="10" r="8"/></shape></mask>"#;
    let shape = r##"<shape><rect anchor-u="0" anchor-v="0" width="20" height="20"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>"##;
    let wrap = |first, last| {
        format!(r#"<scene width="20" height="20"><group>{first}{last}</group></scene>"#)
    };
    fs::write(&path, wrap(mask, shape)).unwrap();
    let before = svg_output(&path, &[]);
    fs::write(&path, wrap(shape, mask)).unwrap();
    let after = svg_output(&path, &[]);
    assert_eq!(before, after);
    let doc = Document::parse(&before).unwrap();
    assert!(
        doc.descendants()
            .filter(|n| n.has_tag_name((SVG_NS, "clipPath")))
            .flat_map(|n| n.descendants())
            .any(|n| n.attribute("d") == Some("M18 10A8 8 0 1 1 2 10A8 8 0 1 1 18 10Z"))
    );
}

#[test]
fn locator_errors_follow_the_sampled_value() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("locator.nothing");
    let scene = r#"<scene width="80" height="32" frame-rate="24">
      <shape u="0.5"><rect width="4" height="4"/>
        <animate attributeName="u" fill="freeze">
          <key frame="10" value="0.25" ease="hold"/><key frame="20" value="bad"/>
        </animate>
      </shape></scene>"#;
    let inspect = |frame: &str, x: &str, invalid: bool| {
        let sample = cli(&file)
            .args(["--frame", frame, "--inspect-attachments", "--best-effort"])
            .output()
            .unwrap();
        assert!(sample.status.success());
        let svg = String::from_utf8(sample.stdout).unwrap();
        assert!(svg.contains(&format!(r#"data-ncf-point="{x} 0""#)));
        let report = String::from_utf8(sample.stderr).unwrap();
        assert_eq!(
            invalid,
            report.contains(r#"u="bad" is not a finite number"#),
            "{report}"
        );
    };
    fs::write(&file, scene).unwrap();
    inspect("0", "40", false);
    inspect("10", "20", false);
    inspect("20", "0", true);
    fs::write(&file, scene.replace(r#"u="0.5""#, r#"u="bad""#)).unwrap();
    inspect("0", "0", true);
    inspect("10", "20", false);
}

#[test]
fn card_frame_matches_exact_time_and_resolves_source_files() {
    let card = specimen("examples/composition-card.nothing");
    let svg = svg_output(&card, &["--frame", "24"]);
    assert_eq!(svg, svg_output(&card, &["--time", "1s"]));
    assert_ne!(svg, svg_output(&card, &["--frame", "12"]));
    assert!(!svg.contains("card-picture.nothing"));
    let doc = Document::parse(&svg).unwrap();
    assert_eq!(doc.root_element().attribute("viewBox"), Some("0 0 320 200"));
}

#[test]
fn fields_of_performances_and_shaders_remain_host_metadata_on_legacy_owners() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("labels.nothing");
    let fields = r#"action="menu" inputs="label" rate="fast" fade-in="yes" fade-out="no" axis="z" name="left hand""#;
    for group in ["<group>", "<group id='body'>"] {
        let scene = format!(
            r##"<scene width="32" height="16" frame-rate="24">{group}
              <shape><rect width="8" height="8"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
            </group></scene>"##
        );
        let animated = scene.replace(
            "</group>",
            r#"<animate attributeName="translate-x">
              <key frame="0" value="0" ease="linear"/><key frame="2" value="4"/>
            </animate></group>"#,
        );
        for source in [scene, animated] {
            fs::write(&input, &source).unwrap();
            let expected = svg_output(&input, &["--frame", "1"]);
            let labeled = source
                .replace("<shape>", &format!("<shape {fields}>"))
                .replace("<animate ", r#"<animate action="menu" "#);
            fs::write(&input, labeled).unwrap();
            assert_eq!(svg_output(&input, &["--frame", "1"]), expected);
        }
    }
}

#[test]
fn host_attributes_do_not_supply_core_values_or_animation_targets() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("owner.nothing");
    let scene = r##"<scene width="16" height="8"><shape><rect width="4" height="4"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape></scene>"##;
    fs::write(&input, scene).unwrap();
    let expected = svg_output(&input, &[]);
    let with_host = scene
        .replace("<scene ", r#"<scene xmlns:h="urn:host" h:width="32" "#)
        .replace("<shape>", r#"<shape h:opacity="0">"#)
        .replace("<rect ", r#"<rect h:width="2" "#);
    fs::write(&input, with_host).unwrap();
    assert_eq!(svg_output(&input, &[]), expected);
    let morph = r#"<scene xmlns:h="urn:host" width="16" height="8">
      <group><morph id="turn" name="Turn" h:rotate="12"/></group>
    </scene>"#;
    fs::write(&input, morph).unwrap();
    assert!(svg_output(&input, &[]).contains("<svg"));
    fs::write(&input, morph.replace("h:rotate", "rotate")).unwrap();
    let result = cli(&input).output().unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("does not belong on <morph>"));
    for (node, message) in [
        (
            r#"<rect offset-x="0" offset-y="0" h:width="16" height="16"/>"#,
            "missing required attribute width",
        ),
        (
            r#"<rect offset-x="0" offset-y="0" width="16" height="16" href="x"/>"#,
            "does not belong on <rect>",
        ),
        (
            r#"<rect offset-x="0" offset-y="0" width="16" height="16" name="Box"><animate attributeName="name"><key frame="0" value="a"/><key frame="1" value="b"/></animate></rect>"#,
            "invalid animation target rect.name",
        ),
    ] {
        fs::write(&input, format!(r#"<scene xmlns:h="urn:host" width="16" height="16" frame-rate="24"><shape>{node}</shape></scene>"#)).unwrap();
        let result = cli(&input).output().unwrap();
        let error = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && error.contains(message),
            "{error}"
        );
    }
}

#[test]
fn error_locates_bad_owner_and_preserves_requested_output() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("unknown.nothing");
    let output = dir.path().join("existing.svg");
    fs::write(
        &input,
        "<scene width=\"4\" height=\"4\">\n  <crop/>\n</scene>",
    )
    .unwrap();
    fs::write(&output, b"previous review").unwrap();
    let failure = cli(&input).arg("--output").arg(&output).output().unwrap();
    assert!(!failure.status.success());
    assert!(failure.stdout.is_empty());
    let stderr = String::from_utf8(failure.stderr).unwrap();
    assert!(stderr.contains("unknown.nothing:2:3"), "{stderr}");
    assert!(stderr.contains("<crop>"), "{stderr}");
    assert_eq!(fs::read(&output).unwrap(), b"previous review");
}

#[test]
fn nested_placement_frames_use_each_declaring_scene_rate() {
    let dir = tempfile::tempdir().unwrap();
    let parent = dir.path().join("shot.nothing");
    fs::copy(
        specimen("examples/graphic.nothing"),
        dir.path().join("graphic.nothing"),
    )
    .unwrap();
    fs::write(
        &parent,
        r#"<scene width="224" height="64" frame-rate="30000/1001">
        <sequence href="graphic.nothing" begin="1f" dur="3s" source-start="1/4s"/>
    </scene>"#,
    )
    .unwrap();

    // The graphic's 24 fps inline placement occupies [12f, 72f).
    // Its first picture is 1/4s after frame 1 of the parent.
    for (instant, visible) in [
        ("8500/30000s", false),
        ("8501/30000s", true),
        ("83500/30000s", true),
        ("83501/30000s", false),
    ] {
        let svg = svg_output(&parent, &["--time", instant]);
        assert_eq!(svg.contains(r##"fill="#3366ff""##), visible, "{instant}");
    }
}

#[test]
fn placement_units_reject_fractional_frames_and_frame_source_offsets() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shot.nothing");
    for (begin, dur, start, message) in [
        ("1/2f", "1s", "0s", "begin: expected an integer"),
        ("0s", "1.5f", "0s", "dur: expected an integer"),
        ("0f", "0f", "0s", "dur must be positive"),
        ("0s", "-1f", "0s", "dur must be positive"),
        ("0s", "1s", "2f", "source-start: expected seconds"),
    ] {
        fs::write(
            &path,
            format!(
                r#"<scene width="8" height="8" frame-rate="24">
            <sequence begin="{begin}" dur="{dur}" source-start="{start}"/>
        </scene>"#
            ),
        )
        .unwrap();
        let output = cli(&path).args(["--frame", "0"]).output().unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && error.contains(message),
            "{error}"
        );
    }
}

#[test]
fn cyclic_placement_reports_referencing_owner() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.nothing");
    let b = dir.path().join("b.nothing");
    let scene = |href| {
        format!(
            r#"<scene width="4" height="4" frame-rate="24">
    <sequence href="{href}" begin="0s" dur="2s" source-start="0s"/>
</scene>"#
        )
    };
    fs::write(&a, scene("./b.nothing")).unwrap();
    fs::write(&b, scene("./a.nothing")).unwrap();
    let failure = cli(&a).args(["--time", "1/2s"]).output().unwrap();
    assert!(!failure.status.success());
    let stderr = String::from_utf8(failure.stderr).unwrap();
    assert!(
        stderr.contains("b.nothing:2:5") && stderr.contains("<sequence>"),
        "{stderr}"
    );
    assert!(stderr.contains("cyclic"), "{stderr}");
    assert!(failure.stdout.is_empty());
}

#[test]
fn inactive_placement_can_be_sampled_without_its_picture_or_mask() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shot.nothing");
    fs::write(
        &path,
        r#"<scene width="8" height="8" frame-rate="24">
      <sequence href="footage.mp4" begin="2s" dur="1s" source-start="0s">
        <mask type="alpha"><shape><rect anchor-u="0" anchor-v="0" width="8" height="8"/>
          <fill><paint><image href="alpha.png"/></paint></fill>
        </shape></mask>
      </sequence>
    </scene>"#,
    )
    .unwrap();
    let svg = svg_output(&path, &["--time", "0s"]);
    assert!(
        !Document::parse(&svg)
            .unwrap()
            .root_element()
            .children()
            .any(|n| n.is_element())
    );
    let active = cli(&path).args(["--time", "2s"]).output().unwrap();
    assert!(!active.status.success());
    assert!(
        String::from_utf8(active.stderr)
            .unwrap()
            .contains("<sequence>")
    );
}

const PNG_SCENE: &str = r#"<scene width="64" height="48">
  <shape><rect anchor-u="0.5" anchor-v="1" offset-x="27" offset-y="36" width="38" height="32"/>
    <fill><paint><image href="plate.png" preserveAspectRatio="xMidYMid slice"/></paint></fill>
  </shape></scene>"#;

#[test]
fn still_webp_paint_embeds_the_original_and_rejects_bad_data() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("room.nothing");
    let art = dir.path().join("plate.webp");
    fs::write(&scene, PNG_SCENE.replace("plate.png", "plate.webp")).unwrap();
    let mut bytes = Vec::new();
    image_webp::WebPEncoder::new(&mut bytes)
        .encode(&[9, 80, 170, 128], 1, 1, image_webp::ColorType::Rgba8)
        .unwrap();
    fs::write(&art, &bytes).unwrap();
    let svg = svg_output(&scene, &[]);
    assert!(svg.contains(&format!(
        "data:image/webp;base64,{}",
        STANDARD.encode(&bytes)
    )));
    let raster = cli(&scene).arg("--png").output().unwrap();
    assert!(raster.status.success());
    let mut reader = png::Decoder::new(std::io::Cursor::new(raster.stdout))
        .read_info()
        .unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    reader.next_frame(&mut pixels).unwrap();
    assert_eq!(pixels[(24 * 64 + 27) * 4 + 3], 128);
    assert_eq!(pixels[3], 0);
    fs::write(&art, &bytes[..bytes.len() / 2]).unwrap();
    let output = cli(&scene).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid WebP"));
}

#[test]
fn lossless_webp_mesh_matches_png_under_deformation_with_or_without_the_alpha_hint() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("mesh.nothing");
    let rgba = [17, 86, 211, 191, 241, 12, 54, 0];
    let mut png = Vec::new();
    let mut encoder = png::Encoder::new(&mut png, 2, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&rgba)
        .unwrap();
    let mut webp = Vec::new();
    image_webp::WebPEncoder::new(&mut webp)
        .encode(&rgba, 2, 1, image_webp::ColorType::Rgba8)
        .unwrap();
    let sample = |href: &str, bytes: &[u8]| {
        fs::write(dir.path().join(href), bytes).unwrap();
        fs::write(
            &scene,
            format!(
                r#"<scene width="7" height="4" frame-rate="24">
          <mesh href="{href}" points="0,0 2,0 2,1 0,1" triangles="0 1 2 0 2 3">
            <animate attributeName="points">
              <key frame="0" value="0,0 7,0 7,4 0,4" ease="linear"/>
              <key frame="2" value="0,0 6,0 7,4 0,4"/>
            </animate>
          </mesh>
        </scene>"#
            ),
        )
        .unwrap();
        svg_output(&scene, &["--frame", "0", "--fonts-only"])
    };
    let reference = sample("layer.png", &png);
    assert!(reference.contains("data:image/png;base64,"));
    assert_eq!(reference, sample("layer.WeBp", &webp));
    // VP8L alpha_is_used is only a hint. Actual pixel alpha still applies.
    assert_eq!(&webp[12..16], b"VP8L");
    webp[24] &= !0x10;
    assert_eq!(reference, sample("layer.WeBp", &webp));
}

#[test]
fn webp_texture_errors_locate_the_mesh_and_preserve_the_previous_output() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("mesh.nothing");
    let destination = dir.path().join("preview.svg");
    fs::write(&destination, "previous").unwrap();
    let refuse = |href: &str, bytes: &[u8], reason: &str| {
        fs::write(dir.path().join(href), bytes).unwrap();
        fs::write(
            &scene,
            format!(
                r#"<scene width="8" height="8">
  <mesh href="{href}" points="0,0 8,0 8,8" triangles="0 1 2"/>
</scene>"#
            ),
        )
        .unwrap();
        let output = cli(&scene)
            .arg("--fonts-only")
            .arg("-o")
            .arg(&destination)
            .output()
            .unwrap();
        let error = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{error}");
        assert!(
            error.contains("mesh.nothing:2:3")
                && error.contains("<mesh>")
                && error.contains(reason),
            "{error}"
        );
        assert_eq!(fs::read(&destination).unwrap(), b"previous");
    };
    let fixture = |name: &str| fs::read(specimen("conformance/painted-meshes").join(name)).unwrap();
    let mut animated = fixture("animated.webp");
    // Keep exactly the first complete ANMF. Freezing it would hide an error.
    let second = animated.windows(4).rposition(|c| c == b"ANMF").unwrap();
    animated.truncate(second);
    animated[4..8].copy_from_slice(&(second as u32 - 8).to_le_bytes());
    refuse("layer.webp", &animated, "animated WebP");
    animated[20] &= !2;
    refuse("layer.webp", &animated, "animated WebP");
    // Even a frame chunk without the flag or ANIM cannot be a still.
    animated[30..34].copy_from_slice(b"JUNK");
    refuse("layer.webp", &animated, "animated WebP");
    let mut png = fixture("half.png");
    refuse("layer.webp", &png, "invalid WebP");
    *png.last_mut().unwrap() ^= 1;
    refuse("layer.png", &png, "invalid PNG");
    let mut invalid_icc = Vec::new();
    let mut encoder = image_webp::WebPEncoder::new(&mut invalid_icc);
    encoder.set_icc_profile(vec![0; 32]);
    encoder
        .encode(&[9, 80, 170, 128], 1, 1, image_webp::ColorType::Rgba8)
        .unwrap();
    refuse("layer.webp", &invalid_icc, "invalid WebP ICC profile");
    let mut webp = fixture("still-lossless.webp");
    refuse("layer.png", &webp, "invalid PNG");
    refuse("layer.webp", &webp[..webp.len() - 1], "invalid WebP");
    // A 16,384 × 16,384 VP8L canvas would exceed the preview's pixel limit.
    assert_eq!(&webp[12..16], b"VP8L");
    webp[21..25].copy_from_slice(&0x1fff_ffffu32.to_le_bytes());
    refuse("layer.webp", &webp, "invalid WebP dimensions");
}

#[test]
fn embeds_the_png_relative_to_its_declaring_scene() {
    let dir = tempfile::tempdir().unwrap();
    let scenes = dir.path().join("scenes");
    fs::create_dir(&scenes).unwrap();
    let bytes = fs::read(specimen("../fixtures/images/checker.png")).unwrap();
    fs::write(scenes.join("plate.png"), &bytes).unwrap();
    fs::write(scenes.join("picture.nothing"), PNG_SCENE).unwrap();
    let shot = dir.path().join("main.nothing");
    fs::write(
        &shot,
        r#"<scene width="64" height="48" frame-rate="30">
          <sequence href="scenes/picture.nothing" begin="0s" dur="1s" source-start="0s"/>
        </scene>"#,
    )
    .unwrap();
    let svg = svg_output(&shot, &["--frame", "3"]);
    let doc = Document::parse(&svg).unwrap();
    let image = doc
        .descendants()
        .find(|n| n.has_tag_name((SVG_NS, "image")))
        .unwrap();
    let href = image
        .attribute(("http://www.w3.org/1999/xlink", "href"))
        .unwrap();
    assert_eq!(
        STANDARD
            .decode(href.strip_prefix("data:image/png;base64,").unwrap())
            .unwrap(),
        bytes
    );
    assert_eq!(
        image.attribute("preserveAspectRatio"),
        Some("xMidYMid slice")
    );
    assert_eq!(image.attribute("x"), Some("8"));
    assert_eq!(image.attribute("y"), Some("4"));
    assert_eq!(image.attribute("width"), Some("38"));
}

#[test]
fn image_errors_identify_the_paint_and_preserve_files() {
    let dir = tempfile::tempdir().unwrap();
    let shot = dir.path().join("main.nothing");
    let plate = dir.path().join("plate.png");
    let output = dir.path().join("output.svg");
    fs::write(&shot, PNG_SCENE).unwrap();
    fs::write(&output, "previous review").unwrap();
    let failure = |destination: &Path| {
        let result = cli(&shot).arg("-o").arg(destination).output().unwrap();
        assert!(!result.status.success());
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains("main.nothing:3:") && stderr.contains("<image>"),
            "{stderr}"
        );
        stderr
    };
    assert!(failure(&output).contains("plate.png"));
    let bytes = fs::read(specimen("../fixtures/images/checker.png")).unwrap();
    fs::write(&plate, &bytes[..bytes.len() / 2]).unwrap();
    assert!(failure(&output).contains("invalid PNG"));
    assert_eq!(fs::read(&output).unwrap(), b"previous review");
    fs::write(&plate, &bytes).unwrap();
    assert!(failure(&plate).contains("overwrite PNG"));
    assert_eq!(fs::read(&plate).unwrap(), bytes);
}

#[test]
fn linked_svg_is_an_isolated_image_and_errors_preserve_the_destination() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("scene.nothing");
    let artwork = dir.path().join("mark.svg");
    let output = dir.path().join("frame.svg");
    let bytes = fs::read(specimen("examples/linked-artwork/mark.svg")).unwrap();
    fs::write(&artwork, &bytes).unwrap();
    fs::copy(specimen("examples/linked-artwork/scene.nothing"), &scene).unwrap();
    let svg = svg_output(&scene, &["--frame", "6"]);
    let doc = Document::parse(&svg).unwrap();
    let images: Vec<_> = doc
        .descendants()
        .filter(|n| n.has_tag_name((SVG_NS, "image")))
        .collect();
    assert_eq!(images.len(), 2);
    for image in images {
        let href = image
            .attribute(("http://www.w3.org/1999/xlink", "href"))
            .unwrap();
        assert_eq!(
            STANDARD
                .decode(href.strip_prefix("data:image/svg+xml;base64,").unwrap())
                .unwrap(),
            bytes
        );
    }
    let run = |dest: &Path| {
        cli(&scene)
            .args(["--frame", "0", "-o"])
            .arg(dest)
            .output()
            .unwrap()
    };
    let overwrite = run(&artwork);
    assert!(!overwrite.status.success());
    assert!(String::from_utf8_lossy(&overwrite.stderr).contains("overwrite SVG"));
    assert_eq!(fs::read(&artwork).unwrap(), bytes);
    fs::write(&output, "previous sample").unwrap();
    for invalid in ["<svg", "<scene/>"] {
        fs::write(&artwork, invalid).unwrap();
        let result = run(&output);
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("<image>: invalid SVG"));
        assert_eq!(fs::read(&output).unwrap(), b"previous sample");
    }
}

#[test]
fn svg_path_keeps_its_source_spelling_and_accepts_an_empty_contour() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("path.nothing");
    let d = "m1e1,10  3-2h.5v3s2,2 4,0t4 0a5 3 -30 0110 5z";
    write_trim_scene(&file, d, "");
    let before = fs::read_to_string(&file).unwrap();
    for width in ["8", "12"] {
        let source = before.replace("stroke-width=\"8\"", &format!("stroke-width=\"{width}\""));
        fs::write(&file, &source).unwrap();
        let svg = svg_output(&file, &[]);
        let doc = Document::parse(&svg).unwrap();
        let path = doc
            .descendants()
            .find(|n| n.has_tag_name((SVG_NS, "path")))
            .unwrap();
        assert_eq!(path.attribute("d"), Some(d));
        assert_eq!(path.attribute("stroke-width"), Some(width));
        assert_eq!(fs::read_to_string(&file).unwrap(), source);
    }
    write_trim_scene(&file, "", "");
    assert!(stroke_paths(&file, &[]).is_empty());
}

#[test]
fn malformed_paths_reject_the_whole_sample_including_bad_future_keys() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("bad-path.nothing");
    let destination = dir.path().join("review.svg");
    fs::write(&destination, "previous review").unwrap();
    for d in [
        "L1 2",
        "M0 0L12",
        "M0 0,",
        "M0 0, H2",
        "M10. 2",
        "M0 0A3 4 0 2 1 8 9",
        "M0 0z1 2",
        "M0 0 X9 2",
        "M0 0L1e99foo 0",
    ] {
        write_trim_scene(&file, d, "");
        let output = cli(&file).arg("-o").arg(&destination).output().unwrap();
        assert!(!output.status.success(), "{d}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("<path>"));
        assert_eq!(fs::read_to_string(&destination).unwrap(), "previous review");
    }

    fs::write(
        &file,
        r#"<scene width="32" height="32" frame-rate="24">
      <shape><path d="M0 0h5"><animate attributeName="d">
        <key frame="0" value="m0 0h5" ease="hold"/>
        <key frame="24" value="M0 0h"/>
      </animate></path></shape></scene>"#,
    )
    .unwrap();
    let output = cli(&file).args(["--frame", "0"]).output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("<key>"));
}

#[test]
fn compound_trim_measures_across_move_and_close_in_source_order() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("compound.nothing");
    // Lengths are 32, 8, 0, and 24. The draw after Z starts at the
    // origin of the closed contour, and moves have no measured length.
    let data = "m2 2h16z v8 m20 20h0 m4 0h24";
    write_trim_scene(&file, data, "");
    assert!(svg_output(&file, &[]).contains(data));
    for (start, end, expected) in [
        ("0", "0.5", "M2 2 L18 2 Z"),
        ("0.375", "0.75", "M10 2 L2 2 M2 2 L2 10 M26 30 L34 30"),
        ("0.5", "0.625", "M2 2 L2 10"),
        ("0.625", "0.75", "M26 30 L34 30"),
    ] {
        write_trim_scene(
            &file,
            data,
            &format!(r#"<trim start="{start}" end="{end}"/>"#),
        );
        assert_eq!(
            stroke_paths(&file, &[]),
            vec![BezPath::from_svg(expected).unwrap()]
        );
    }
    for (start, end) in [("0.5", "0.5"), ("0.75", "0.25")] {
        write_trim_scene(
            &file,
            data,
            &format!(r#"<trim start="{start}" end="{end}"/>"#),
        );
        assert!(stroke_paths(&file, &[]).is_empty());
    }
    write_trim_scene(&file, data, r#"<trim start="0" end="1"/>"#);
    assert!(svg_output(&file, &[]).contains(data));
}

#[test]
fn source_filter_errors_identify_the_owner_and_preserve_the_destination() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("effects.nothing");
    let output = dir.path().join("existing.svg");
    fs::write(&output, b"previous preview").unwrap();
    for (body, diagnostic) in [
        ("<filter/>", "unexpected element under <scene>"),
        ("<group><filter/><filter/></group>", "at most one filter"),
        (
            r##"<shape><circle r="4"/><box-shadow color="#FFFFFFFF"/></shape>"##,
            "rectangle geometry",
        ),
        ("<group><filter><drop-shadow/></filter></group>", "color"),
        ("<group><filter><inner-shadow/></filter></group>", "color"),
        (
            r##"<group><filter><inner-shadow spread="1" color="#11223344"/></filter></group>"##,
            "spread",
        ),
        (
            r##"<group><filter><inner-shadow sigma="-1" color="#11223344"/></filter></group>"##,
            "<inner-shadow>",
        ),
        (
            r##"<shape><rect offset-x="0" offset-y="0" width="12" height="12"/><box-shadow inset="yes" color="#11223344"/></shape>"##,
            "inset",
        ),
        (
            r#"<group><filter><blur sigma="-1"/></filter></group>"#,
            "<blur>",
        ),
        (
            r#"<group><filter><blur><animate attributeName="sigma"><key frame="0" value="0" ease="linear"/><key frame="12" value="-1"/></animate></blur></filter></group>"#,
            "<key>",
        ),
    ] {
        fs::write(
            &input,
            format!(r#"<scene width="32" height="32" frame-rate="24">{body}</scene>"#),
        )
        .unwrap();
        let failure = cli(&input)
            .args(["--frame", "0", "-o"])
            .arg(&output)
            .output()
            .unwrap();
        let message = String::from_utf8_lossy(&failure.stderr);
        assert!(
            !failure.status.success() && message.contains(diagnostic),
            "{body}: {message}"
        );
        assert_eq!(fs::read(&output).unwrap(), b"previous preview");
    }
}

#[test]
fn inset_shadow_switches_paint_phase_on_a_held_key() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("held-inset.nothing");
    let scene = |inset: &str, track: &str| {
        format!(
            r##"
        <scene width="32" height="32" frame-rate="24"><shape>
          <rect offset-x="16" offset-y="16" width="16" height="16"/>
          <box-shadow dx="4" inset="{inset}" color="#206080FF">{track}</box-shadow>
          <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
        </shape></scene>"##
        )
    };
    let sample = |inset, track, frame| {
        fs::write(&input, scene(inset, track)).unwrap();
        svg_output(&input, &["--frame", frame])
    };
    let track = r#"<animate attributeName="inset" fill="freeze">
      <key frame="0" value="false" ease="hold"/><key frame="12" value="true"/>
    </animate>"#;
    let outer = sample("false", "", "0");
    let inner = sample("true", "", "0");
    assert_ne!(outer, inner);
    assert_eq!(sample("false", track, "11"), outer);
    assert_eq!(sample("false", track, "12"), inner);
    assert_eq!(sample("false", track, "18"), inner);
}

#[test]
fn boolean_accepts_a_twice_wound_path_with_the_default_rule() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("winding.nothing");
    fs::write(
        &file,
        r#"<scene width="20" height="20"><shape><boolean type="union">
      <shape><path d="M1 1H9V9H1V1H9V9H1Z"/></shape>
      <shape><rect anchor-u="0" anchor-v="0" offset-x="10" offset-y="10" width="5" height="5"/></shape>
    </boolean></shape></scene>"#,
    )
    .unwrap();
    let output = cli(&file).output().unwrap();
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{error}");
}

#[test]
fn path_morph_places_its_marker_on_the_same_sampled_endpoint() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("morph.nothing");
    let xml = r##"<scene width="80" height="80" frame-rate="24">
      <shape><path d="M0 0L10 10"><animate attributeName="d" fill="freeze">
        <key frame="0" value="M0 0 10 10" ease="linear"/>
        <key frame="24" value="M0 0L30 50"/>
      </animate></path>
      <stroke stroke-width="1"><paint><solid color="#FFFFFFFF"/></paint></stroke>
      <shape vertex="1"><circle r="2"/></shape></shape></scene>"##;
    fs::write(&file, xml).unwrap();
    let output = svg_output(&file, &["--frame", "12", "--inspect-attachments"]);
    let svg = Document::parse(&output).unwrap();
    let rail = svg
        .descendants()
        .find(|n| n.attribute("stroke-width") == Some("1"))
        .unwrap();
    let data = BezPath::from_svg(rail.attribute("d").unwrap()).unwrap();
    assert_eq!(data.iter().last(), Some(PathEl::LineTo((20., 30.).into())));
    let marker = svg
        .descendants()
        .find(|n| n.attribute("data-ncf-address") == Some("0/0"))
        .unwrap();
    assert!(
        marker
            .attribute("transform")
            .unwrap()
            .starts_with("translate(20 30)")
    );

    fs::write(&file, xml.replace("M0 0L30 50", "M0 0Q20 30 30 50")).unwrap();
    let rejected = cli(&file).args(["--frame", "12"]).output().unwrap();
    assert!(!rejected.status.success());
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("matching structure"));
}

fn paint_path(svg: &str, address: &str) -> BezPath {
    let doc = Document::parse(svg).unwrap();
    let group = doc
        .descendants()
        .find(|n| n.attribute("data-ncf-paint") == Some(address))
        .unwrap_or_else(|| panic!("no paint group {address}"));
    let path = group
        .descendants()
        .find(|n| n.has_tag_name((SVG_NS, "path")))
        .unwrap();
    BezPath::from_svg(path.attribute("d").unwrap()).unwrap()
}

#[test]
fn skins_move_the_contour_that_masks_and_booleans_read() {
    use kurbo::Shape;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("skin.nothing");
    let scene = r##"<scene width="200" height="100" frame-rate="24" background="#FFFFFFFF">
      <group id="b">
        <animate attributeName="translate-x" fill="freeze">
          <key frame="0" value="0" ease="hold"/><key frame="1" value="10"/>
        </animate>
      </group>
      <group>
        <mask type="geometry"><shape><path d="M0 0 L20 0 L20 20 L0 20 Z"><skin bones="b"/></path></shape></mask>
        <shape><rect anchor-u="0" anchor-v="0" width="200" height="100"/><fill><paint><solid color="#000000FF"/></paint></fill></shape>
      </group>
      <shape>
        <boolean type="union">
          <shape><polygon points="0,40 20,40 20,60 0,60"><skin bones="b"/></polygon></shape>
          <shape><rect anchor-u="0" anchor-v="0" offset-x="100" offset-y="40" width="20" height="20"/></shape>
        </boolean>
        <fill><paint><solid color="#000000FF"/></paint></fill>
      </shape>
    </scene>"##;
    fs::write(&file, scene).unwrap();
    for (frame, left) in [("0", 0.0), ("1", 10.0)] {
        let svg = svg_output(&file, &["--frame", frame, "--inspect-attachments"]);
        let doc = Document::parse(&svg).unwrap();
        let clip = doc
            .descendants()
            .find(|n| n.has_tag_name((SVG_NS, "clipPath")))
            .and_then(|n| n.first_element_child())
            .unwrap();
        let mask = BezPath::from_svg(clip.attribute("d").unwrap()).unwrap();
        assert_eq!(mask.bounding_box().x0, left, "mask at frame {frame}");
        let union = paint_path(&svg, "2").bounding_box();
        assert_eq!(
            (union.x0, union.x1),
            (left, 120.0),
            "boolean at frame {frame}"
        );
    }

    // A best-effort reader reports the refused skin and draws the contour as authored.
    fs::write(
        &file,
        scene.replace(
            r#"<skin bones="b"/></polygon>"#,
            r#"<skin bones="c"/></polygon>"#,
        ),
    )
    .unwrap();
    let output = cli(&file).args(["--frame", "1"]).output().unwrap();
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains(r#":13:58: <skin>: no group has id "c""#),
        "{stderr}"
    );
    let output = cli(&file)
        .args(["--frame", "1", "--best-effort", "--inspect-attachments"])
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains(r#"no group has id "c""#));
    let svg = String::from_utf8(output.stdout).unwrap();
    assert_eq!(paint_path(&svg, "2").bounding_box().x0, 0.0);
}

#[test]
fn png_output_rasterizes_the_sample() {
    let output = cli(&specimen("conformance/skinning/01-bend.nothing"))
        .args(["--frame", "2", "--png"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let decoder = png::Decoder::new(std::io::Cursor::new(output.stdout));
    let mut reader = decoder.read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (200, 100));
    let at = |x: usize, y: usize| &pixels[(y * 200 + x) * 4..][..4];
    assert_eq!(at(100, 80), [0, 0, 0, 255], "the bent end hangs down");
    assert_eq!(at(140, 30), [255, 255, 255, 255], "its old place is clear");
}

#[test]
fn shape_key_refusals_are_located_at_the_target_and_name_the_instant() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("lean.nothing");
    let source = r##"<scene width="40" height="40" frame-rate="24">
  <group>
    <morph id="lean"><animate attributeName="weight" fill="freeze">
      <key frame="0" value="0" ease="hold"/><key frame="1" value="2"/>
    </animate></morph>
    <shape>
      <morph-target morph="lean" skew-x="45"/>
      <rect width="10" height="10"/>
      <fill><paint><solid color="#000000FF"/></paint></fill>
    </shape>
  </group>
</scene>"##;
    fs::write(&scene, source).unwrap();
    assert!(svg_output(&scene, &["--frame", "0"]).contains("skewX(0)"));
    let output = cli(&scene).args(["--frame", "1"]).output().unwrap();
    assert!(!output.status.success() && output.stdout.is_empty());
    let report = String::from_utf8_lossy(&output.stderr);
    assert!(
        report.contains("lean.nothing:7:7: <morph-target>: skew-x reaches 90 at frame 1;"),
        "{report}"
    );

    // A document refusal samples nothing at any frame.
    fs::write(
        &scene,
        source.replace(
            "<fill><paint>",
            r#"<fill><morph-target morph="lean" opacity="1"/><paint>"#,
        ),
    )
    .unwrap();
    let output = cli(&scene).args(["--frame", "0"]).output().unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8_lossy(&output.stderr)
            .contains(":9:13: <morph-target>: a morph target cannot be placed under <fill>")
    );
}

/// The four quarters of steps.png have alpha 255, 192, 128 and 64.
/// Both protected ends need 50 units. The middle vanishes at and below
/// their combined length, leaving a jump from the head to the tail.
#[test]
fn tonal_brush_protected_ends_keep_both_sides_of_the_join() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    // PNG is identified by signature.
    fs::copy(
        specimen("conformance/brush-strokes/tonal/assets/steps.png"),
        dir.path().join("steps"),
    )
    .unwrap();
    for end in [100, 120, 140] {
        fs::write(
            &scene,
            format!(
                r##"<scene width="160" height="80">
          <shape><line x1="20" y1="40" x2="{end}" y2="40"/>
            <stroke stroke-width="40">
              <brush type="stretch" href="steps" slice="25"/>
              <paint><solid color="#14120FFF"/></paint>
            </stroke>
          </shape>
        </scene>"##
            ),
        )
        .unwrap();
        let image = rasterized(&svg_output(&scene, &[]));
        let alpha = |x| image.pixel(x, 40).unwrap().alpha();
        assert_eq!(alpha(40), 255);
        assert_eq!(alpha(end - 30), 64);
        if end == 140 {
            assert_eq!(alpha(75), 192);
            assert_eq!(alpha(85), 128);
        }
    }
}

#[test]
fn the_whole_collapsed_middle_turns_at_a_corner() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    // Original CC0 test strip. Two disconnected streaks wholly within the
    // middle, with clear space between them and either protected end.
    fs::write(
        dir.path().join("streaks.svg"),
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20">
          <path d="M30 1H40V4H30Z M50 6H60V9H50Z"/>
        </svg>"#,
    )
    .unwrap();
    fs::copy(
        specimen("conformance/brush-strokes/tonal/assets/steps.png"),
        dir.path().join("steps.png"),
    )
    .unwrap();
    for artwork in ["steps.png", "streaks.svg"] {
        fs::write(
            &scene,
            format!(
                r##"<scene width="100" height="100">
          <shape><path d="M20 40H60V80"/>
            <stroke stroke-width="40">
              <brush type="stretch" href="{artwork}" slice="25"/>
              <paint><solid color="#14120FFF"/></paint>
            </stroke>
          </shape>
        </scene>"##
            ),
        )
        .unwrap();
        let svg = svg_output(&scene, &[]);
        let image = rasterized(&svg);
        let alpha = |x, y| image.pixel(x, y).unwrap().alpha();
        if artwork == "steps.png" {
            // At x=25 interpolation gives (255 + 192)/2, the maximum
            // over the collapsed middle from x=25 through x=75.
            assert_eq!(alpha(66, 34), 224);
        } else {
            assert!(!svg.contains("<image "));
            assert_eq!(alpha(70, 29), 255);
            assert_eq!(alpha(67, 33), 0);
            assert_eq!(alpha(63, 36), 255);
            assert_eq!(alpha(50, 25), 0);
            assert_eq!(alpha(75, 50), 0);
        }
    }
}

#[test]
fn brush_width_steps_keep_both_limits_for_svg_and_png() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    for asset in ["assets/box.svg", "tonal/assets/full.png"] {
        fs::copy(
            specimen(&format!("conformance/brush-strokes/{asset}")),
            dir.path().join("ink"),
        )
        .unwrap();
        for (left, right) in [(1., 0.25), (0.25, 1.)] {
            fs::write(&scene,format!(r##"<scene width="240" height="80">
              <shape><line x1="20" y1="40" x2="220" y2="40"/>
                <stroke stroke-width="40" stroke-profile-widths="{left} {left} {right} {right}" stroke-profile-positions="0 0.5 0.5 1">
                  <brush type="stretch" href="ink"/>
                  <paint><solid color="#14120FFF"/></paint>
                </stroke>
              </shape>
            </scene>"##)).unwrap();
            let svg = svg_output(&scene, &[]);
            assert_eq!(svg.contains("<image "), asset.ends_with("png"));
            let image = rasterized(&svg);
            for (x, width) in [(80, left), (119, left), (120, right), (160, right)] {
                let alpha = image.pixel(x, 55).unwrap().alpha();
                assert_eq!(alpha, if width == 1. { 255 } else { 0 }, "{asset}, x={x}");
            }
            // Put the width step at a corner. The arriving leg keeps the
            // earlier width up to the turn. The turn takes the later one.
            let corner = fs::read_to_string(&scene).unwrap().replace(
                r#"<line x1="20" y1="40" x2="220" y2="40"/>"#,
                r#"<path d="M20 40H60V80"/>"#,
            );
            fs::write(&scene, corner).unwrap();
            let image = rasterized(&svg_output(&scene, &[]));
            for (x, y, width) in [(59, 25, left), (69, 30, right), (75, 40, right)] {
                let alpha = image.pixel(x, y).unwrap().alpha();
                assert_eq!(
                    alpha,
                    if width == 1. { 255 } else { 0 },
                    "{asset}, ({x},{y})"
                );
            }
        }
    }
}

#[test]
fn tonal_brush_edges_stop_at_their_own_box_inside_a_crossing() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    // Original CC0 test strip. A transparent center and an opaque row at
    // either edge. The color in the palette must not reach the picture.
    let mut png = png::Encoder::new(
        fs::File::create(dir.path().join("strip.png")).unwrap(),
        1,
        4,
    );
    png.set_color(png::ColorType::Indexed);
    png.set_palette([255, 0, 0, 0, 255, 0].as_slice());
    png.set_trns([0, 255].as_slice());
    let mut writer = png.write_header().unwrap();
    writer.write_image_data(&[1, 0, 0, 1]).unwrap();
    writer.finish().unwrap();
    fs::write(
        &scene,
        r##"<scene width="200" height="120">
      <shape scale-x="2" scale-y="2">
        <path d="M10 30H90 M50 5V55"/>
        <stroke stroke-width="10">
          <brush type="stretch" href="strip.png"/>
          <paint><solid color="#0000FFFF"/></paint>
        </stroke>
      </shape>
    </scene>"##,
    )
    .unwrap();
    let image = rasterized(&svg_output(&scene, &[]));
    let alpha = |x, y| image.pixel(x, y).unwrap().alpha();
    // The vertical piece has no ink down its center. There is only the
    // horizontal piece's bottom edge, ending exactly at y = 70.
    assert_eq!(alpha(100, 60), 0);
    assert_eq!(alpha(100, 68), 255);
    assert_eq!(image.pixel(100, 69).unwrap().blue(), 255);
    assert_eq!(alpha(100, 70), 0);
    // The two y samples interpolate to 35% and 45%. At a crossing the
    // same two levels vary over x, so the four maxima are 35,45,45,45%.
    assert_eq!(alpha(100, 64), 102);
    assert_eq!(alpha(104, 64), 109);
}

#[test]
fn scatter_combines_alpha_before_averaging_the_edge_subpixels() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    fs::copy(
        specimen("conformance/brush-strokes/tonal/assets/even.png"),
        dir.path().join("tip.png"),
    )
    .unwrap();
    // Original CC0 scene. Each pen lift starts a coincident half-tone
    // stamp, reaching from x=0.5 through 100.5. Exactly two of the four
    // samples in each edge pixel see both stamps. The other two see none.
    for (rule, center, edge) in [("", 192, 96), (r#"overlap="max""#, 128, 64)] {
        fs::write(
            &scene,
            format!(
                r##"<scene width="120" height="40">
          <shape><path d="M50.5 20h1 M50.5 20v1"/>
            <stroke stroke-width="20">
              <brush type="scatter" href="tip.png" spacing="10" {rule}/>
              <paint><solid color="#0000FFFF"/></paint>
            </stroke>
          </shape>
        </scene>"##
            ),
        )
        .unwrap();
        let image = rasterized(&svg_output(&scene, &[]));
        let alpha = |x| image.pixel(x, 20).unwrap().alpha();
        assert_eq!(alpha(0), edge);
        assert_eq!(alpha(1), center);
        assert_eq!(alpha(100), edge);
        assert_eq!(alpha(101), 0);
    }
}

#[test]
fn scatter_turns_a_tonal_tip_once_at_the_original_seam() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    fs::copy(
        specimen("conformance/brush-strokes/tonal/assets/steps.png"),
        dir.path().join("steps.png"),
    )
    .unwrap();
    // Original CC0 scene. The only slot on the 240-unit loop is at its
    // start. The first edge points down, so tones decrease with y. A
    // repeated visit to the seam would darken the three lighter tones.
    fs::write(
        &scene,
        r##"<scene width="128" height="128">
      <shape><path d="M64 64V124H124V64Z"/>
        <stroke stroke-width="20">
          <trim start="0.75" end="3.5"/>
          <brush type="scatter" href="steps.png" spacing="240" orient="auto"/>
          <paint><solid color="#0000FFFF"/></paint>
        </stroke>
      </shape>
    </scene>"##,
    )
    .unwrap();
    let image = rasterized(&svg_output(&scene, &[]));
    for (y, alpha) in [(24, 255), (48, 192), (72, 128), (96, 64)] {
        assert_eq!(image.pixel(64, y).unwrap().alpha(), alpha);
        assert_eq!(image.pixel(72, y).unwrap().alpha(), 0);
    }
}

#[test]
fn tonal_scatter_reports_copy_and_mask_limits_at_the_brush() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    fs::copy(
        specimen("conformance/brush-strokes/tonal/assets/full.png"),
        dir.path().join("tip.png"),
    )
    .unwrap();
    for (width, spacing, message) in [
        (10, "0.001", "too many copies"),
        (6000, "100", "too many pixels"),
        (100, "0.01", "too many samples"),
    ] {
        fs::write(
            &scene,
            format!(
                r##"<scene width="120" height="40">
          <shape><path d="M10 20H110"/>
            <stroke stroke-width="{width}">
              <brush type="scatter" href="tip.png" spacing="{spacing}"/>
              <paint><solid color="#0000FFFF"/></paint>
            </stroke>
          </shape>
        </scene>"##
            ),
        )
        .unwrap();
        let result = cli(&scene).output().unwrap();
        assert!(!result.status.success());
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            stderr.contains("<brush>") && stderr.contains(message),
            "{stderr}"
        );
    }
}

#[test]
fn oversized_tonal_brush_is_reported_before_subdivision_or_allocation() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    fs::copy(
        specimen("conformance/brush-strokes/tonal/assets/full.png"),
        dir.path().join("full.png"),
    )
    .unwrap();
    for (end, width, limit) in [
        ("1e12", "10", "too many points"),
        ("200", "1e12", "too many pixels"),
        ("6000", "6000", "too many pixels"),
    ] {
        fs::write(
            &scene,
            format!(
                r##"<scene width="200" height="100">
          <shape><line x1="20" y1="40" x2="{end}" y2="40"/>
            <stroke stroke-width="{width}">
              <brush type="stretch" href="full.png"/>
              <paint><solid color="#0000FFFF"/></paint>
            </stroke>
          </shape>
        </scene>"##
            ),
        )
        .unwrap();
        let result = cli(&scene).output().unwrap();
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success());
        assert!(
            stderr.contains("<brush>") && stderr.contains(limit),
            "{stderr}"
        );
    }
}

#[test]
fn inactive_brush_tracks_restore_omitted_values_but_empty_lists_are_errors() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    fs::copy(
        specimen("conformance/brush-strokes/slice/assets/ends.svg"),
        dir.path().join("ends.svg"),
    )
    .unwrap();
    fs::copy(
        specimen("conformance/brush-strokes/assets/box.svg"),
        dir.path().join("box.svg"),
    )
    .unwrap();
    let source = r##"<scene width="340" height="160" frame-rate="24">
      <shape><line x1="20" y1="30" x2="320" y2="30"/>
        <stroke stroke-width="40">
          <brush type="stretch" href="ends.svg">
            <animate attributeName="slice">
              <key frame="3" value="10" ease="hold"/><key frame="12" value="10"/>
            </animate>
          </brush>
          <paint><solid color="#FFFFFFFF"/></paint>
        </stroke>
      </shape>
      <shape><line x1="20" y1="80" x2="320" y2="80"/>
        <stroke stroke-width="40">
          <animate attributeName="stroke-profile-widths">
            <key frame="3" value="0.5" ease="hold"/><key frame="12" value="0.5"/>
          </animate>
          <brush type="stretch" href="box.svg"/>
          <paint><solid color="#FFFFFFFF"/></paint>
        </stroke>
      </shape>
      <shape><line x1="20" y1="130" x2="320" y2="130"/>
        <stroke stroke-width="40" stroke-profile-widths="0 1">
          <animate attributeName="stroke-profile-positions">
            <key frame="3" value="0 0.5" ease="hold"/><key frame="12" value="0 0.5"/>
          </animate>
          <brush type="stretch" href="box.svg"/>
          <paint><solid color="#FFFFFFFF"/></paint>
        </stroke>
      </shape>
    </scene>"##;
    fs::write(&scene, source).unwrap();
    // During the tracks the head shortens, the second stroke narrows and
    // the third reaches full width sooner. Sample out of order as well.
    for (frame, expected) in [
        ("12", [255, 255, 0]),
        ("3", [0, 0, 255]),
        ("0", [255, 255, 0]),
    ] {
        let image = rasterized(&svg_output(&scene, &["--frame", frame]));
        let alpha =
            [(45, 45), (170, 95), (170, 145)].map(|(x, y)| image.pixel(x, y).unwrap().alpha());
        assert_eq!(alpha, expected, "frame {frame}");
    }
    // Empty width or slice values are malformed declarations even if
    // dormant. A positions count mismatch exists only while sampled.
    for (value, owner) in [("10", "<key>"), ("0.5", "<key>"), ("0 0.5", "<stroke>")] {
        fs::write(
            &scene,
            source.replace(&format!(r#"value="{value}""#), r#"value="""#),
        )
        .unwrap();
        for frame in ["0", "3", "12"] {
            if owner == "<stroke>" && frame != "3" {
                svg_output(&scene, &["--frame", frame]);
                continue;
            }
            let output = cli(&scene).args(["--frame", frame]).output().unwrap();
            assert!(!output.status.success());
            assert!(String::from_utf8_lossy(&output.stderr).contains(owner));
        }
    }
}

#[test]
fn progressive_reveal_uses_the_held_type_and_ignores_host_metadata() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    fs::copy(
        specimen("conformance/brush-strokes/assets/taper.svg"),
        dir.path().join("taper.svg"),
    )
    .unwrap();
    let source = r##"<scene width="240" height="80" frame-rate="24">
      <shape><line x1="20" y1="40" x2="220" y2="40"/>
        <stroke stroke-width="40">
          <trim start="0" end="0.5"/>
          <brush type="stretch" href="taper.svg" trim-mode="progressive">
            <animate attributeName="type" fill="freeze">
              <key frame="0" value="stretch" ease="hold"/>
              <key frame="12" value="stretch-progressive"/>
            </animate>
          </brush>
          <paint><solid color="#FFFFFFFF"/></paint>
        </stroke>
      </shape>
    </scene>"##;
    fs::write(&scene, source).unwrap();
    // At x=110 the half-trimmed taper reaches 2 units from the line
    // when refit, and 11 units when revealed from the complete stroke.
    for (frame, expected) in [("12", 255), ("11", 0)] {
        let image = rasterized(&svg_output(&scene, &["--frame", frame]));
        assert_eq!(
            image.pixel(110, 46).unwrap().alpha(),
            expected,
            "frame {frame}"
        );
    }
}

#[test]
fn dormant_brush_values_still_require_valid_literals_and_keys() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    fs::copy(
        specimen("conformance/brush-strokes/assets/box.svg"),
        dir.path().join("box.svg"),
    )
    .unwrap();
    for (attrs, track, owner, name) in [
        (r#"type="progressive""#, "", "<brush>", "type"),
        (
            r#"type="stretch""#,
            r#"<animate attributeName="type"><key frame="3" value="stretch" ease="hold"/><key frame="10" value="progressive"/></animate>"#,
            "<key>",
            "brush.type",
        ),
        (
            r#"type="stretch""#,
            r#"<animate attributeName="type"><key frame="3" value="stretch" ease="linear"/><key frame="10" value="stretch-progressive"/></animate>"#,
            "<animate>",
            "discrete type requires hold easing",
        ),
        (
            r#"type="stretch""#,
            r#"<animate attributeName="trim-mode"><key frame="3" value="refit" ease="hold"/><key frame="10" value="progressive"/></animate>"#,
            "<animate>",
            "invalid animation target brush.trim-mode",
        ),
        (r#"type="stretch" spacing="0""#, "", "<brush>", "spacing"),
        (r#"type="stretch" phase="nan""#, "", "<brush>", "phase"),
        (
            r#"type="scatter" spacing="10" slice="-1""#,
            "",
            "<brush>",
            "slice",
        ),
        (
            r#"type="stretch""#,
            r#"<animate attributeName="spacing"><key frame="3" value="0" ease="linear"/><key frame="10" value="1"/></animate>"#,
            "<key>",
            "spacing",
        ),
    ] {
        fs::write(
            &scene,
            format!(
                r##"<scene width="300" height="200" frame-rate="24">
            <shape><line x1="20" x2="200" y1="70" y2="70"/>
            <stroke stroke-width="24"><brush {attrs} href="box.svg">{track}</brush>
            <paint><solid color="#000000FF"/></paint></stroke></shape></scene>"##
            ),
        )
        .unwrap();
        let output = cli(&scene).args(["--frame", "0"]).output().unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            !output.status.success() && stderr.contains(owner) && stderr.contains(name),
            "{stderr}"
        );
    }
}

#[test]
fn tiny_lap_roundoff_does_not_fill_the_brushed_seam() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    let source = fs::read_to_string(specimen("conformance/brush-strokes/loop/02-seam.nothing"))
        .unwrap()
        .replace("./assets/rise.svg", "rise.svg");
    fs::copy(
        specimen("conformance/brush-strokes/loop/assets/rise.svg"),
        dir.path().join("rise.svg"),
    )
    .unwrap();
    for (end, expected) in [
        ("1", 0),
        ("1.00000000005", 0),
        ("1.0000002", 255),
        ("1.1", 255),
    ] {
        fs::write(
            &scene,
            source.replace(r#"end="1.1""#, &format!(r#"end="{end}""#)),
        )
        .unwrap();
        let image = rasterized(&svg_output(&scene, &["--frame", "0"]));
        assert_eq!(image.pixel(46, 46).unwrap().alpha(), expected, "end={end}");
    }
}

#[test]
fn brushed_spans_allow_64_laps_and_report_larger_spans_at_the_trim() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    fs::copy(
        specimen("conformance/brush-strokes/assets/taper.svg"),
        dir.path().join("taper.svg"),
    )
    .unwrap();
    for (end, refused) in [("1", false), ("1.25", false), ("64", false), ("64.1", true)] {
        fs::write(
            &scene,
            format!(
                r##"<scene width="200" height="200" frame-rate="24">
  <shape translate-x="100" translate-y="100">
    <circle r="50"/>
    <stroke stroke-width="20">
      <trim start="0" end="{end}"/>
      <brush type="stretch" href="./taper.svg"/>
      <paint><solid color="#14120FFF"/></paint>
    </stroke>
  </shape>
</scene>
"##
            ),
        )
        .unwrap();
        let result = cli(&scene).output().unwrap();
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert_eq!(result.status.success(), !refused, "{stderr}");
        if refused {
            assert!(
                stderr.contains("<trim>") && stderr.contains("at most 64 laps"),
                "{stderr}"
            );
        }
    }
}

#[test]
fn a_brushed_stroke_too_large_for_the_preview_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let scene = dir.path().join("main.nothing");
    fs::copy(
        specimen("conformance/brush-strokes/assets/box.svg"),
        dir.path().join("box.svg"),
    )
    .unwrap();
    // A huge width and a huge length, each refused before the points are
    // made, and a length beyond the preview's precision.
    for (x2, width, report) in [
        ("220", "1e9", "too many points"),
        ("1e15", "20", "too many points"),
        ("1e300", "20", "exceeds preview precision"),
    ] {
        fs::write(
            &scene,
            format!(
                r##"<scene width="240" height="80">
  <shape>
    <line x1="20" y1="40" x2="{x2}" y2="40"/>
    <stroke stroke-width="{width}">
      <brush type="stretch" href="./box.svg"/>
      <paint><solid color="#14120FFF"/></paint>
    </stroke>
  </shape>
</scene>
"##
            ),
        )
        .unwrap();
        let result = cli(&scene).output().unwrap();
        assert!(!result.status.success(), "{x2} {width}");
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains("<brush>") && stderr.contains(report),
            "{stderr}"
        );
    }
}
