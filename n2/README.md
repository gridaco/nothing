# N2

N2 is the Rust workspace for Web rendering, 2D engine development, and Grida
Canvas WASM compatibility. It carries the repository's original Web rendering
work. [Repository move](https://github.com/gridaco/nothing/pull/151)

The unpublished `n2` command renders standalone SVG or the first inline SVG
in HTML to PNG. The `n2` Rust crate paints the resolved frames. Nothing's
native engine lives in the [N4 workspace](../n4/README.md).

The renderer and its tools previously used the `n0` name. The `.n0.xml`
extension still identifies the same authored format.

## The Web renderer

The Web renderer is embeddable, deterministic, and designed for editing.

| Excluded browser features | What the renderer gains                                            |
| ------------------------- | ------------------------------------------------------------------ |
| scripting                 | determinism — same input, same declared time, same bytes           |
| navigation & network      | one binary, no sandbox, no headless flags, no 200MB download       |
| the user-agent surface    | a small attack surface and a core you can embed                    |
| an ambient clock          | frame-exact animation — dropped frames are structurally impossible |

## What it's for

- **Deterministic Web rendering.** SVG and HTML/CSS to exact pixels — in CI, in
  a container, on a machine that will never have a browser. Same input, same
  declared time, same bytes.
- **Animation as exact time.** A source compiles once and is sampled at a
  declared signed-nanosecond instant. An exported sequence has no frame to drop.
- **Realtime on heavy documents.** 60+ fps where an entire page is one frame
  inside an infinite canvas — panning, zooming, editing.
- **Layout we own.** Browser-grade layout is where general-purpose layout
  libraries stop. Taffy carries flex until it doesn't.
- **One engine, everywhere.** Native and WebAssembly, single-threaded — no
  worker threads to hide behind.

## The pipeline

One document, one cascade, one compiler, one contract, one kernel.

```text
source bytes  (.svg | .html)
    → one namespace-aware document        csscascade
    → one Stylo cascade                   csscascade
    → effective values: Base | Sample t   websem
    → rframe::Frame                       websem
    → resolve → drawlist → paint          n2
```

Each stage owns one decision. `csscascade` resolves values and decides no
meaning; `websem` decides what will and will not render, and never touches a
canvas; `rframe` is a vocabulary whose value is what it _cannot_ express; `n2`
decides how to get pixels, never what they mean.

Two pieces are borrowed on purpose. The cascade is **Stylo** — Firefox's style
engine, pinned to an upstream revision, not a CSS subset written here. The
rasterizer is **Skia** — the same one Chromium rasterizes with, which is much of
why byte-exact comparison against a Chromium bake is a reasonable bar at all.
n2 is the architecture between them: it owns resolution, the drawlist, damage,
caching, and time. It owns no cascade and no rasterizer.

## Declared holes, never guessed pixels

Run these examples from the repository root.

The engine refuses loudly, or it names the hole. It never guesses.

```sh
# Best effort writes the PNG and reports each skipped circle.
cargo run --manifest-path n2/Cargo.toml -q -p n2_cli --bin n2 -- \
  fixtures/web-first/unsupported/svg-geometry-unit-values.svg out.png 64x64

# Strict mode exits with an error at the first unsupported geometry unit.
cargo run --manifest-path n2/Cargo.toml -q -p n2_cli --bin n2 -- \
  fixtures/web-first/unsupported/svg-geometry-unit-values.svg out.png 64x64 --strict
```

Where nothing degrades, the two admissions are frame-identical, and a law
checks that across the whole corpus.

```sh
# a whole composition — containers, curves, strokes, one animated rect —
# rendered at its authored state, and at exactly one second
cargo run --manifest-path n2/Cargo.toml -p n2_cli --bin n2 -- \
  fixtures/web-first/animation/svg-scene-cub-animation.svg cub.png 96x96
cargo run --manifest-path n2/Cargo.toml -p n2_cli --bin n2 -- \
  fixtures/web-first/animation/svg-scene-cub-animation.svg cub-1s.png 96x96 \
  --time-ns 1000000000
```

## Renderer support

The [command guide](./crates/n2_cli/README.md) defines the admitted Web
features and refusal behavior. [Fixture status](../fixtures/web-first/STATUS.md)
lists the current Chromium-baked cells and named refusals.

An early oracle snapshot contained 77 Chromium-baked cells and 10 sampled
frames. Six curved cells carried declared tolerances confined to the weighted
rational conic. The other cells were byte-exact. The fixture counts describe
individual cases, and FLIP remains unratified.

Run `n2` from a clone. The Grida Canvas WASM compatibility package is subject
to the [v1 freeze](./AGENTS.md#the-freeze-contract-v1).
[Contributor setup](../docs/contributing/setup.md)

## One pipeline

2D has no perceptual slack: a 40px icon is either right or visibly wrong, and no
level-of-detail trick hides it. So there is no fast renderer beside an exact one.
Static is the same pipeline with an empty temporal input set — no camera delta,
no previous frame, no dirty set. Realtime is the same pipeline allowed to reuse.

> Modes may differ in **when and at what quality** they paint — never in **what
> things mean**.

The architecture that makes realtime possible ships from day one; the
optimizations it needs ship only once measured. So the sockets ship empty:
`DirtyClass` classifies every operation's invalidation in `n2-model`, and the
engine references it exactly zero times. It full-resolves every frame until
correctness has earned the right to reuse.

## The laws

- **Never a silent wrong pixel.** Refuse, or name the hole.
- **A module's identity is what it refuses**, and the refusal has a guarding
  test. `rframe` cannot express a gradient. `animation-sampling` owns no clock.
  `n2_cli` is architecturally forbidden from calling the renderer it replaced.
- **Reuse ≡ fresh.** Any frame produced with reuse is byte-identical to the same
  frame produced from scratch.
- **The oracle is external.** Chromium, or declared consensus. Never this
  engine's other half. Stylo bounds what can be _supported_; a gap there is a
  declared hole, never a wrong pixel.

## Why the Web first

The destination is n2's own source language — SVG with layout, reimagined. It
is deliberately not being built yet.

The Web is the only 2D graphics specification that is frozen, adversarially
tested, and ships with a free executable oracle. A custom format has none of
that. On the Web path every correctness question has an answer before anyone has
an opinion — and the cascade, layout, paint, text, and animation built to satisfy
it are the same ones the format will stand on.

The format is not deprioritized. It is waiting for a bar that can grade it.

## Also in this tree

**A second engine.** [`crates/grida`](./crates/grida/README.md) is the mature
v1: 19 node types, gradients, image filters, shadows, masks, PDF and SVG export,
and a realtime estate benchmarked to 135K-node documents. It ships
as `@grida/canvas-wasm` and is frozen there. It is being succeeded, not
extended — its know-how migrates into n2 through contracts, never by copying,
and the measurements in
[`docs/wg/feat-2d/optimization.md`](../docs/wg/feat-2d/optimization.md) are the
best existing description of what a realtime 2D engine actually needs.

**Two custom formats, parked.** `.grida` (the v1 FlatBuffers binary) is frozen
and read-only. `.n0.xml` (the authored source language) builds and is tested,
and is deliberately not being expanded. Both are waiting on the same thing: a
foundation proven against an oracle that can grade it.

[`.nothing`](../ncf/README.md) is the canonical text scene format under
review. Its Level 1 specification has a standalone SVG previewer.

## Workspace

The Web path — `csscascade` → `websem` → `rframe` → `n2`:

| crate                                                                     |                                                              |
| ------------------------------------------------------------------------- | ------------------------------------------------------------ |
| [`csscascade`](./crates/csscascade/README.md)                             | the Stylo bridge — one namespace-aware document, one cascade |
| [`websem`](./crates/websem/README.md)                                     | the Web semantic compiler — what will and will not render    |
| [`rframe`](./crates/rframe/README.md)                                     | the resolved render contract — backend-free, provisional     |
| [`animation-sampling`](./crates/animation-sampling/README.md)             | the time axis — no ambient clock                             |
| [`n2`](./crates/n2/README.md) · [`n2-model`](./crates/n2-model/README.md) | the engine, and its skia-free model                          |
| [`n2_cli`](./crates/n2_cli/README.md)                                     | the `n2` Web command                                         |

The v1 engine and its satellites: `grida`, `htmlcss`, `cg`, `grida_editor`,
`grida-canvas-wasm`, `grida_dev`, `grida_wpt`. Foundations: `math2`, `fonts`.
The full map is in [AGENTS.md](./AGENTS.md).

## Docs

[`docs/wg/`](../docs/wg/index.md) is the engine's working group — normative
specifications, domain studies, and research, including 41 documents on
Chromium's rendering architecture. Start at
[the consolidation program](../docs/wg/consolidation/index.md) for how the two
engines become one.

Rust-first Cargo workspace. Project-authored code is licensed under
[MIT](../LICENSE-MIT) or [Apache-2.0](../LICENSE-APACHE), at your option.
Third-party material remains under its identified notice or license terms,
including the [Skia-derived Web geometry metric](./crates/websem/NOTICE.md).
