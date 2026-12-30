#[path = "../adapters/ffmpeg/build.rs"]
mod ffmpeg;
#[path = "../adapters/webp/build.rs"]
mod webp;

use std::{
    fs, io,
    path::{MAIN_SEPARATOR, Path, PathBuf},
};

fn main() -> io::Result<()> {
    println!("cargo:rustc-check-cfg=cfg(nothing_n3)");
    if std::env::var_os("CARGO_FEATURE_N3").is_some()
        && std::env::var("TARGET").as_deref() == Ok("aarch64-apple-darwin")
    {
        println!("cargo:rustc-cfg=nothing_n3");
    }
    write_starter_directories()?;
    webp::compile();
    ffmpeg::compile();
    // Cargo links the adapter library transitively, but an rpath belongs to the final executable.
    println!("cargo:rustc-check-cfg=cfg(nothing_openusd)");
    if let Some(libdir) = std::env::var_os("DEP_NOTHING_OPENUSD_LIBDIR") {
        println!(
            "cargo:rustc-link-arg=-Wl,-rpath,{}",
            PathBuf::from(libdir).display()
        );
        println!("cargo:rustc-cfg=nothing_openusd");
    }
    if let Some(libdir) = std::env::var_os("DEP_CYCLES_RS_LIBDIR") {
        println!(
            "cargo:rustc-link-arg=-Wl,-rpath,{}",
            PathBuf::from(libdir).display()
        );
    }
    Ok(())
}

fn write_starter_directories() -> io::Result<()> {
    let template = Path::new("../templates/blank");
    println!("cargo:rerun-if-changed={}", template.display());
    let mut pending = vec![template.to_path_buf()];
    let mut directories = Vec::new();
    while let Some(folder) = pending.pop() {
        for entry in fs::read_dir(&folder)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(entry.path());
            } else if kind.is_file() && entry.file_name() == ".gitkeep" {
                let relative = folder
                    .strip_prefix(template)
                    .expect("folder under template");
                let name = relative.to_str().ok_or_else(|| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "starter directory name must be UTF-8",
                    )
                })?;
                directories.push(name.replace(MAIN_SEPARATOR, "/"));
            }
        }
    }
    directories.sort_unstable();
    let output = PathBuf::from(std::env::var_os("OUT_DIR").expect("Cargo build output directory"));
    fs::write(
        output.join("starter-directories.rs"),
        format!("&{directories:?}\n"),
    )
}
