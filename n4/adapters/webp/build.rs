use std::path::PathBuf;

pub(super) fn compile() {
    println!("cargo:rerun-if-changed=../adapters/webp/webp_animation.c");
    println!("cargo:rerun-if-env-changed=WEBP_DIR");
    let prefix = std::env::var_os("WEBP_DIR").map(PathBuf::from).or_else(|| {
        ["/opt/homebrew/opt/webp", "/usr/local/opt/webp"]
            .into_iter()
            .map(PathBuf::from)
            .find(|p| p.join("include/webp/demux.h").is_file())
    });
    let mut compiler = cc::Build::new();
    if let Some(prefix) = prefix {
        compiler.include(prefix.join("include"));
        println!(
            "cargo:rustc-link-search=native={}",
            prefix.join("lib").display()
        );
    }
    compiler
        .file("../adapters/webp/webp_animation.c")
        .compile("n4_webp");
    println!("cargo:rustc-link-lib=webpdemux");
}
