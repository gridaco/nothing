use std::path::PathBuf;

pub(super) fn compile() {
    println!("cargo:rerun-if-changed=../adapters/ffmpeg/video_decoder.c");
    if std::env::var_os("CARGO_FEATURE_NATIVE_DECODE").is_none() {
        return;
    }
    println!("cargo:rerun-if-env-changed=FFMPEG_DIR");
    let prefix = std::env::var_os("FFMPEG_DIR")
        .map(PathBuf::from)
        .or_else(|| {
            ["/opt/homebrew/opt/ffmpeg", "/usr/local/opt/ffmpeg"]
                .into_iter()
                .map(PathBuf::from)
                .find(|p| p.join("include/libavcodec/avcodec.h").is_file())
        });
    let mut compiler = cc::Build::new();
    if let Some(prefix) = prefix {
        let include = prefix.join("include");
        // A new FFmpeg release can be installed at the same prefix.
        println!(
            "cargo:rerun-if-changed={}",
            include.join("libavutil/ffversion.h").display()
        );
        if prefix.is_symlink() {
            // Package managers can switch a symlink to headers with older timestamps.
            println!("cargo:rerun-if-changed={}", prefix.display());
        }
        compiler.include(include);
        println!(
            "cargo:rustc-link-search=native={}",
            prefix.join("lib").display()
        );
    }
    compiler
        .file("../adapters/ffmpeg/video_decoder.c")
        .compile("nothing_video");
    for library in ["avfilter", "avcodec", "avformat", "avutil"] {
        println!("cargo:rustc-link-lib={library}");
    }
}
