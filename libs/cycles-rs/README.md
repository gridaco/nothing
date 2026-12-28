# cycles-rs

Rust bindings for the standalone [Cycles renderer](https://github.com/blender/cycles).
Upload a scene, edit it in place, and render with a reusable session. The
library supports completed scene-linear color and render passes, progressive
color updates, and cancellation. The Nothing maintainers develop the library
for Nothing and other native Rust applications.

## Build and render

The native bundle is qualified on Apple Silicon macOS with CPU and Metal.
Provisioning requires Xcode, Git, Git LFS, CMake, Ninja, and Python 3. It
downloads about 2.6 GB of pinned inputs and can resume when run again. From
this directory, run the following commands.

```sh
tools/provision.sh
cargo run --locked --features require-sdk --example triangle
cargo test --locked --features require-sdk
CYCLES_RS_TEST_DEVICE=METAL cargo test --locked --features require-sdk --test bridge
```

Bridge 3 uses `libcycles_rs.dylib`. When upgrading from a previous
bridge, move the old `.local/cycles/` aside before provisioning. That
directory also holds patched sources and CMake targets. Rebuild any
consumer that linked the old library. The Rust interface is unchanged.
The [Metal cache patch](patches/0003-publish-complete-metal-shader-caches.patch)
publishes a device entry once its shader cache is ready for parallel sessions.

The bundle lives under `.local/cycles/install/`. Use `CYCLES_RS_DIR` to select
an already provisioned bundle built for this wrapper. Keep the bridge library,
`lib/` dependencies, and `source/` kernel files together. Metal uses the kernel
sources at runtime. For a machine without the SDK, `cargo test --locked`
checks the Rust surface and `available()` reports `false`.

## Use it from another Cargo project

The crate is available as a source dependency. Point the dependency at this
directory in your checkout and require the native bundle if the application
needs rendering to start.

```toml
[dependencies]
cycles-rs = { path = "../nothing/libs/cycles-rs", features = ["require-sdk"] }
```

On macOS, the executable owns its runtime library search path. The crate
passes the library directory to its direct Cargo dependents as
`DEP_CYCLES_RS_LIBDIR`. A local executable can set its runpath in `build.rs`.

```rust
fn main() {
    if let Some(dir) = std::env::var_os("DEP_CYCLES_RS_LIBDIR") {
        println!("cargo::rustc-link-arg=-Wl,-rpath,{}", dir.to_string_lossy());
    }
}
```

## Render contract

Supply triangle meshes, materials, lights, and a camera in right-handed,
Y-up coordinates measured in metres. Geometry UVs have a lower-left origin.
Input images are top-row-first, unassociated RGBA8 with a declared color
encoding. Output color is top-row-first, scene-linear premultiplied RGBA32F.
The perspective camera takes a field of view in degrees across the shorter
frame side. Its near clip is in metres and its far clip is 1,000 metres. The API
documents the units for each light type.

Create and reuse a `Session` on its owning thread. Object, material, light, and
image handles belong to that session. A progressive callback borrows the
pixels for the duration of the callback. The completed result owns its color
and requested passes. Cancellation returns `Cancelled` and leaves the session
available for another render. A separate cancellation handle can stop the
active render from another thread.

The caller owns scene import and evaluation, render request scheduling, and
display color transforms. The library owns the mapping to the pinned Cycles
runtime. See [AGENTS.md](AGENTS.md) for the contribution and revision rules.
The wrapper is [Apache-2.0](../../LICENSE-APACHE). The installed native bundle
carries its dependency notices.
