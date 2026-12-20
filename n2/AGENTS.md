# Working on N2

[README.md](./README.md) introduces N2's Web and 2D engine stack.
[Repository instructions](../AGENTS.md) · [Directory move](https://github.com/gridaco/nothing/pull/151)

N2 is a Rust-first Cargo workspace. `n2/Cargo.toml` lists its members and sets
resolver 3. The unpublished `n2` command hosts the Web render path backed by
the `n2` Rust crate. Nothing's native engine lives in the
[Nothing workspace](../runtime/README.md).

The Grida product monorepo consumes N2 only through the published
`@grida/canvas-wasm` npm artifact. The editor, packages and services belong in
the [Grida product repository](https://github.com/gridaco/grida).

## The laws (bind every change)

These are what keep two duty cycles, three source languages, and an editor from
becoming three engines. Each has an enforcing mechanism — a law without one is
a comment.

- **Never a silent wrong pixel.** A construct the compiler cannot honour must
  refuse loudly (`--strict`) or be declared by name at a stable node path
  (best-effort). A patrol that over-refuses beats one that lets a wrong pixel
  through. _Enforced by:_ the websem patrols, the refusal corpus, and the law
  that both admissions are frame-identical where nothing degrades.

- **One meaning, many policies.** Render modes may differ in _when and at what
  quality_ they paint — never in _what things mean_. Static is not a second
  renderer; it is the same pipeline with an empty temporal input set (no camera
  delta, no previous frame, no dirty set). _Tripwire:_ a mode, budget, or
  quality flag must never become readable from `websem`, `rframe`, or resolve.
  The moment one is, two pipelines have started growing.

- **Realtime in structure, static in policy.** The architecture that makes
  realtime possible ships from day one, because retrofitting it _is_ the
  rebuild. The optimizations realtime needs ship only once measured, because an
  optimization is a relative claim — _same as X, faster_ — and a cache built
  over an unverified X becomes a second place that believes the wrong answer.
  _In tree:_ `DirtyClass` is fully classified in `n2-model/src/ops.rs` and
  referenced **zero** times in `crates/n2/src`. The socket is shaped, the policy
  is deliberately absent. Do not "finish" it without the gate below.

- **Reuse ≡ fresh.** Any frame produced with reuse must be byte-identical to the
  same frame produced from scratch. _Enforced by:_ `crates/n2/tests/cache.rs` —
  the `*_matches_fresh` naming _is_ the law. Every new cache, damage path, or
  incremental stage adds its own instance.

- **A module's identity is what it refuses**, and the refusal has a guarding
  test. `rframe` cannot express a paint that references a resource — a
  pattern, an image. `animation-sampling` owns no clock.
  `csscascade` adds no matcher of its own. _Enforced by:_ the architecture tests
  — `rframe`'s backend-free lock, the model tier's skia-free lock, `n2_cli`'s
  lock against the retired `htmlcss` route. Before adding to a module, state
  what it refuses; if the addition violates no refusal, the name is too loose.

- **The oracle is external.** Chromium or declared consensus grades pixels —
  never the other engine in this tree. Stylo bounds what can be _supported_: a
  gap there is a declared hole, not a wrong pixel, and never a reason to add a
  second matcher.

- **Patrol before drop.** No deletion, replacement, or conflict resolution
  without a triage pass and a captured-essence ledger first. Load-bearing
  caveats are re-homed before the deletion merges; deliberate drops are named in
  the commit message.

## Setup

[`docs/contributing/setup.md`](../docs/contributing/setup.md) is the statement of
record — Rust toolchain and `ninja` for the base, the pinned emsdk for a WASM
build. Do not restate it here.

## Commands

Run these commands from `n2/` unless the example calls out the repository root.

```sh
# check (each crate must pass independently)
cargo check -p htmlcss -p grida -p grida-canvas-wasm -p grida_dev -p n2 -p n2-model \
  -p websem -p rframe -p animation-sampling -p textlayout -p n2_cli

# tests
cargo test -p grida     # legacy engine tests
cargo test -p htmlcss   # extracted Web renderer tests
cargo test -p n2-model -p n2   # v2 engine tests (model is skia-free, fast)
cargo test -p n2_cli    # n2 command host + HTML/SVG render probes
cargo test              # all

# lint / format (enforced)
cargo clippy --no-deps  # skia deps make full clippy expensive
cargo fmt --all

# WASM build + npm package (crate-local justfile; see its PUBLISHING.md)
(cd crates/grida-canvas-wasm && just build)
```

The FlatBuffers schema and the regeneration command are shared repository
inputs. [Grida FlatBuffers tooling](../gfbs/README.md#also-available-binactivate-flatc-the-repos-pinned-flatc)

## Project Structure

| directory                   | notes                                                                                      |
| --------------------------- | ------------------------------------------------------------------------------------------ |
| `crates/grida`              | legacy engine compatibility consumer (node model, io, text, import/export, editor-era runtime) |
| `crates/cg`                 | the backend-neutral canvas-graphics vocabulary                                             |
| `crates/htmlcss`            | extracted mature static HTML/CSS/SVG renderer; transitional direct-Skia Web implementation |
| `crates/grida_editor`       | editor core — document working copy, invertible mutations, history, commands               |
| `crates/grida-canvas-wasm`  | WASM bindings + the `@grida/canvas-wasm` npm package (see its `PUBLISHING.md`)             |
| `crates/math2` · `csscascade` · `fonts` | foundations                                                                    |
| `crates/grida_dev`          | dev CLI, benchmarks, reftest tooling                                                       |
| `crates/grida_wpt`          | web-platform-tests harness                                                                 |
| `crates/n2` · `n2-model` · `n2_dev` | the v2 engine family (the `anchor` model): skia-free model crate, resolve→drawlist→paint engine, winit/egui dev shell — promoted from the `model-v2-anchor` branch (gridaco/nothing#9) |
| `crates/websem`             | the Web semantic compiler: an SVG or HTML source → one namespace-aware document → one Stylo cascade → `rframe::Frame`. Owns no document parser and no painter; decodes admitted SVG attribute-value grammars while deciding what the engine will and will not render |
| `crates/rframe`             | the resolved render contract (`Frame`): the visual facts a producer states after resolving its source. Contract-only and backend-free — no document, no cascade, no paint call |
| `crates/animation-sampling` | the time axis: Base or one exact signed-nanosecond Sample, with no ambient clock                        |
| `crates/textlayout`         | the Web family's text resolution oracle ([the text-layout RFD](../docs/wg/feat-paragraph/text-layout.md) at its v6 profile): attributed text + an ordered family and exact static face request + a declared font environment → one immutable resolved layout with exact selected-face identity and explicit source/glyph cluster ranges, or a typed refusal. Owns no font discovery, no render contract, no clock — and is *not* an engine-wide text service **by decision**: the D-M text stage joined low (2026-08-05), so each engine keeps its own text artifact and `rframe` carries no text fact ([the text-stage evidence](../docs/wg/consolidation/n2-join-point.md#the-text-stage-evidence)) |
| `crates/n2_cli`             | `n2` command host for standalone SVG and the first inline SVG in HTML. The pipeline is `websem → rframe → n2`. The [command guide](./crates/n2_cli/README.md) defines viewport sizing, exact-time SVG sampling, and refusal behavior. |
| `archive/model-v2/`                 | the frozen v2 workbench archive (phase papers, experiment verdicts, demo pages); paths inside the frozen papers refer to the pre-promotion layout — see its README's map |
| [`gfbs/`](../gfbs/README.md) | the Grida FlatBuffers schema for `.grida` files and its tooling guide |
| `docs/wg/`                  | the engine's normative working-group specs (canvas, format, research, feat-*) — same-repo  |
| `fixtures/`                 | engine test corpora (see the `fixtures` skill); `fonts/` links to the pinned shared corpus; **`local/` is untracked** — large suites are downloaded per-machine |
| `packages/grida-reftest`    | the reftest diff/score/report npm tooling (run via `pnpm -C packages/grida-reftest exec …`) |
| `third_party/`              | vendored usvg (reference source) + emsdk submodule                                         |
| `bin/`                      | `activate-flatc`, `activate-emsdk` — pinned tool activators                                |

## Current state and caveats

What is true right now, so a session does not infer it from ambition.

- **Two engines are live, on purpose.** `crates/grida` still depends on
  `crates/htmlcss` and still renders Web sources; D-N permitted breaking that
  and the permission was never used. The n2 path (`websem → rframe → n2`) is the
  SVG engine of record for **new** work — `htmlcss` is a frozen semantics donor
  that evolution rungs mine, never extend.
- **The `n2` command is unpublished.** `n2_cli`, `n2-model`, `websem`, and
  `rframe` are all `publish = false`. The frozen v1 wasm package is the shipped
  N2 artifact.
- **There is no n2 WebAssembly target.** `grida-canvas-wasm` binds
  `crates/grida` only. The v2 port is priced work, not an assumption.
- **Taffy is the layout engine — where layout exists.** It sits in `htmlcss`,
  `grida`, and `n2-model` only; the Web-first render path
  (`websem → rframe → n2`) runs no layout of any kind today, and `n2-model`'s
  resolve tier is never called on it. A house-built layout engine is a stated
  goal, not a current fact. The wall that would force it is browser-grade
  intrinsic sizing across a namespace-aware tree — not flex.
- **No conformance score may be produced or inspected.** The FLIP rule is
  unratified ([gridaco/nothing#49](https://github.com/gridaco/nothing/issues/49)).
  A corpus may be described; results may not be scored, aggregated, or presented
  as conformance.
- **The admitted slice has one statement of record** —
  [`crates/n2_cli/README.md`](./crates/n2_cli/README.md). Do not restate it
  elsewhere; link it. The same holds for the v1 capability inventory
  ([`crates/grida/README.md`](./crates/grida/README.md)) and the realtime
  optimization estate ([`docs/wg/feat-2d/optimization.md`](../docs/wg/feat-2d/optimization.md)).
- **Plans are `*.plan.md`** — gitignored scratch, never committed knowledge.
  Durable knowledge lands in `docs/wg/` or a crate README; work items land in
  issues.

## Skills

Agent skills live in `.agents/skills/` (`.claude/skills` symlinks to it).
For N2 performance work, load [`render-perf-n2`](../.agents/skills/render-perf-n2/SKILL.md).
Other engine loops and doctrine include `render-reftest`, `io-svg`,
`io-grida`, `dev-render-htmlcss-feature`, `dev-render-htmlcss-svg-feature`,
`research`, `fixtures`, `docs-wg` — plus craft doctrine carried from grida
(`naming`, `sdk-design`, `sdk-seam`, `etiology`, `pedantic`, `links`,
`oss-standards`, `vision`).

## Link discipline (see the `links` skill)

Engine paths (`n2/crates/`, `gfbs/`, `docs/wg/**`, `fixtures/`) → same-repo
relative. grida-side references → absolute
`https://github.com/gridaco/grida/blob/main/<path>` or `https://grida.co/...`.
**Never** author `https://grida.co/docs/wg/...` links for docs that live here —
grida.co does not publish this repo's wg tree. (This repo's own `www/` docs
app does publish `docs/wg`; `.md`-suffixed relative links resolve there and
on GitHub alike.) `main` only, no SHA pins.

## The freeze contract (v1)

gridaco/grida is frozen on the published `@grida/canvas-wasm@0.91.0-canary.22`.
This repo owns publishing and must never unpublish/deprecate that version.
The `v1-freeze` branch pins the tree that built it, for emergency `canary.N+1`
cuts.

## Provenance

The engine migrated from [gridaco/grida](https://github.com/gridaco/grida) with
its full history (2025→); Grida remains the product monorepo. The v2 family was
promoted from the `model-v2-anchor` research branch
([gridaco/nothing#9](https://github.com/gridaco/nothing/issues/9)); its frozen
workbench record lives in [`archive/model-v2/`](../archive/model-v2/README.md),
and paths inside those frozen papers refer to the pre-promotion layout.

How two engines become one is the **consolidation program** —
[`docs/wg/consolidation/`](../docs/wg/consolidation/index.md). It owns the phases,
the gates, and the owner decision registry (D-C, D-L, D-M, D-N taken; FLIP,
NAME, D-D, D6, D-H, D-G(b), D-J, D-K, D-E/D-I open). Read
[its index](../docs/wg/consolidation/index.md) before program work; the charter
records the *route*, and the current *position* is tracked on
[gridaco/nothing#43](https://github.com/gridaco/nothing/issues/43).

## Where work gets filed

- **This repo (gridaco/nothing)**: engine rendering, the node/document model,
  `.grida` format/schema, engine text/SVG/HTML import, reftests and engine perf,
  `@grida/canvas-wasm` publishing, engine WG specs.
- **[gridaco/grida](https://github.com/gridaco/grida)**: the editor/product, desktop,
  forms/database, SVG editor (TS), platform/billing, and everything user-facing.
- When unsure: file where the fix would land. Cross-repo references are always
  full `gridaco/<repo>#N` form — never bare `#N`.
