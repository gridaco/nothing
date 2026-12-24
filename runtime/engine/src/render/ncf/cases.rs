//! Runs the cases that every reader of the format shares. Beside a scene lies a
//! list of what shows in it, and of what is wrong after an edit.
use super::{Scene, testing::*};
use crate::{
    graphics::{Raster, SampleTime},
    project::FrameRate,
};
use anyhow::{Context, Error, Result, bail, ensure};
use nothing_format::ncf::NcfDocument;
use std::{collections::BTreeMap, fs, path::Path, sync::Arc};

/// What the lines of a folder mean.
pub(super) struct Rules {
    /// Whether an error is the one that a line asks for. It gets the scene's
    /// path and text, the error, and what stands after `diag`.
    pub(super) refuses: fn(&Path, &str, &str, &str) -> bool,
    /// Whether a point looks as a line asks for. That is `ink` or `clear`, the
    /// point and maybe a color. If not, this says what is there.
    pub(super) shows: fn(&Raster, &str, [f64; 2], Option<[u8; 4]>) -> Result<(), String>,
}

/// Run every line of the cases in a folder of the shared corpus, and count
/// them. Scenes can reach into all of `corpus`.
pub(super) fn run(corpus: &str, folder: &str, rules: &Rules) -> Result<usize> {
    let shared = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf/conformance");
    // An edited scene still lies beside its files.
    let scratch = tempfile::tempdir()?;
    copy(&shared.join(corpus), scratch.path())?;
    let folder = scratch.path().join(folder);
    let mut lists: Vec<_> = fs::read_dir(&folder)?
        .map(|entry| Ok(entry?.path()))
        .collect::<Result<_>>()?;
    lists.retain(|path| path.extension().is_some_and(|it| it == "expect"));
    lists.sort();
    ensure!(!lists.is_empty(), "no cases in {}", folder.display());
    let mut count = 0;
    for list in lists {
        let scene = list.with_extension("nothing");
        let [original, lines] = [&scene, &list].map(fs::read_to_string);
        let (original, lines) = (original?, lines?);
        let name = || list.display().to_string();
        for (source, wanted) in variants(&original, &lines).with_context(name)? {
            fs::write(&scene, &source)?;
            count += check(&scene, &source, &wanted, rules).with_context(name)?;
        }
    }
    Ok(count)
}

fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// What each frame has to show. A line without a frame is about all of them.
type Wanted<'a> = BTreeMap<u32, Vec<&'a str>>;

/// The scene as it is written, and once for each edit in the list.
fn variants<'a>(original: &str, list: &'a str) -> Result<Vec<(String, Wanted<'a>)>> {
    let mut variants = vec![(original.to_owned(), Wanted::new())];
    for line in list.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(edit) = line.strip_prefix("edit: ") {
            let (old, new) = edit.split_once(" -> ").context("edit: old -> new")?;
            ensure!(original.matches(old).count() == 1, "{line}");
            variants.push((original.replacen(old, new, 1), Wanted::new()));
            continue;
        }
        let (frame, wanted) = match line.strip_prefix("frame ") {
            Some(rest) => {
                let (frame, wanted) = rest.split_once(": ").with_context(|| line.to_owned())?;
                (frame.parse()?, wanted)
            }
            None => (0, line),
        };
        let (_, frames) = variants.last_mut().expect("the scene as it is written");
        frames.entry(frame).or_default().push(wanted);
    }
    Ok(variants)
}

fn check(path: &Path, source: &str, wanted: &Wanted<'_>, rules: &Rules) -> Result<usize> {
    let scene = NcfDocument::open(path).and_then(|document| {
        Scene::prepare(
            Arc::new(document),
            Arc::default(),
            &mut |path| NcfDocument::open(path).map(Arc::new),
            &mut |_| {},
        )
    });
    for (&frame, wanted) in wanted {
        let painted = scene.as_ref().map_err(|error| format!("{error:#}"));
        let painted = painted.and_then(|scene| {
            let size = scene.file.viewport.expect("cases have a size");
            let size = size.map(|side| side.ceil() as u32);
            let time = SampleTime::at(frame, None, 0);
            let kept = Kept::default();
            let painted = scene.paint_frame(size, time, FrameRate(24, 1), true, &kept, None);
            painted.map_err(|error| format!("{error:#}"))
        });
        let refusals: Vec<_> = wanted
            .iter()
            .filter_map(|line| line.strip_prefix("diag "))
            .collect();
        ensure!(
            refusals.is_empty() || refusals.len() == wanted.len(),
            "frame {frame}: a refused sample has no picture to look at"
        );
        match painted {
            Err(error) => {
                ensure!(!refusals.is_empty(), "frame {frame}: {error}");
                for want in refusals {
                    ensure!(
                        (rules.refuses)(path, source, &error, want),
                        "frame {frame}: diag {want}; got {error}"
                    );
                }
            }
            Ok(raster) => {
                ensure!(
                    refusals.is_empty(),
                    "frame {frame}: not refused: {wanted:?}"
                );
                for line in wanted {
                    look(&raster, line, rules).with_context(|| format!("frame {frame}: {line}"))?;
                }
            }
        }
    }
    Ok(wanted.values().map(Vec::len).sum())
}

fn look(raster: &Raster, line: &str, rules: &Rules) -> Result<()> {
    let fields: Vec<_> = line.split_whitespace().collect();
    let (word, x, y, color) = match fields[..] {
        [word @ ("ink" | "clear"), x, y] => (word, x, y, None),
        [word @ "ink", x, y, color] => (word, x, y, Some(color)),
        _ => bail!("unknown expectation"),
    };
    let color = color.map(|color| -> Result<_> {
        let digits = color.strip_prefix('#').context("a color")?;
        let value = u32::from_str_radix(digits, 16)?;
        Ok(match digits.len() {
            6 => (value << 8 | 0xff).to_be_bytes(),
            8 => value.to_be_bytes(),
            _ => bail!("a color"),
        })
    });
    let there = (rules.shows)(raster, word, [x.parse()?, y.parse()?], color.transpose()?);
    there.map_err(|there| Error::msg(format!("got {there}")))
}
