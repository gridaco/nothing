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
        "main.xml",
        include_bytes!("../../../templates/blank/main.xml"),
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
        ".agents/skills/n4-film/SKILL.md",
        include_bytes!("../../../skills/n4-film/SKILL.md"),
    ),
    (
        INDEX,
        include_bytes!("../../../templates/blank/composition.timeline"),
    ),
];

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
    let legacy = directory.join(super::LEGACY_INDEX);
    match fs::symlink_metadata(&legacy) {
        Ok(_) => bail!(
            "{} is an existing development film; run python3 format/migrations/rename-timelines.py FILM_FOLDER",
            legacy.display()
        ),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error).with_context(|| format!("check {}", legacy.display())),
    }
    let index = directory.join(INDEX);
    match fs::symlink_metadata(&index) {
        Ok(_) => bail!("{} already exists", index.display()),
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error).with_context(|| format!("check {}", index.display())),
    }

    let mut files = Vec::new();
    let mut directories = Vec::new();
    let result = (|| {
        // Claim the same first file in every invocation. Publish the index once its
        // sequence and the guidance are in place, so the viewer sees a complete film.
        for &(name, bytes) in STARTER_FILES {
            let relative = Path::new(name);
            let mut parent = directory.to_path_buf();
            for component in relative
                .parent()
                .expect("relative starter file")
                .components()
            {
                parent.push(component);
                if create_directory(&parent)? {
                    directories.push(parent.clone());
                }
            }
            let path = directory.join(relative);
            let mut pending = NamedTempFile::new_in(&parent)
                .with_context(|| format!("stage {}", path.display()))?;
            pending
                .write_all(bytes)
                .with_context(|| format!("write {}", path.display()))?;
            pending
                .persist_noclobber(&path)
                .map_err(|error| error.error)
                .with_context(|| format!("create {} without overwriting", path.display()))?;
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
