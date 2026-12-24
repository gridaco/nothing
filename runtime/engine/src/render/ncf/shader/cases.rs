//! Shaders in whole scenes: the cases that every reader shares.
use super::super::{cases, testing::*};
use crate::graphics::Raster;
use anyhow::{Result, ensure};
use std::path::Path;

/// Whether an error names a place in the scene and then holds all that a line
/// asks for, in this order. `…` stands between two parts.
fn refuses(path: &Path, _: &str, error: &str, want: &str) -> bool {
    let Some((place, parts)) = want.split_once(' ') else {
        return false;
    };
    let place = format!("{}:{place} <", path.display());
    let Some((_, mut rest)) = error.split_once(&place) else {
        return false;
    };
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
    ensure!(checked == 215, "{checked} expectations ran, not 215");
    Ok(())
}
