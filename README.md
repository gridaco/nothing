<p align="center">
  <img src="./.github/assets/logo.svg" alt="Nothing" width="474">
</p>

# Nothing

Nothing is a graphics project building toward a general-purpose 2D and 3D
rendering engine and editor. This repository gives each project its own
build and test entry points, with shared documentation and fixtures at the
repository root.

| Project | Start here |
| --- | --- |
| [N2](./n2/README.md) | The existing 2D and Web rendering work, including the native renderer, Grida WASM and reftest tooling. |
| [N3](https://github.com/gridaco/n3) | The 3D mesh editor for hard-surface modeling, developed in a separate repository. |
| [N4](./n4/README.md) | The active native video editing engine, with CLI, SDL and Electron hosts, the [libnothing npm runtime selector](./sdk/js/package.json), and the [Python authoring SDK](./sdk/python/README.md). |
| [NCF](./ncf/README.md) | The text scene format for editable graphics, animation and video. [The .nothing scene format manual](https://nothing.graphics/docs/format) covers authoring, reference and the Level 1 specification. |
| [.timeline](./timeline/README.md) | The text format for placing scenes, media, and nested compositions on tracks. |
| [Grida FlatBuffers](./gfbs/README.md) | The schema and tooling for existing `.grida` files. |
| [cycles-rs](./libs/cycles-rs/README.md) | Rust bindings for standalone Cycles. |
| [Face tracking](./bin/face-track/README.md) | Standalone macOS tool that turns facial movement and voice level into character rig parameters. |
| [Website](./www/README.md) | The nothing.graphics site and documentation build. |

N4 is where native `.nothing` rendering and editing will be developed.
[Repository cutover](https://github.com/gridaco/nothing/issues/150)

The [N4 films](./n4/examples/README.md) and [NCF scenes](./ncf/examples/README.md)
show individual techniques through small, practical edits. For standalone
projects and walkthroughs of the design choices behind them, see
[Grida Examples](https://github.com/gridaco/examples).

[Working-group documents](./docs/wg/index.md) cover rendering, formats and
editor behavior. The [archive](./archive/README.md) records completed
research and experiments. For repository rules and project entry points, see
[AGENTS.md](./AGENTS.md).

[Contributing to Nothing](./CONTRIBUTING.md) covers issue and pull request
templates, reproducible examples and attaching visual evidence.

The [plain-text documentation index](./llms.txt) links to project guides and
complete documentation exports.

Unless otherwise noted, project-authored code is available under
[MIT](./LICENSE-MIT) or [Apache-2.0](./LICENSE-APACHE), at your option.
N4 code and documentation in `n4/` and `sdk/` use [Apache-2.0](./n4/LICENSE).
N4 example films and test media use [CC0](./n4/LICENSES/CC0-1.0.txt).
Third-party material follows its accompanying notices and licenses.
