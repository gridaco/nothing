# Changelog

## Unreleased

- The project preflight command is now `n4 check`, renamed from `n4 validate`.
- The native npm runtimes bundle an H.264/AAC MP4 export helper for macOS arm64, Linux x64 GNU, and Windows x64.
- The `@nothing-sdk/n4` preview selects a native Windows x64 editor runtime alongside macOS arm64 and Linux x64 GNU.
- New `.timeline` files start with `#timeline 0.9`. Existing unversioned timelines open and retain their header when edited.
- A timeline can declare its display name on the composition line. The opened timeline supplies the project name, and `n4 timeline rename` can update any timeline by path.
- N4 builds from `n4/`. The CLI is at `target/debug/n4`, the example films are under `examples/`, and the Python package is under `python/`.
- Editable scenes use the current NCF `.nothing` vocabulary. New projects, media drops, the native editor and Python share its source-preserving read and write path.
- Named NCF 2D cameras support pan, zoom, roll and held cuts on the scene clock.
- Launch the Electron editor with `just editor` to open, create, or resume a recent project. Pass a project path to open it directly.
