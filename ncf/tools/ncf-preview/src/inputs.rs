//! Protect inputs that the current sample might never read. A later frame
//! can activate another placement, or reuse an already decoded texture.
use crate::{is_scene_path, xml::UnqualifiedAttributes};
use roxmltree::Document;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Hash, PartialEq, Eq)]
enum FileKey {
    #[cfg(unix)]
    Inode(u64, u64),
    Path(PathBuf),
}

fn parent(path: &Path) -> &Path {
    path.parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
}

fn key(path: &Path) -> Option<FileKey> {
    #[cfg(unix)]
    if let Ok(meta) = path.metadata() {
        use std::os::unix::fs::MetadataExt;
        return Some(FileKey::Inode(meta.dev(), meta.ino()));
    }
    // A missing input may still be the name of a future output. Resolve
    // the enclosing directory even when the leaf doesn't exist yet.
    let resolved = path
        .canonicalize()
        .ok()
        .or_else(|| Some(parent(path).canonicalize().ok()?.join(path.file_name()?)))?;
    Some(FileKey::Path(resolved))
}

#[derive(Default)]
pub(super) struct Inputs(HashMap<FileKey, String>);

impl Inputs {
    pub(super) fn collect(source: &Path, fonts: &[String]) -> Result<Self, String> {
        let mut inputs = Self::default();
        for arg in fonts {
            let (_, path) = super::font_binding(arg)?;
            if let Some(id) = key(Path::new(path)) {
                inputs
                    .0
                    .insert(id, format!("output would overwrite font {path}"));
            }
        }
        let mut pending = vec![source.to_owned()];
        let mut seen = HashSet::new();
        while let Some(path) = pending.pop() {
            let Some(id) = key(&path) else { continue };
            inputs
                .0
                .entry(id)
                .or_insert_with(|| format!("output would overwrite source {}", path.display()));
            let dir = parent(&path);
            // The same symlinked scene can have different relative inputs.
            let Some(file) = path.file_name() else {
                continue;
            };
            if !seen.insert(
                dir.canonicalize()
                    .unwrap_or_else(|_| dir.to_owned())
                    .join(file),
            ) || !is_scene_path(&path)
                || !path.is_file()
            {
                continue;
            }
            // Let the renderer diagnose unreadable or invalid scenes only
            // if their placement becomes active.
            let Ok(xml) = fs::read_to_string(&path) else {
                continue;
            };
            let Ok(doc) = Document::parse(&xml) else {
                continue;
            };
            for node in doc
                .descendants()
                .filter(|n| n.is_element() && n.tag_name().namespace().is_none())
            {
                let Some(href) = node.unqualified_attribute("href") else {
                    continue;
                };
                if href.contains(':') || Path::new(href).is_absolute() {
                    continue;
                }
                let target = dir.join(href);
                let tag = node.tag_name().name();
                let kind = match tag {
                    "sequence" if is_scene_path(&target) => {
                        pending.push(target);
                        continue;
                    }
                    "sequence" => "media",
                    "brush" => "brush artwork",
                    "image" | "mesh" => match target.extension().and_then(|s| s.to_str()) {
                        Some(ext) if ext.eq_ignore_ascii_case("png") => "PNG",
                        Some(ext) if ext.eq_ignore_ascii_case("webp") => "WebP",
                        Some(ext) if ext.eq_ignore_ascii_case("svg") => "SVG",
                        _ => "image",
                    },
                    _ => continue,
                };
                if let Some(id) = key(&target) {
                    inputs.0.entry(id).or_insert_with(|| {
                        format!(
                            "{}: <{tag}>: output would overwrite {kind} {href:?}",
                            path.display()
                        )
                    });
                }
            }
        }
        Ok(inputs)
    }

    pub(super) fn check(&self, path: &Path) -> Result<(), String> {
        if let Some(id) = key(path)
            && let Some(error) = self.0.get(&id)
        {
            return Err(error.clone());
        }
        Ok(())
    }
}
