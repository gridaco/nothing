<p align="center">
  <img src="./.github/assets/logo.svg" alt="Nothing" width="474">
</p>

# Nothing

Nothing is a creative engine for graphics, animation, and film. Its canonical
editable scene format, `.nothing`, describes a still or animated scene you can
author in text and render on its own. A film uses a separate `.timeline` index
to arrange editable scenes alongside video, images, and audio. An edit to a
shared scene reaches every place it is used, while each placement owns its
timing.

`libnothing` is the authoring SDK for Nothing. Use it to build scenes and
revise artwork and animation from Python or JavaScript. The native engine
opens the resulting `.nothing` files for rendering, film editing, and playback.

## Try the preview

The [quickstart](https://nothing.graphics/docs/quickstart) uses the released
`libnothing` package to find the `n4` CLI. Choose either workflow.

- **Start with a scene.** Edit the Moving Locator animation and render a
  frame at a chosen time. [Animate a standalone scene](https://nothing.graphics/docs/quickstart#animate-a-standalone-scene)
- **Start with a film.** Edit the route in Route Card, review both appearances,
  and export an MP4. [Edit and export a film](https://nothing.graphics/docs/quickstart#edit-and-export-a-film) · [Route Card source](./runtime/examples/route-card/README.md)

The npm preview includes the CLI and editor runtime for macOS arm64, Linux x64
with glibc, and Windows x64. The source-built Electron reference app targets
Apple Silicon Macs with Metal. See the quickstart for platform requirements.
[Nothing 0.9.9](https://github.com/gridaco/nothing/releases/tag/v0.9.9) · [Desktop host](./runtime/hosts/electron/README.md)

## Author from this checkout

The private SDK builds in this repository support Python 3.11+ and Node.js
24+. In [First Cut](./sdk/README.md#make-a-first-cut-and-a-revision), the
paired Python and TypeScript examples freeze a moving light, shorten its
travel, and save both takes as editable `.nothing` files. Open either take
by itself or place it in a film using the matching native runtime.

In Python, author with `import nothing` and edit saved source with
`from nothing.editor import Project`. In JavaScript and TypeScript, author
with `libnothing` and locate a matching packaged runtime through
`libnothing/runtime`. [Checkout SDK guide](./sdk/README.md) · [Native build for SDK checks](./sdk/README.md#build-the-native-runtime-for-sdk-checks)

## Contribute

| Area | Start here |
| --- | --- |
| [Nothing native engine](./runtime/README.md) | Scene rendering, film editing and playback, the CLI and desktop hosts, and the [contributor guide](./runtime/CONTRIBUTING.md). |
| [libnothing SDK checkout](./sdk/README.md) | Python and JavaScript authoring, [shared verification](./sdk/parity/README.md), and the [TypeScript editor kit](./runtime/web/editor-kit/README.md). |
| [.nothing](./ncf/README.md) | The canonical editable scene format, examples, conformance material, and standalone SVG previewer. |
| [.timeline](./timeline/README.md) | The composition index contract for film tracks, placements, and time. |
| [N2 Web rendering](./n2/README.md) | The Web renderer and its separate contributor workflow, the Grida Canvas WASM compatibility package, and reftest tooling. [N2 contributor guide](./n2/AGENTS.md) |
| [Grida FlatBuffers](./gfbs/README.md) | The schema and tooling for existing `.grida` files. |
| [cycles-rs](./libs/cycles-rs/README.md) | Rust bindings for standalone Cycles. |
| [Face tracking](./bin/face-track/README.md) | Standalone macOS tool that turns facial movement and voice level into character rig parameters. |
| [Website](./www/README.md) | The nothing.graphics site and documentation build. |

The [film examples](./runtime/examples/README.md) and [scene examples](./ncf/examples/README.md)
show individual techniques through small, practical edits. [Grida Examples](https://github.com/gridaco/examples)
collects standalone projects, and the [N3 repository](https://github.com/gridaco/n3)
hosts a separate 3D mesh editor project.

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
Code and documentation in `runtime/` and `sdk/` use [Apache-2.0](./runtime/LICENSE).
Example films and test media in `runtime/` use [CC0](./runtime/LICENSES/CC0-1.0.txt).
Third-party material follows its accompanying notices and licenses.
