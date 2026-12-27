# Repository topology

Nothing builds from `runtime/`. This layout defines the ownership of each layer.

| Path | Responsibility |
| --- | --- |
| `format/` | Own Nothing project conventions, the Rust readers and writers for film sources, compatibility tests, and migrations. |
| `engine/` | Evaluate authored projects, schedule playback, render, mix, and export. Keep the editor kernel and HUD painter in `src/editor/`, the [HUD interaction crate](../engine/hud/README.md) in `hud/`, the [search for installed fonts](../engine/installed-fonts/README.md) in `installed-fonts/`, rendering in `src/render/`, the [plain description of a 2D frame](../engine/paint/README.md) in `paint/picture/` and its painter in `paint/wgpu/`, and spatial scene data and its wgpu renderer under `spatial/`. |
| `adapters/` | Runtime integration with FFmpeg, WebP, OpenUSD, and Cycles. The engine decides which source frame to sample or when a rendered Final is valid. |
| `cli/` | The headless `nothing` executable, including `nothing editor`. |
| `hosts/native/` | The SDL2 development player and device probe. Wire shared edits through the kernel in process with enough input and presentation to exercise them. |
| `hosts/electron/` | The desktop reference app for interaction and presentation quality. Own windows, file dialogs, and app packaging. |
| `hosts/sidecar/` | The persistent `nothing-host` process and its wire protocol for Electron and windowless clients. |
| `web/editor-kit/` | The reusable TypeScript package. Own the session client, timeline, preview, media picker, properties pane, drag-and-drop presentation, and Electron bindings. |
| [`sdk/js/`](../../sdk/js/) | JavaScript and TypeScript authoring. Native runtime lookup lives under `libnothing/runtime`. |
| [`sdk/python/`](../../sdk/python/) | Python authoring with `import nothing`. Edit saved projects with `nothing.editor`. |
| [`sdk/parity/`](../../sdk/parity/) | Shared authoring and revision cases, the capability matrix and semantic checks for both writers. See [SDK ownership and test selection](../../sdk/README.md#where-to-make-a-change). |
| `templates/` | The blank film and project instructions bundled by `nothing init`. |
| `skills/` | The source of project-local authoring skills included in new films. |
| `examples/` | Copyable films with documented asset provenance. |
| `fixtures/` | Shared test inputs grouped by format, with provenance and expected properties. |
| `tools/` | Repository maintenance and checks spanning multiple hosts. |
| `spec/` | Index public contracts and own those for interfaces such as the editor and host protocol. |
| `docs/` | User guides for authoring, running, and embedding Nothing. |
| `wg/` | Working-group decisions, RFCs, and research, outside the served guides. |

## The saved film

The [.timeline specification](../../timeline/spec/README.md) owns the composition index, its relative references, and its placement clocks. The [NCF specification](../../ncf/spec/README.md) owns the referenced scenes and their clocks. The [Nothing project guide](../format/spec/project-format.md) owns film-folder conventions. The engine consumes the Rust readers, document types, validation, and source-preserving write operations in `format/src/`. Reading and checking these rules requires neither a GPU nor a media decoder.

Keep portable examples of timeline rules in [timeline conformance](../../timeline/conformance/README.md). Keep Nothing round-trip cases and historical film inputs under `format/tests/`, and conversion tools under `format/migrations/`. A change to what existing bytes mean, which files are accepted, or what a conforming writer must preserve gets a specification change and a case in the same review. For a breaking change, retain an old input and record how a user opens or converts it, including any loss. An implementation fix that restores specified behavior needs a regression case.

For example, the format defines a placement's half-open frame interval and how to rewrite its endpoints while preserving surrounding text. The editor decides which placements move during a ripple trim. The engine evaluates which layers are visible at the resulting frame. Keep the saved-file cases with the format, undo tests with the editor, and rendered-frame checks with the engine.

Keep tests with the layer whose behavior they prove. For a media drop, the editor kernel tests the resulting insertion and undo. The web kit tests the pointer target and feedback. The Electron host exercises the desktop gesture. Headless tests use Rust and the CLI. SDL exercises native input and presentation.

At the root, `README.md` introduces Nothing and `llms.txt` teaches an external agent to use it. `AGENTS.md` directs contributors to the owning roots. `AGENT_READINESS.md` tracks agent workflows, gaps, and evidence. `CONTRIBUTING.md`, `RELEASING.md`, and `CHANGELOG.md` cover contribution, release procedure, and user-visible changes.

Preserve executable names, package entry points, and documented launch commands during promotion. Directories express ownership. A new crate or package needs a concrete dependency, build, or consumer benefit.
