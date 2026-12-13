//! A build that also supports draft motion must retain the stable reader.
use n4_format::ncf::NcfDocument;
use std::path::Path;

fn case(name: &str) -> NcfDocument {
    NcfDocument::open(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../ncf/conformance")
            .join(name),
    )
    .unwrap()
}

#[test]
fn the_stable_reader_refuses_each_draft_chapter() {
    for name in [
        "shape-keys/01-weights.nothing",
        "skinning/01-bend.nothing",
        "correctives/01-angle.nothing",
        "poses/01-fade.nothing",
        "physics/01-step.nothing",
        "parameters/01-host.nothing",
        "clips/01-across-warps.nothing",
        "ik/01-reach.nothing",
        "springs/01-step.nothing",
        "draw-order/01-sandwich.nothing",
        "painted-meshes/01-triangles.nothing",
    ] {
        let doc = case(name);
        let error = doc.validate().expect_err(name);
        assert!(error.to_string().contains(name), "{error:#}");
        #[cfg(feature = "rig-drafts")]
        assert!(n4_format::ncf::rig::validate(&doc).unwrap());
    }
    case("rectangle.nothing").validate().unwrap();
}

#[test]
fn only_the_opted_in_reader_uses_unqualified_order() {
    for (attr, _rig) in [("order='1'", true), ("host:order='1' host:id='tag'", false)] {
        let src = format!("<scene xmlns:host='urn:host'><group {attr}/></scene>");
        let doc = NcfDocument::parse("host.nothing", src.clone()).unwrap();
        doc.validate().unwrap();
        assert_eq!(doc.source(), src);
        #[cfg(feature = "rig-drafts")]
        if _rig {
            // An open group cannot carry draw order.
            assert!(n4_format::ncf::rig::validate(&doc).is_err());
        } else {
            assert!(!n4_format::ncf::rig::validate(&doc).unwrap());
        }
    }
}
