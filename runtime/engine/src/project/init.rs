use super::INDEX;
use anyhow::{Context, Result, bail};
use std::{
    fs,
    io::{ErrorKind, Write},
    path::Path,
};
use tempfile::NamedTempFile;

const STARTER_FILES: &[(&str, &[u8])] = &[
    (
        "README.md",
        include_bytes!("../../../templates/blank/README.md"),
    ),
    (
        "scenes/center.nothing",
        include_bytes!("../../../templates/blank/scenes/center.nothing"),
    ),
    (
        "scenes/studies.nothing",
        include_bytes!("../../../templates/blank/scenes/studies.nothing"),
    ),
    (
        "scenes/macro.nothing",
        include_bytes!("../../../templates/blank/scenes/macro.nothing"),
    ),
    (
        "scenes/main.nothing",
        include_bytes!("../../../templates/blank/scenes/main.nothing"),
    ),
    (
        "scenes/period.nothing",
        include_bytes!("../../../templates/blank/scenes/period.nothing"),
    ),
    (
        "assets/cue.wav",
        include_bytes!("../../../templates/blank/assets/cue.wav"),
    ),
    (
        "thumbnail.nothing",
        include_bytes!("../../../templates/blank/thumbnail.nothing"),
    ),
    (
        "AGENTS.md",
        include_bytes!("../../../templates/blank/AGENTS.md"),
    ),
    (
        "llms.txt",
        include_bytes!("../../../templates/blank/llms.txt"),
    ),
    (
        "alpha.txt",
        include_bytes!("../../../templates/blank/alpha.txt"),
    ),
    (
        ".agents/skills/nothing-film/SKILL.md",
        include_bytes!("../../../skills/nothing-film/SKILL.md"),
    ),
    (
        ".ignore",
        include_bytes!("../../../templates/blank/.ignore"),
    ),
    (
        ".gitignore",
        include_bytes!("../../../templates/blank/.gitignore"),
    ),
];

// Git keeps these directories through their template .gitkeep markers.
const STARTER_DIRECTORIES: &[&str] = include!(concat!(env!("OUT_DIR"), "/starter-directories.rs"));
const STARTER_INDEX: &[u8] = include_bytes!("../../../templates/blank/composition.timeline");

/// Materialize the bundled starter without replacing any existing files.
pub fn init_project(directory: &Path) -> Result<()> {
    let parent = directory.parent().unwrap_or_else(|| Path::new(""));
    fs::create_dir_all(parent).with_context(|| format!("create {}", parent.display()))?;
    let new_root = !directory.is_dir() && create_directory(directory)?;
    let result = write_starter(directory);
    if result.is_err() && new_root {
        let _ = fs::remove_dir(directory);
    }
    result
}

fn write_starter(directory: &Path) -> Result<()> {
    let index = directory.join(INDEX);
    match fs::symlink_metadata(&index) {
        Ok(_) => bail!("{} already exists", index.display()),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error).with_context(|| format!("check {}", index.display())),
    }

    let mut files = Vec::new();
    let mut directories = Vec::new();
    let result = (|| {
        // Claim the same root file in every invocation. Publish the index once
        // its sources and guidance are in place, so the viewer sees a complete film.
        let starter_files = STARTER_FILES
            .iter()
            .map(|&(name, bytes)| (name, Some(bytes)));
        let starter_directories = STARTER_DIRECTORIES.iter().map(|&name| (name, None));
        let index = std::iter::once((INDEX, Some(STARTER_INDEX)));
        for (name, bytes) in starter_files.chain(starter_directories).chain(index) {
            let relative = Path::new(name);
            let folder = if bytes.is_some() {
                relative.parent().expect("relative starter file")
            } else {
                relative
            };
            let mut parent = directory.to_path_buf();
            for component in folder.components() {
                parent.push(component);
                if create_directory(&parent)? {
                    directories.push(parent.clone());
                }
            }
            let Some(bytes) = bytes else { continue };
            let path = directory.join(relative);
            let mut pending = NamedTempFile::new_in(&parent)
                .with_context(|| format!("stage {}", path.display()))?;
            pending
                .write_all(bytes)
                .with_context(|| format!("write {}", path.display()))?;
            match pending.persist_noclobber(&path) {
                Ok(_) => {}
                // Keep the directory's existing search and Git rules.
                Err(error)
                    if matches!(name, ".ignore" | ".gitignore")
                        && error.error.kind() == ErrorKind::AlreadyExists
                        && fs::metadata(&path).is_ok_and(|metadata| metadata.is_file()) =>
                {
                    continue;
                }
                Err(error) => {
                    return Err(error.error)
                        .with_context(|| format!("create {} without overwriting", path.display()));
                }
            }
            files.push(path);
        }
        Ok(())
    })();
    if result.is_err() {
        for path in files.iter().rev() {
            let _ = fs::remove_file(path);
        }
        for path in directories.iter().rev() {
            let _ = fs::remove_dir(path);
        }
    }
    result
}

fn create_directory(path: &Path) -> Result<bool> {
    match fs::create_dir(path) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == ErrorKind::AlreadyExists => {
            let metadata =
                fs::symlink_metadata(path).with_context(|| format!("check {}", path.display()))?;
            if metadata.is_dir() {
                Ok(false)
            } else {
                bail!("{} is not a directory", path.display());
            }
        }
        Err(error) => Err(error).with_context(|| format!("create {}", path.display())),
    }
}
