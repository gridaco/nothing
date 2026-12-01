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
| [NCF](./ncf/README.md) | The `.nothing` text scene format for editable graphics, animation and video. Includes the Level 1 draft and an SVG previewer. |
| [Grida FlatBuffers](./gfbs/README.md) | The schema and tooling for existing `.grida` files. |
| [Website](./www/README.md) | The nothing.graphics site and documentation build. |

[N4](https://github.com/gridaco/n4) is the active implementation project. It
will implement native `.nothing` rendering and editing. Its move into this
repository is the next cutover step. [Repository cutover](https://github.com/gridaco/nothing/issues/150)

[Working-group documents](./docs/wg/index.md) cover rendering, formats and
editor behavior. The [archive](./archive/README.md) records completed
research and experiments. For repository rules and project entry points, see
[AGENTS.md](./AGENTS.md).

Project-authored code is available under [MIT](./LICENSE-MIT) or
[Apache-2.0](./LICENSE-APACHE), at your option. Third-party material follows
its accompanying notices and licenses.
