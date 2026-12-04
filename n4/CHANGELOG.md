# Changelog

## Unreleased

- New `.timeline` files start with `#timeline 0.9`. Existing unversioned timelines open and retain their header when edited.
- N4 builds from `n4/`. The CLI is at `target/debug/n4`, the example films are under `examples/`, and the Python package is under `python/`.
- Editable scenes use the current NCF `.nothing` vocabulary. New projects, media drops, the native editor and Python share its source-preserving read and write path.
- Named NCF 2D cameras support pan, zoom, roll and held cuts on the scene clock.
- Launch the Electron editor with `just editor` to open, create, or resume a recent project. Pass a project path to open it directly.
