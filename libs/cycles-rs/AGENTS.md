# Working on cycles-rs

Start with the [library README](README.md). Build and test from this directory.
The Nothing maintainers own the library. Use the same Rust API for Nothing and
other callers.

## Library boundary

- The caller supplies an evaluated scene, render settings, and an output size.
  This library owns Cycles session and device lifetime, scene updates, render
  passes, intermediate images, and cancellation. Callers own file import,
  scene evaluation, frame selection, display transforms, and caches.
- Keep the dependency graph independent of application workspaces. Use the
  library's own terms for inputs and outputs. Add an API when a Cycles render
  operation needs it and cover the operation with a standalone test.
- Keep C++ and the C ABI private. Define ownership, validation, coordinate
  conventions, and buffer lifetime at the Rust boundary. Keep intermediate
  pictures and cancelled requests out of the completed-render result.
- Treat the wrapper and its pinned native bundle as one build. When updating
  Cycles, review the native patch and dependency notices, then qualify CPU and
  Metal. Change the renderer revision when rendered pixels can change so
  consumers can version their own output caches.

## Checks

Run `cargo fmt --all --check` and `cargo test --locked` for SDK-free changes.
For native changes, provision the pinned bundle and run the CPU and Metal
checks in the README. Validate changes to build or link configuration with an
external consumer and its actual executable. Record the device and SDK used.
