//! Whole films, each in a folder of its own: through the engine, the preview,
//! small pictures and exports.
mod edits;
mod proxy;
mod sound;
mod stacking;

use crate::Project;
use anyhow::{Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
};

/// The folder goes when this does.
struct Film(tempfile::TempDir);

impl Film {
    fn new(index: &str) -> Result<Self> {
        let film = Self(tempfile::tempdir()?);
        film.write("composition.timeline", index)?;
        Ok(film)
    }

    /// 60 frames in two shots of the same movie, whose pictures carry their
    /// number as seven bars. These rows begin during the first one.
    fn numbered(rows: &str) -> Result<Self> {
        let film = Self::new(&format!(
            "composition fps 30/1 size 641x360
[0,30) V1 numbered.mkv in 10
{rows}[30,60) V1 numbered.mkv in 3
"
        ))?;
        film.copy("video/numbered.generated.mkv", "numbered.mkv")?;
        Ok(film)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    /// Put a file into the folder, or change the one that is there.
    fn write(&self, name: &str, text: &str) -> Result<()> {
        fs::write(self.path(name), text).with_context(|| format!("write {name}"))
    }

    /// Put a file of the fixtures into the folder.
    fn copy(&self, fixture: &str, name: &str) -> Result<()> {
        fs::copy(fixtures().join(fixture), self.path(name))
            .with_context(|| format!("copy {fixture}"))?;
        Ok(())
    }

    /// The film as its folder has it now.
    fn load(&self) -> Result<Project> {
        Project::load(self.0.path())
    }
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures")
}

/// The number that a picture of `numbered.mkv` carries: seven bars in this
/// row, from this column on, each so many pixels after the one before.
fn number(picture: &[u8], width: usize, [x, y]: [usize; 2], step: usize) -> u32 {
    (0..7)
        .map(|bit| u32::from(picture[(y * width + x + bit * step) * 4] > 128) << bit)
        .sum()
}
