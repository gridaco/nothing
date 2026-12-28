# Contributing to nothing | Setup

What a fresh clone needs before the N2 workspace builds. Start with the
[repository Rust policy](../../CONTRIBUTING.md#rust-toolchains).

## Base

```sh
# 1. Rust toolchain — pinned by n2/rust-toolchain.toml
(cd n2 && cargo --version)

# 2. ninja — required by skia-bindings
brew install ninja                      # macOS
# sudo apt-get install -y ninja-build   # Ubuntu/Debian

# 3. Shared font fixtures — run from the repository root
git submodule update --init --checkout third_party/externals/fixtures
bin/check-fixtures
```

The engine pins the [shared font corpus](https://github.com/gridaco/fixtures/tree/main/fonts).
`fixtures/fonts/` is a symlink into that checkout. Use a checkout with Git
symlink support and run the submodule command in each clone or worktree that
builds targets using these fonts. Source archives omit the submodule contents.

Run `cargo test` from `n2/` after setup. `skia-bindings` downloads a
prebuilt Skia for target/feature combinations that rust-skia publishes and
builds from source otherwise, which is what ninja is for — so the first
build on a combination without a prebuilt is long, and later ones are not.

## WebAssembly

Only needed to build `@grida/canvas-wasm`. Nothing else in the workspace
targets WASM — see the caveats in [AGENTS.md](../../n2/AGENTS.md#current-state-and-caveats).

### Emscripten

Start Rust commands for this target in `n2/crates/grida-canvas-wasm/`.
Its [local toolchain](../../n2/crates/grida-canvas-wasm/rust-toolchain.toml)
selects Rust 1.92.0 and installs the Emscripten target. Running Cargo from
`n2/` selects the native workspace compiler even with `--manifest-path`.

[Rust 1.93](https://github.com/rust-lang/rust/pull/147224) switched to
native WebAssembly exceptions by default on this target. Skia
0.158.0's prebuilt JPEG and PNG code uses JavaScript `longjmp`. With
Rust 1.101.0 and emsdk 6.0.5, `emcc` reports an undefined
`emscripten_longjmp` and fails to generate the `invoke_*` wrappers.
[Emscripten requires matching exception and longjmp modes](https://emscripten.org/docs/porting/setjmp-longjmp.html).
Retire the local pin when matching Skia archives pass the release link
and Node smoke test. Keep the [published freeze](../../n2/AGENTS.md#the-freeze-contract-v1)
and its artifacts separate from development checks.

The SDK is a submodule, installed at a pinned version by `bin/activate-emsdk`:

```sh
git submodule update --init third_party/externals/emsdk
python3 bin/activate-emsdk
```

Two things to know:

- **`bin/activate-emsdk` is the source of truth for the SDK version.** Do not
  run `emsdk install latest` instead — an unpinned SDK drifts away from the one
  CI builds with, and Emscripten is not ABI-stable across major versions.
- **The activator needs python >= 3.10**, an emsdk 6.0.4+ requirement. macOS
  ships 3.9, so `brew install python` first; Linux CI images are already past
  that floor.

### Build

To verify the development link without replacing tracked package files,
stop after step 4 of [Building without the justfile](#building-without-the-justfile).

The crate's [justfile](../../n2/crates/grida-canvas-wasm/justfile) is the supported
path — it activates emsdk, builds, copies the artifacts into `lib/bin/`, and
packages:

```sh
brew install just               # or: cargo install just
cd n2/crates/grida-canvas-wasm && just build
```

`just dev` is the same thing in debug mode (~100MB output rather than ~10MB).
Publishing is separate — see
[PUBLISHING.md](../../n2/crates/grida-canvas-wasm/PUBLISHING.md).

### Building without the justfile

Follow this if `just` is unavailable, or when isolating an OS-specific failure.
These steps were tested on a fresh Ubuntu container and produce the same
`lib/bin/grida_canvas_wasm.wasm` and `lib/bin/grida-canvas-wasm.js`.

1. **Fetch submodules and install build tools**

   ```sh
   git submodule update --init --recursive
   (cd n2/crates/grida-canvas-wasm && rustc --version)
   pnpm -C n2 install
   ```

2. **Install and activate Emscripten** — as above, from the repo root:

   ```sh
   python3 bin/activate-emsdk
   ```

3. **(Ubuntu only) provide missing locale headers.** Some Ubuntu images lack
   `xlocale.h`, which breaks the Skia build. A symlink fixes it:

   ```sh
   sudo ln -s /usr/include/locale.h /usr/include/xlocale.h
   ```

4. **Build the crate**

   ```sh
   cd n2/crates/grida-canvas-wasm
   source ../../../third_party/externals/emsdk/emsdk_env.sh
   export CC=emcc CXX=em++ AR=emar
   cargo build --locked --release --target wasm32-unknown-emscripten
   ```

   If this fails inside the `skia-bindings` build script with
   `failed to prepare emscripten archive for linking: … lib<x>.wasm.a … No such
   file or directory`, you have hit a known defect in the published prebuilts
   (<https://github.com/rust-skia/rust-skia/issues/1310>). Seed the expected
   names and re-run the build:

   ```sh
   for f in ../../target/wasm32-unknown-emscripten/*/build/skia-bindings-*/out/skia/lib*.a; do
     [ -e "${f%.a}.wasm.a" ] || cp "$f" "${f%.a}.wasm.a"
   done
   ```

5. **Copy artifacts and package**

   ```sh
   mkdir -p lib/bin
   dir="${CARGO_TARGET_DIR:-../../target}/wasm32-unknown-emscripten/release"
   cp "$dir/grida-canvas-wasm.js" "$dir/grida_canvas_wasm.wasm" lib/bin/
   pnpm --filter @grida/canvas-wasm build
   ```

After these steps the compiled module is in `lib/bin/`, ready for consumption
or publishing.

## See also

- [`n2/crates/grida-canvas-wasm/AGENTS.md`](../../n2/crates/grida-canvas-wasm/AGENTS.md)
  — build system internals, bundler compatibility, output layout.
- [`n2/crates/grida-canvas-wasm/PUBLISHING.md`](../../n2/crates/grida-canvas-wasm/PUBLISHING.md)
  — cutting an npm release.
- [Web Platform Tests](./wpt.md) — the separate sibling-checkout setup that
  suite needs.
