//! Run with release optimizations, --ignored and --nocapture.
//! NOTHING_MESH_TEXTURES lists parallel artwork directories in platform PATH syntax.
use super::*;
use std::{env, fs, hint::black_box, time::Instant};

#[test]
#[ignore = "requires matching local texture sets and an idle host"]
fn measure_mesh_decode() -> Result<()> {
    let folders = env::var_os("NOTHING_MESH_TEXTURES").context("set NOTHING_MESH_TEXTURES")?;
    let mut sets = Vec::new();
    let mut names = Vec::new();
    for dir in env::split_paths(&folders) {
        let mut files = Vec::new();
        for entry in fs::read_dir(&dir)? {
            let path = entry?.path();
            if let Some(encoding) = Format::for_path(&path) {
                files.push((path, encoding));
            }
        }
        files.sort_by(|a, b| a.0.cmp(&b.0));
        ensure!(!files.is_empty(), "no textures in {}", dir.display());
        let mut layers = Vec::new();
        let mut textures = Vec::new();
        for (path, encoding) in files {
            layers.push(path.file_stem().unwrap().to_owned());
            let bytes = fs::read(path)?;
            encoding.check(&bytes, bytes.len() as u64)?;
            textures.push((encoding, Data::new_with_owner(bytes)));
        }
        if names.is_empty() {
            names = layers;
        } else {
            ensure!(names == layers, "texture sets must have matching filenames");
        }
        sets.push((dir, textures));
    }
    ensure!(!sets.is_empty(), "no texture directories");
    // Warm every set once, then rotate which one starts each measured round.
    // Keep all layers alive through the endpoint. Timing excludes file IO,
    // cache lookups, freeing the decoded images, rendering and encoding.
    for round in 0..=30 {
        for i in 0..sets.len() {
            let (dir, textures) = &sets[(i + round) % sets.len()];
            let mut decoded = Vec::with_capacity(textures.len());
            let start = Instant::now();
            for (encoding, bytes) in textures {
                decoded.push(decode(*encoding, bytes.as_bytes())?);
            }
            let elapsed = start.elapsed();
            black_box(&decoded);
            if round > 0 {
                println!(
                    "mesh_decode\t{}\t{round}\t{}\t{:.6}",
                    dir.display(),
                    textures.len(),
                    elapsed.as_secs_f64() * 1000.
                );
            }
        }
    }
    Ok(())
}
