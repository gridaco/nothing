# Native engine

`nothing-engine` evaluates a project at a requested frame and hosts the shared Rust editor session. The CLI, SDL player and Electron sidecar use this crate. [Engine API](src/lib.rs) · [Nothing project guide](../format/spec/project-format.md) · [Timeline specification](../../timeline/spec/README.md) · [Editor contract](../spec/editor-session.md)

Use the [engine principles](../docs/engine.md) when changing evaluation,
interaction or resource ownership. [Workloads and budgets](../docs/performance/workloads.md)
map each operation to its measurement boundary.

## Build and run

The alpha target is Apple Silicon macOS with Metal. Install the Xcode Command Line Tools, rustup and Homebrew. From `runtime/`, build the CLI and sidecar, render two frames and export a movie to a fresh destination.

```sh
brew install ffmpeg sdl2 webp just
just host-native
review=$(mktemp -d)
target/debug/nothing check examples/route-card
target/debug/nothing render examples/route-card --frames 24,76 --out "$review/frames"
target/debug/nothing export examples/route-card --out "$review/route.mp4"
```

Rustup selects the pinned toolchain. The first build downloads a prebuilt Skia, or builds it if there is none for your system. For errors about undeclared `INFINITY` or `NAN`, compare `clang++ --version` with `xcrun clang++ --version` and check that `PATH`, `CC` and `CXX` select the Xcode toolchain.

FFmpeg and ffprobe must be on `PATH`. For installations outside the usual Homebrew locations, set `FFMPEG_DIR` and `WEBP_DIR` to prefixes containing `include/` and `lib/`. The native decoder links FFmpeg with `native-decode`. Every build links libwebpdemux. SDL2 supplies window and audio devices. To build just the CLI for validation, rendering and export, run `cargo build --locked -p nothing-engine --bin nothing`. [Native adapters](../adapters/README.md) · [OpenUSD setup](../adapters/openusd/PROFILE.md#local-sdk-and-tests)

## Preview and edit

```sh
just demo
just inspect examples/route-card
just watch-project examples/route-card 24
```

`demo` and `inspect` open the SDL player. The Node 24 watcher prints revision changes without opening a window. After `just host-native`, run `target/debug/nothing editor PROJECT` to send editor commands over stdin. [Native player controls](../hosts/native/README.md) · [Editor protocol](../spec/editor-session.md#control-api) · [Electron harness](../hosts/electron/README.md)

## Engine boundaries

| Code | Responsibility |
| --- | --- |
| [Project](src/project.rs) and [plan](src/plan.rs) | Resolve authored NCF and timeline placements into picture work and exact source clocks for the requested frame. The [format crate](../format/README.md) owns file syntax and source-preserving edits. |
| [Installed fonts](installed-fonts/README.md) | Ask the system for the font of a family, or for one that has a missing character. |
| [Media](src/media.rs) | Index source timestamps and decode pictures. Validate proxy timing for Draft and filmstrips. Export reads the originals. |
| [Graphics](src/graphics.rs), [render](src/render/mod.rs) and [export](src/export.rs) | Describe each frame of a scene as plain data, paint it on the graphics card, composite layers with wgpu, mix 48 kHz stereo audio and encode through FFmpeg. Inspection and export share the frame renderer. [Painting scenes in 2D](paint/README.md) · [Spatial rendering](spatial/README.md) |
| [Render runtime](src/render_runtime.rs) | Admit asynchronous picture requests across project sessions. Deliver exact frames to the CLI and latest-only hover pictures to the native sidecar. [Render request contract](../spec/render-requests.md) |
| [Preview](src/preview.rs), [transport](src/transport.rs) and [host](src/host/mod.rs) | Schedule scrubs, filmstrips and sequential playback. Coordinate presentation and audio across accepted project revisions. |
| [Editor](src/editor/mod.rs) | `EditorSession` owns selection, picking, edit commands, history and saving. Its [HUD painter](src/editor/hud.rs) rasterizes outlines at the host's view scale. The [HUD interaction crate](hud/README.md) owns control layout and pointer intent. |

Run `just editor-test` for headless Rust editor checks on Metal. Run `just host-test` when a change crosses the sidecar or host kit. [Regression guide](../docs/tests.md) · [Performance guide](../docs/performance.md)
