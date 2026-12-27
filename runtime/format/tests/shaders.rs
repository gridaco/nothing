//! The shared shader cases, as far as a reader of documents goes. It refuses
//! what needs no shader file, and it accepts the scenes that link one.
use nothing_format::ncf::NcfDocument;
use std::{fs, path::Path};

/// The scene after an edit, and the refusal that its lines expect.
struct Variant {
    source: String,
    refusal: Option<(String, String)>,
}

fn variants(original: &str, expect: &str) -> Vec<Variant> {
    let mut variants = vec![Variant {
        source: original.into(),
        refusal: None,
    }];
    for line in expect.lines() {
        if let Some(edit) = line.strip_prefix("edit: ") {
            let (old, new) = edit.split_once(" -> ").unwrap();
            assert_eq!(original.matches(old).count(), 1, "{edit}");
            variants.push(Variant {
                source: original.replace(old, new),
                refusal: None,
            });
        } else if let Some(refusal) = line.strip_prefix("diag ") {
            let (spot, words) = refusal.split_once(' ').unwrap();
            variants.last_mut().unwrap().refusal = Some((spot.into(), words.into()));
        }
    }
    variants
}

/// Whether `parts`, joined by `…`, stand in `text` in this order.
fn holds(mut text: &str, parts: &str) -> bool {
    parts.split('…').all(|part| {
        let found = text.find(part);
        text = &text[found.map_or(0, |at| at + part.len())..];
        found.is_some()
    })
}

#[test]
fn the_shared_cases_are_refused_and_accepted_as_written() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/shaders");
    let (mut refused, mut accepted) = (0, 0);
    for entry in fs::read_dir(&folder).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|suffix| suffix != "nothing") {
            continue;
        }
        let original = fs::read_to_string(&path).unwrap();
        let expect = fs::read_to_string(path.with_extension("expect")).unwrap();
        for Variant { source, refusal } in variants(&original, &expect) {
            let read = NcfDocument::parse(&path, source.clone()).and_then(|doc| doc.validate());
            let Some((spot, words)) = refusal else {
                read.unwrap_or_else(|error| panic!("{error:#}\n{source}"));
                accepted += 1;
                continue;
            };
            let error = format!("{:#}", read.expect_err(&words));
            let place = format!("{}:{spot} <", path.display());
            assert!(
                error.starts_with(&place) && holds(&error, &words),
                "expected {words:?} at {place}, got {error}"
            );
            refused += 1;
        }
    }
    assert!(refused > 30 && accepted > 20, "{refused} {accepted}");
}

#[test]
fn placed_scenes_of_the_cases_are_whole() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance/shaders/placed");
    for entry in fs::read_dir(folder).unwrap() {
        let doc = NcfDocument::open(&entry.unwrap().path()).unwrap();
        doc.validate().unwrap();
    }
}
