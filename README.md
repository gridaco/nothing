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

## Build and try Nothing

The [quickstart](https://nothing.graphics/docs/quickstart) builds the native
runtime from this checkout on an Apple Silicon Mac with Metal. Choose either
workflow.

- **Start with a scene.** Edit the Moving Locator animation and render a
  frame at a chosen time. [Animate a standalone scene](https://nothing.graphics/docs/quickstart#animate-a-standalone-scene)
- **Start with a film.** Edit the route in Route Card, review both appearances,
  and export an MP4. [Edit and export a film](https://nothing.graphics/docs/quickstart#edit-and-export-a-film) · [Route Card source](./runtime/examples/route-card/README.md)

For 3D on an Apple silicon Mac, try [Afterglow](./runtime/examples/afterglow/README.md).
The npm package includes the editable shot. Change the sunset on a small
television and follow its reflection across a chrome ball.
[Watch the shot and compare the edit](https://nothing.graphics/docs/film/examples/afterglow)

The [film authoring guide](https://nothing.graphics/docs/film) covers starting
a film, animating a character, and downloading editable projects. Open
standalone scenes or films in the [Electron reference app](./runtime/hosts/electron/README.md).

## Author with the SDK

Install `libnothing` for Python 3.11+ or for JavaScript and TypeScript on
Node.js 24+.

```sh
python -m pip install libnothing
npm install libnothing
```

In [First Cut](https://nothing.graphics/docs/sdk/guides/first-cut), the paired
Python and TypeScript examples freeze a moving light, shorten its travel, and
save both takes as editable `.nothing` files. Open either take by itself or
place it in a film.

In Python, author with `import nothing` and edit saved source with
`from nothing.editor import Project`. In JavaScript and TypeScript, author
with `libnothing` and locate the packaged runtime through
`libnothing/runtime`. [SDK manual](https://nothing.graphics/docs/sdk) · [Work on the SDK](./sdk/README.md#verify-a-checkout)

## Contribute

| Area | Start here |
| --- | --- |
| [Nothing native engine](./runtime/README.md) | Scene rendering, film editing and playback, the CLI and desktop hosts, and the [contributor guide](./runtime/CONTRIBUTING.md). |
| [libnothing SDK](./sdk/README.md) | Python and JavaScript authoring, [shared verification](./sdk/parity/README.md), and the [TypeScript editor kit](./runtime/web/editor-kit/README.md). |
| [.nothing](./ncf/README.md) | The canonical editable scene format, examples, conformance material, and standalone SVG previewer. |
| [.timeline](./timeline/README.md) | The composition index contract for film tracks, placements, and time. |
| [N2 Web rendering](./n2/README.md) | The Web renderer and its separate contributor workflow, the Grida Canvas WASM compatibility package, and reftest tooling. [N2 contributor guide](./n2/AGENTS.md) |
| [Grida FlatBuffers](./gfbs/README.md) | The schema and tooling for existing `.grida` files. |
| [cycles-rs](./libs/cycles-rs/README.md) | Rust bindings for standalone Cycles. |
| [Face tracking](./bin/face-track/README.md) | Standalone macOS tool that turns facial movement and voice level into character rig parameters. |
| [Website](./www/README.md) | The nothing.graphics site and documentation build. |

The [film examples](./runtime/examples/README.md) and [scene examples](./ncf/examples/README.md)
show individual techniques through small, practical edits. [Grida Examples](https://github.com/gridaco/examples)
collects standalone projects. [N3](https://github.com/gridaco/n3) renders
[Nothing’s 3D studio scenes](./runtime/adapters/n3/README.md) from the
moving preview through the finished movie.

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
