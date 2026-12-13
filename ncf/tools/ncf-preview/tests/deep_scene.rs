use roxmltree::Document;
use std::{fs, process::Command};

#[test]
fn deep_groups_preserve_transforms_opacity_and_the_enclosing_shape_host() {
    const DEPTH: usize = 8192;
    let scene = format!(
        r##"<scene width="64" height="64">
          <shape>
            <rect width="20" height="12" anchor-u="0" anchor-v="0"/>
            {}
              <shape u="0.5" v="0.5">
                <circle r="1"/>
                <fill><paint><solid color="#FF0000FF"/></paint></fill>
              </shape>
            {}
          </shape>
        </scene>"##,
        r#"<group translate-x="1" opacity="0.75">"#.repeat(DEPTH),
        "</group>".repeat(DEPTH),
    );
    let svg = preview(scene);
    let doc = Document::parse(&svg).unwrap();
    let leaf = doc
        .descendants()
        .find(|n| {
            n.attribute("transform")
                .is_some_and(|t| t.starts_with("translate(10 6)"))
        })
        .expect("the leaf is attached to the center of its enclosing rectangle");
    assert!(leaf.descendants().any(|n| n.has_tag_name("path")));
    let groups = leaf.ancestors().filter(|n| {
        n.attribute("opacity") == Some("0.75")
            && n.attribute("transform")
                .is_some_and(|t| t.starts_with("translate(1 0)"))
    });
    assert_eq!(groups.count(), DEPTH);
}

#[test]
fn deep_groups_preserve_multiply_over_an_opaque_background() {
    let raster = |depth| {
        let svg = preview(format!(
            r##"<scene width="4" height="2" background="#00FFFFFF">
              <group blend-mode="multiply">
                {}
                <group translate-x="1" opacity="0.5">
                  <shape>
                    <rect width="2" height="2" anchor-u="0" anchor-v="0"/>
                    <fill><paint><solid color="#FF0000FF"/></paint></fill>
                  </shape>
                </group>
                {}
              </group>
            </scene>"##,
            "<group>".repeat(depth),
            "</group>".repeat(depth),
        ));
        let doc = Document::parse(&svg).unwrap();
        doc.descendants()
            .find(|n| n.has_tag_name("image"))
            .unwrap()
            .attribute("href")
            .unwrap()
            .to_owned()
    };
    assert_eq!(raster(8192), raster(0));
}

#[test]
fn deep_painted_mask_sources_are_walked_before_their_owners_finish() {
    const DEPTH: usize = 4096;
    // Each group makes its mask a painted source. Leave the intermediate
    // shapes unfilled to avoid growing the SVG at each measurement.
    let scene = format!(
        r##"<scene width="8" height="8"><group>{}
        <shape><circle r="1"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
        {}</group></scene>"##,
        r#"<mask type="alpha"><shape><rect width="4" height="4"/><group/>"#.repeat(DEPTH),
        "</shape></mask>".repeat(DEPTH),
    );
    let svg = preview(scene);
    Document::parse(&svg).unwrap();
}

#[test]
fn painted_sequence_mask_uses_owner_time_after_rendering_shifted_content() {
    let animated = r##"<shape translate-x="0">
        <animate attributeName="translate-x" fill="freeze">
          <key frame="0" value="2" ease="linear"/><key frame="1" value="7"/>
        </animate>
        <circle r="1"/><fill><paint><solid color="#FFFFFFFF"/></paint></fill>
        <group/>
    </shape>"##;
    let scene = format!(
        r#"<scene width="12" height="12" frame-rate="1">
        <sequence begin="0s" dur="3s" source-start="1s">
          <mask type="alpha">{animated}</mask>
          {animated}
        </sequence>
        {animated}
    </scene>"#
    );
    let svg = run(scene, &["--frame", "0"]);
    let doc = Document::parse(&svg).unwrap();
    let translations: Vec<_> = doc
        .descendants()
        .filter_map(|n| n.attribute("transform"))
        .filter_map(|t| {
            t.strip_prefix("translate(")?
                .split_once(' ')
                .map(|(x, _)| x)
        })
        .filter(|&x| x != "0")
        .collect();
    assert_eq!(translations, ["2", "7", "2"]);
}

fn preview(scene: String) -> String {
    run(scene, &[])
}

fn run(scene: String, args: &[&str]) -> String {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("deep.nothing");
    fs::write(&input, scene).unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_ncf-preview"))
        .arg(input)
        .arg("--fonts-only")
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    String::from_utf8(output.stdout).unwrap()
}
