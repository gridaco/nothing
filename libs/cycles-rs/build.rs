use std::{env, path::PathBuf};

fn main() {
    println!("cargo::rustc-check-cfg=cfg(cycles_sdk)");
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-env-changed=CYCLES_RS_DIR");

    let explicit = env::var_os("CYCLES_RS_DIR").map(PathBuf::from);
    let required = explicit.is_some() || env::var_os("CARGO_FEATURE_REQUIRE_SDK").is_some();
    let supported = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("aarch64");
    if !supported {
        assert!(!required, "the native Cycles bundle requires macOS arm64");
        return;
    }

    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let dir = explicit.unwrap_or_else(|| manifest.join(".local/cycles/install"));
    // Provisioning refreshes this script's mtime when the default bundle first appears.
    // Asking Cargo to watch a missing file would rebuild the SDK-free crate on every run.
    if !required && !dir.exists() {
        return;
    }

    for path in [
        "libcycles_rs.dylib",
        "lib/libOpenImageIO.dylib",
        "source/kernel/device/metal/kernel.metal",
    ] {
        assert!(
            dir.join(path).is_file(),
            "incomplete Cycles bundle at {}: missing {path}. Run tools/provision.sh or set CYCLES_RS_DIR to an installed bundle",
            dir.display()
        );
    }

    let dir = dir.canonicalize().expect("resolve Cycles bundle");
    let library = dir.join("libcycles_rs.dylib");
    println!("cargo::rerun-if-changed={}", library.display());
    println!("cargo::rustc-cfg=cycles_sdk");
    println!("cargo::rustc-link-search=native={}", dir.display());
    println!("cargo::rustc-link-lib=dylib=cycles_rs");
    println!("cargo::metadata=libdir={}", dir.display());
    // Consumers use DEP_CYCLES_RS_LIBDIR for their executable rpath.
    println!("cargo::rustc-link-arg=-Wl,-rpath,{}", dir.display());
}
