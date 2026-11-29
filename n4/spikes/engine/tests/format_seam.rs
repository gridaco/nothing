//! The format of artwork is known in one place.
//!
//! The editor speaks of layers, properties, values and edits. How a file
//! spells them belongs to the module that reads and writes the file, so a
//! change of format is a change to that module. These checks read the source
//! and fail when a spelling turns up anywhere else.
// TODO(format): Hold the index to the same rule. The editor still writes rows
// and the header of an index as text, and names the extension of an artwork
// file, in the code that brings media in.

use n4_engine::model::TABLE;
use std::{fs, path::Path};

fn sources(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

fn source_files(under: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    sources(&root.join(under), &mut found);
    found.sort();
    found
        .into_iter()
        .map(|path| {
            let name = path
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            (name, fs::read_to_string(&path).unwrap())
        })
        .collect()
}

#[test]
fn only_the_format_module_parses_artwork() {
    // An SVG is a picture the painter draws, and is no part of the film's format.
    let allowed = ["project/xml.rs", "project/xml/", "render/svg.rs"];
    let parsing: Vec<String> = source_files("")
        .into_iter()
        .filter(|(_, text)| text.contains("roxmltree"))
        .map(|(name, _)| name)
        .filter(|name| !allowed.iter().any(|place| name.starts_with(place)))
        .collect();
    assert_eq!(parsing, Vec::<String>::new());
}

#[test]
fn the_editor_spells_no_property_and_no_element() {
    let mut spellings: Vec<String> = TABLE
        .iter()
        .map(|property| format!("\"{}\"", property.name))
        .collect();
    spellings.extend(["<sequence", "attributeName", "</"].map(String::from));
    let mut found = Vec::new();
    for (name, text) in source_files("editor") {
        // A test may write a film as text.
        let code = text.split("#[cfg(test)]").next().unwrap();
        for (number, line) in code.lines().enumerate() {
            if line.trim_start().starts_with("//") {
                continue;
            }
            for spelling in &spellings {
                if line.contains(spelling.as_str()) {
                    found.push(format!("{name}:{}: {spelling}", number + 1));
                }
            }
        }
    }
    assert_eq!(found, Vec::<String>::new());
}
