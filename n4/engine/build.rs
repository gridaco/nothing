#[path = "../adapters/ffmpeg/build.rs"]
mod ffmpeg;
#[path = "../adapters/webp/build.rs"]
mod webp;

use std::path::PathBuf;

fn main() {
    webp::compile();
    ffmpeg::compile();
    // Cargo links the adapter library transitively, but an rpath belongs to the final executable.
    println!("cargo:rustc-check-cfg=cfg(n4_openusd)");
    if let Some(libdir) = std::env::var_os("DEP_NOTHING_OPENUSD_LIBDIR") {
        println!(
            "cargo:rustc-link-arg=-Wl,-rpath,{}",
            PathBuf::from(libdir).display()
        );
        println!("cargo:rustc-cfg=n4_openusd");
    }
    if let Some(libdir) = std::env::var_os("DEP_CYCLES_RS_LIBDIR") {
        println!(
            "cargo:rustc-link-arg=-Wl,-rpath,{}",
            PathBuf::from(libdir).display()
        );
    }
}
