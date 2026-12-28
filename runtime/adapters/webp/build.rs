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
    let mut demux_library = "webpdemux";
    if let Some(prefix) = prefix {
        let lib = prefix.join("lib");
        // WebP's CMake build uses the lib prefix for MSVC import libraries.
        if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
            && !lib.join("webpdemux.lib").is_file()
            && lib.join("libwebpdemux.lib").is_file()
        {
            demux_library = "libwebpdemux";
        }
        compiler.include(prefix.join("include"));
        println!("cargo:rustc-link-search=native={}", lib.display());
    }
    compiler
        .file("../adapters/webp/webp_animation.c")
        .compile("nothing_webp");
    println!("cargo:rustc-link-lib={demux_library}");
}
