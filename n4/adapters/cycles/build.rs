// The calibration example uses both native bundles. Give its executable a
// search path for each; the engine receives Cycles metadata directly.
use std::path::PathBuf;

fn main() {
    println!("cargo::rerun-if-env-changed=OPENUSD_DIR");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("macos") {
        return;
    }
    if let Some(libdir) = std::env::var_os("DEP_CYCLES_RS_LIBDIR") {
        println!(
            "cargo::rustc-link-arg=-Wl,-rpath,{}",
            PathBuf::from(libdir).display()
        );
    }
    let manifest = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let usd = std::env::var_os("OPENUSD_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("../../target/openusd-sdk"))
        .join("lib");
    if usd.is_dir() {
        println!(
            "cargo::rustc-link-arg-examples=-Wl,-rpath,{}",
            usd.display()
        );
    }
}
