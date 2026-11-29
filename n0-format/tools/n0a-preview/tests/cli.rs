use base64::{Engine, engine::general_purpose::STANDARD};
use kurbo::{BezPath, PathEl};
use roxmltree::Document;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const SVG_NS: &str = "http://www.w3.org/2000/svg";

fn cli(input: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_n0a-preview"));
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
fn closed_trim_keeps_a_crossed_seam_in_one_subpath_and_paints_full_laps_once() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("trim.n0a");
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
    let file = dir.path().join("trim.n0a");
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
fn an_open_trim_diagnoses_unbounded_base_values_and_future_keys() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("trim.n0a");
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
        write_trim_scene(&file, open, trim);
        let result = cli(&file).args(["--frame", "0"]).output().unwrap();
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(!result.status.success(), "{trim}");
        assert!(result.stdout.is_empty());
        assert!(stderr.contains(owner), "{stderr}");
    }
}

#[test]
fn rectangle_writes_standalone_svg() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("output.svg");
    let output = cli(&specimen("conformance/rectangle.n0a"))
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

#[test]
fn mask_declaration_can_move_past_its_content() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("mask.n0a");
    let mask = r#"<mask type="geometry"><shape><circle cx="10" cy="10" r="8"/></shape></mask>"#;
    let shape = r##"<shape><rect x="0" y="0" width="20" height="20"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>"##;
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
            .any(|n| n.has_tag_name((SVG_NS, "clipPath")))
    );
}

#[test]
fn card_frame_matches_exact_time_and_resolves_source_files() {
    let card = specimen("examples/composition-card.n0a");
    let svg = svg_output(&card, &["--frame", "24"]);
    assert_eq!(svg, svg_output(&card, &["--time", "1s"]));
    assert_ne!(svg, svg_output(&card, &["--frame", "12"]));
    assert!(!svg.contains("card-picture.n0a"));
    let doc = Document::parse(&svg).unwrap();
    assert_eq!(doc.root_element().attribute("viewBox"), Some("0 0 320 200"));
}

#[test]
fn error_locates_bad_owner_and_preserves_requested_output() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("unknown.n0a");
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
    assert!(stderr.contains("unknown.n0a:2:3"), "{stderr}");
    assert!(stderr.contains("<crop>"), "{stderr}");
    assert_eq!(fs::read(&output).unwrap(), b"previous review");
}

#[test]
fn cyclic_placement_reports_referencing_owner() {
    let dir = tempfile::tempdir().unwrap();
    let a = dir.path().join("a.n0a");
    let b = dir.path().join("b.n0a");
    let scene = |href| {
        format!(
            r#"<scene width="4" height="4" frame-rate="24">
    <sequence href="{href}" begin="0s" dur="2s" source-start="0s"/>
</scene>"#
        )
    };
    fs::write(&a, scene("./b.n0a")).unwrap();
    fs::write(&b, scene("./a.n0a")).unwrap();
    let failure = cli(&a).args(["--time", "1/2s"]).output().unwrap();
    assert!(!failure.status.success());
    let stderr = String::from_utf8(failure.stderr).unwrap();
    assert!(
        stderr.contains("b.n0a:2:5") && stderr.contains("<sequence>"),
        "{stderr}"
    );
    assert!(stderr.contains("cyclic"), "{stderr}");
    assert!(failure.stdout.is_empty());
}

#[test]
fn inactive_placement_can_be_sampled_without_its_picture_or_mask() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("shot.n0a");
    fs::write(
        &path,
        r#"<scene width="8" height="8" frame-rate="24">
      <sequence href="footage.mp4" begin="2s" dur="1s" source-start="0s">
        <mask type="alpha"><shape><rect x="0" y="0" width="8" height="8"/>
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
  <shape><rect x="8" y="4" width="38" height="32"/>
    <fill><paint><image href="plate.png" preserveAspectRatio="xMidYMid slice"/></paint></fill>
  </shape></scene>"#;

#[test]
fn embeds_the_png_relative_to_its_declaring_scene() {
    let dir = tempfile::tempdir().unwrap();
    let scenes = dir.path().join("scenes");
    fs::create_dir(&scenes).unwrap();
    let bytes = fs::read(specimen("../fixtures/images/checker.png")).unwrap();
    fs::write(scenes.join("plate.png"), &bytes).unwrap();
    fs::write(scenes.join("picture.n0a"), PNG_SCENE).unwrap();
    let shot = dir.path().join("main.n0a");
    fs::write(
        &shot,
        r#"<scene width="64" height="48" frame-rate="30">
          <sequence href="scenes/picture.n0a" begin="0s" dur="1s" source-start="0s"/>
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
    assert_eq!(image.attribute("width"), Some("38"));
}

#[test]
fn image_errors_identify_the_paint_and_preserve_files() {
    let dir = tempfile::tempdir().unwrap();
    let shot = dir.path().join("main.n0a");
    let plate = dir.path().join("plate.png");
    let output = dir.path().join("output.svg");
    fs::write(&shot, PNG_SCENE).unwrap();
    fs::write(&output, "previous review").unwrap();
    let failure = |destination: &Path| {
        let result = cli(&shot).arg("-o").arg(destination).output().unwrap();
        assert!(!result.status.success());
        let stderr = String::from_utf8(result.stderr).unwrap();
        assert!(
            stderr.contains("main.n0a:3:") && stderr.contains("<image>"),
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
