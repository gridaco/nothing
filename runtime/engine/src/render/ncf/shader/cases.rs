//! Shaders in whole scenes: the cases that every reader shares.
use super::super::{cases, testing::*};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    path::{MAIN_SEPARATOR_STR, Path},
};

/// Whether an error names a place in the scene and then holds all that a line
/// asks for, in this order. `…` stands between two parts.
fn refuses(path: &Path, _: &str, error: &str, want: &str) -> bool {
    let Some((place, parts)) = want.split_once(' ') else {
        return false;
    };
    let place = format!("{}:{place} <", path.display());
    let Some((_, rest)) = error.split_once(&place) else {
        return false;
    };
    // The lists name a file as a link does.
    let rest = rest.replace(MAIN_SEPARATOR_STR, "/");
    let mut rest = &*rest;
    parts.split('…').all(|part| {
        let found = rest.split_once(part);
        rest = found.map_or("", |(_, after)| after);
        found.is_some()
    })
}

/// How the four pixels around a corner look. The scenes stand on white.
fn shows(
    raster: &Raster,
    word: &str,
    [x, y]: [f64; 2],
    color: Option<[u8; 4]>,
) -> Result<(), String> {
    let wanted = match (word, color) {
        ("clear", None) => [255; 4],
        ("ink", Some(color)) => color,
        _ => return Err("nothing to compare it with".to_owned()),
    };
    let [x, y] = [x, y].map(|at| at as usize);
    let around = [[x - 1, y - 1], [x, y - 1], [x - 1, y], [x, y]];
    let around = around.map(|[x, y]| pixel(raster, x, y));
    let is_far = |there: &[u8; 4]| (0..4).any(|part| there[part].abs_diff(wanted[part]) > 2);
    if around.iter().any(is_far) {
        return Err(format!("{around:?}"));
    }
    Ok(())
}

#[test]
fn shaders_meet_the_shared_cases() -> Result<()> {
    let checked = cases::run("shaders", "", &cases::Rules { refuses, shows })?;
    ensure!(checked == 329, "{checked} expectations ran, not 329");
    Ok(())
}

/// The page beside the examples has a table for each scene. Its first line names
/// the scene and some frames, and each other one a pixel and how that looks then.
#[test]
fn the_examples_look_as_their_page_says() -> Result<()> {
    let folder = "examples/shaders";
    let format = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../ncf");
    let page = fs::read_to_string(format.join(folder).join("README.md"))?;
    let mut frames = Vec::new();
    let mut checked = 0;
    for row in page.lines().filter_map(|line| line.strip_prefix("| ")) {
        let mut cells = row.trim_end_matches(" |").split(" | ");
        let first = cells.next().unwrap_or_default();
        let brackets = first.rsplit_once('(');
        let Some(within) = brackets.and_then(|(_, rest)| rest.strip_suffix(')')) else {
            continue;
        };
        if within.ends_with(".nothing") {
            let scene = fixture(&format!("{folder}/{within}"), &[])?;
            let paint = |cell: &str| {
                let frame = cell.strip_prefix("Frame ").context("a frame")?;
                scene.paint_own_size(frame.parse()?)
            };
            frames = cells.map(paint).collect::<Result<_>>()?;
        } else if let Some((x, y)) = within.split_once(", ") {
            for (frame, sample) in frames.iter().zip(cells) {
                let digits = sample.strip_prefix('#').context("a color")?;
                let wanted = (u32::from_str_radix(digits, 16)? << 8 | 0xff).to_be_bytes();
                let there = pixel(frame, x.parse()?, y.parse()?);
                let is_near = (0..4).all(|part| there[part].abs_diff(wanted[part]) <= 2);
                ensure!(is_near, "{first}: got {there:?}, not {sample}");
                checked += 1;
            }
        }
    }
    ensure!(checked == 40, "{checked} samples, not 40");
    Ok(())
}
