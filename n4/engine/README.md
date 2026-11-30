# Native engine

`n4-engine` evaluates a project at a requested frame and hosts the shared Rust editor session. The CLI, SDL player and Electron sidecar use this crate. [Engine API](src/lib.rs) · [Public file format](../format/spec/project-format.md) · [Editor contract](../spec/editor-session.md)

## Build and run

The alpha target is Apple Silicon macOS with Metal. Install the Xcode Command Line Tools, rustup and Homebrew. From the repository root, build the CLI and sidecar, render two frames and export a movie to a fresh destination.

```sh
brew install ffmpeg sdl2 webp just
just host-native
review=$(mktemp -d)
target/debug/n4 validate examples/signal-atlas
target/debug/n4 render examples/signal-atlas --frames 42,84 --out "$review/frames"
target/debug/n4 export examples/signal-atlas --out "$review/atlas.mp4"
```

Rustup selects the pinned toolchain. Allow time and network access for the first Skia build. For errors about undeclared `INFINITY` or `NAN`, compare `clang++ --version` with `xcrun clang++ --version` and check that `PATH`, `CC` and `CXX` select the Xcode toolchain.

FFmpeg and ffprobe must be on `PATH`. For installations outside the usual Homebrew locations, set `FFMPEG_DIR` and `WEBP_DIR` to prefixes containing `include/` and `lib/`. The native decoder links FFmpeg with `native-decode`. Every build links libwebpdemux. SDL2 supplies window and audio devices. To build just the CLI for validation, rendering and export, run `cargo build --locked -p n4-engine --bin n4`. Field Unit also needs the optional USD reader. [Native adapters](../adapters/README.md) · [OpenUSD setup](../adapters/openusd/PROFILE.md#local-sdk-and-tests)

## Preview and edit

```sh
just demo
just inspect examples/signal-atlas
just watch-project examples/signal-atlas 42
```

`demo` and `inspect` open the SDL player. The Node 24 watcher prints revision changes without opening a window. After `just host-native`, run `target/debug/n4 editor PROJECT` to send editor commands over stdin. [Native player controls](../hosts/native/README.md) · [Editor protocol](../spec/editor-session.md#control-api) · [Electron harness](../hosts/electron/README.md)

## Engine boundaries

| Code | Responsibility |
| --- | --- |
| [Project](src/project.rs) and [plan](src/plan.rs) | Resolve authored data into active shots, layer placements and source clocks for the requested frame. File syntax and compatibility belong to the [format crate](../format/README.md). |
| [Media](src/media.rs) | Index source timestamps and decode pictures. Validate proxy timing for Draft and filmstrips. Export reads the originals. |
| [Graphics](src/graphics.rs), [render](src/render/mod.rs) and [export](src/export.rs) | Paint text, paths and images with Skia, composite layers with wgpu, mix 48 kHz stereo audio and encode through FFmpeg. Inspection and export share the frame renderer. The default Skia GPU painter can be switched to CPU with `N4_SKIA_GPU=0`. [Spatial rendering](spatial/README.md) |
| [Preview](src/preview.rs), [transport](src/transport.rs) and [host](src/host/mod.rs) | Schedule scrubs, filmstrips and sequential playback. Coordinate presentation and audio across accepted project revisions. |
| [Editor](src/editor/mod.rs) | `EditorSession` owns selection, picking, edit commands, history and saving. Its [HUD painter](src/editor/hud.rs) rasterizes outlines at the host's view scale. The [HUD interaction crate](hud/README.md) owns control layout and pointer intent. [Session](src/session.rs) supports revision-checked edits to a JSON project. |

Run `just editor-test` for headless Rust editor checks on Metal. Run `just host-test` when a change crosses the sidecar or host kit. [Regression guide](../docs/tests.md) · [Performance guide](../docs/performance.md)
