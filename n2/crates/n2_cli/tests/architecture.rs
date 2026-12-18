//! Dependency-direction lock for the thin `n2` command host.
//!
//! The host may perform file I/O and use a backend. It must not regain source
//! semantics from the legacy engine or couple Web rendering to the n2 authored
//! model. The n2 path is the SVG engine of record
//! (docs/wg/consolidation/svg-engine-of-record.md), so there is one
//! render route: websem lowers Web sources to the shared frame and the n2
//! engine paints it — the retired mature route must not return silently.

use std::fs;
use std::path::Path;

const FORBIDDEN_SOURCE_PATHS: &[&str] = &[
    "grida::",
    "grida_generated",
    "import::svg",
    "node::schema",
    "SceneGraph",
    "n2_model::",
];

#[test]
fn host_touches_no_legacy_or_authored_model_path() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut checked = 0;
    walk(&src, &mut checked);
    assert!(checked >= 1, "expected to check at least one source file");
}

#[test]
fn manifest_keeps_the_one_engine_of_record() {
    let manifest = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"));
    assert!(
        manifest.contains("publish = false"),
        "the CLI is not published as a crate"
    );
    assert!(
        manifest.contains("[[bin]]\nname = \"n2\"") && manifest.matches("[[bin]]").count() == 1,
        "the package must declare n2 as its sole binary target"
    );
    assert!(
        manifest.contains("websem = { path = \"../websem\" }")
            && manifest.contains("n2 = { path = \"../n2\" }"),
        "the one render route enters through websem then n2"
    );
    for forbidden in [
        "path = \"../htmlcss\"",
        "path = \"../grida\"",
        "path = \"../n2-model\"",
    ] {
        assert!(
            !manifest.contains(forbidden),
            "the retired mature route, legacy engine, and authored n2 model \
             must not re-enter the product host: {forbidden}"
        );
    }
}

#[test]
fn producers_and_cores_do_not_depend_back_on_the_host() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for relative in [
        "htmlcss/Cargo.toml",
        "websem/Cargo.toml",
        "rframe/Cargo.toml",
        "n2/Cargo.toml",
    ] {
        let manifest_path = root.join(relative);
        let manifest = fs::read_to_string(&manifest_path)
            .unwrap_or_else(|error| panic!("read {}: {error}", manifest_path.display()));
        let has_host_dependency = manifest
            .lines()
            .map(str::trim)
            .any(|line| line.starts_with("n2_cli =") || line.contains("path = \"../n2_cli\""));
        assert!(
            !has_host_dependency,
            "{relative} depends back on the product host"
        );
    }
}

fn walk(dir: &Path, checked: &mut usize) {
    for entry in fs::read_dir(dir).expect("read dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            walk(&path, checked);
            continue;
        }
        if path.extension().and_then(|extension| extension.to_str()) != Some("rs") {
            continue;
        }
        let name = path.file_name().unwrap().to_str().unwrap();
        let content = fs::read_to_string(&path).expect("read source");
        for needle in FORBIDDEN_SOURCE_PATHS {
            assert!(
                !content.contains(needle),
                "{name} references {needle:?}; n2_cli must stay a thin host"
            );
        }
        *checked += 1;
    }
}
