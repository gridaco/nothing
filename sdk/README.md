# libnothing

`libnothing` is the authoring SDK for Nothing. Author a scene in memory,
keep handles for revisions, and capture a drawing with `scene.freeze()`.
Each capture owns its bytes. Save `drawing.ncf()` as a `.nothing` file. With
the matching [native runtime](../runtime/README.md), validate and render the saved
scene on its own or place it on a film's [`.timeline`](../timeline/spec/README.md).

Install it with `python -m pip install libnothing` or `npm install libnothing`.
The [SDK manual](https://nothing.graphics/docs/sdk) has guides, a cookbook and
the API reference. The [quickstart](https://nothing.graphics/docs/quickstart)
builds the CLI that checks and renders saved scenes.

[Choose an operation](#what-each-package-covers) · [Python guide](python/README.md)
· [JavaScript and TypeScript guide](js/README.md) · [Verify a checkout](#verify-a-checkout)
· [Where to make a change](#where-to-make-a-change)
· [Decisions and backlog](TODO.md)

## Make a first cut and a revision

Each script moves a light across a shot, then shortens its
travel from 112 to 72 units over the same 12 frames. Run either example
in a fresh folder to keep both versions.

### [Python 3.11+](python/README.md)

In a fresh environment, run `python -m pip install libnothing`. Save
the following as `main.py` and run `python main.py`. For a complete short film,
`python -m nothing` prints a runnable script.

<!-- first-cut python -->

```python
from pathlib import Path

import nothing as n

scene = n.Scene(160, 90, fps=24)
light = scene.group(at=(24, 45))
light.circle(at=(0, 0), r=6, fill="#FF8054FF")
travel = light.x.linear([(0, 24), (12, 136)], fill="freeze")
first = scene.freeze()
travel.set_key(frame=12, value=96)
revised = scene.freeze()

Path("first.nothing").write_bytes(first.ncf())
Path("revised.nothing").write_bytes(revised.ncf())
```

<!-- /first-cut python -->

### [TypeScript](js/README.md)

With Node 24+, run `npm init -y`, `npm pkg set type=module` and
`npm install libnothing` in an empty folder. Save the following as
`main.ts` and run `node main.ts`.

<!-- first-cut typescript -->

```typescript
import { writeFileSync } from 'node:fs';
import { Scene, type Track } from 'libnothing';

const scene = new Scene(160, 90, { fps: 24 });
const light = scene.group({ at: [24, 45] });
light.circle({ at: [0, 0], r: 6, fill: '#FF8054FF' });
const travel: Track<number> = light.x.linear(
  [[0, 24], [12, 136]], { fill: 'freeze' },
);
const first = scene.freeze();
travel.setKey({ frame: 12, value: 96 });
const revised = scene.freeze();

writeFileSync('first.nothing', first.ncf());
writeFileSync('revised.nothing', revised.ncf());
```

<!-- /first-cut typescript -->

Run `nothing check first.nothing` and `nothing check revised.nothing` with a matching
CLI. Compare the center of the light in both takes. The track's `fill`
keeps the light at its destination on frame 12. The scene's `freeze()`
preserves the first take through the edit.

<!-- first-cut results -->

| Frame | First take · x | Revised take · x |
| ---: | ---: | ---: |
| 0 | 24 | 24 |
| 6 | 80 | 60 |
| 12 | 136 | 96 |

<!-- /first-cut results -->

## What each package covers

The [capability matrix](parity/capabilities.md) defines each
writer's authoring profile, shared edits and evidence for native playback.
Use the [audit](parity/README.md#check-the-capability-matrix) to look up
the files behind an individual NCF field, track or morph target.

| Task | Entry point |
| --- | --- |
| Author shapes, motion, reusable actions and linked shots | `nothing` in Python and `libnothing` in JavaScript. The [shared cases](parity/README.md) exercise a subset in both languages. |
| Crop, move, slip or replace one placement | [Python](python/README.md#edit-one-placement) and [JavaScript](js/README.md#revise-one-use-of-a-source) share linked sequences and checked shots. Python also covers timeline rows, inline sequences and timed mattes. |
| Repaint a layer or the finished picture with your own WGSL function (provisional) | `shader` in [Python](python/README.md#repaint-a-picture-with-your-own-shader-provisional) and [JavaScript](js/README.md#repaint-a-picture-with-your-own-shader). The [format](../ncf/spec/filters.md#shaders) owns the rules for the file. |
| Author rigs, brushes, typography and film timelines, inspect and deliver projects | [Python guide](python/README.md) and [examples](python/examples/README.md). See [NCF coverage](python/parity/README.md) for the limits. |
| Edit a saved source with native validation and stale-write protection | Python `from nothing.editor import Project`. Requires the Nothing CLI and POSIX locking for writes. |
| Locate a packaged native host or embed the editor | JavaScript `libnothing/runtime` and the separate [Nothing editor kit](../runtime/web/editor-kit/README.md). |

The writers use native language types and share the [NCF contract](../ncf/spec/README.md).
Authoring needs no native runtime. Opening or rendering a saved document
can require a particular reader, fonts or assets.

### Locate the native runtime

Use `from nothing.editor import Project` with Python 3.11 or newer.
`Project.open(..., executable=...)` selects an explicit CLI. Otherwise it
uses `NOTHING_BIN` or finds `nothing` on `PATH`.

An installed JavaScript distribution locates `nothing-host` through
`import { resolveRuntime, type NativeRuntime } from 'libnothing/runtime'`.
The root export is for authoring. For work from source, use a CLI and worker
built from this checkout. [Native setup](#build-the-native-runtime-for-sdk-checks)

## Where to make a change

| Change | Owner and first check |
| --- | --- |
| Documentation and runnable examples | Follow the [documentation doctrine](DOCUMENTATION.md) and [preview the manual](tools/README.md). Run `node sdk/tools/docs.mjs check` at the root for example checks and [API coverage](tools/README.md#review-api-coverage). |
| Python authoring, helpers or editing | [Source](python/src/nothing/) and [unit tests](python/tests/). Test the installed package to catch missing files or imports. |
| JavaScript behavior or TypeScript signatures | [Source](js/src/) and [consumer tests](js/test/). Run `npm test` in `sdk/js` to build, type-check and exercise the runtime calls. |
| NCF coverage or a shared edit | [Python inventory](python/parity/README.md) and [shared parity](parity/README.md). Check each writer against an independent expected result. |
| A consumer regression | Keep the smallest repeatable edit, refusal and retry in the [development harness](python/harness/README.md). Use [experiments](python/experiments/) for larger comparisons. |
| Native evaluation or playback | Follow [Native test selection](../runtime/docs/tests.md). Check the affected frame, sound or seek separately from file validation. |
| A support decision | Update the [review record](../runtime/wg/sdk-harness/domain-ledger.md#how-to-update-this-file). Track [open decisions](TODO.md) here. See the [native release policy](../runtime/RELEASING.md#libnothing-and-the-runtime-version). |

## Verify a checkout

To run a script against this source, install Python with
`python -m pip install ./sdk/python`. For TypeScript, run `npm ci` and
`npm run build` in `sdk/js`, then keep the script in a folder inside `sdk/js`
so Node resolves the local package by name.

For a portable pass, use a fresh Python 3.11+ environment and Node 24+
at the repository root. Leave `NOTHING_BIN` and `SDK_PICTURES` unset.

```sh
python -m pip install --no-deps ./sdk/python
npm ci --ignore-scripts --prefix ncf/tools/reference
npm ci --ignore-scripts --prefix sdk/js
npm test --prefix sdk/js
python -IB -m unittest discover -s sdk/python/tests
python -IB sdk/python/harness/check.py
python -IB -m unittest discover -s sdk/python/parity
python -IB -m unittest discover -s sdk/parity
python -IB sdk/parity/matrix.py
python -IB sdk/parity/check.py
```

These checks need no private film, historical wheel or native build.
The [four paired edits](parity/README.md) have independent expectations.
Without a CLI override, Python skips native cases and the matrix reports
`Native reader: unchecked`.

For the [manual](tools/README.md), install uv 0.14.0 and Python 3.12,
then run `node sdk/tools/docs.mjs check`. The default checks the examples
against freshly installed packages.


### Build the native runtime for SDK checks

On a Mac with Apple silicon, install the [native prerequisites](../runtime/README.md#run-the-first-film).
Stay in this checkout. From its root, initialize the pinned shared fixtures
and build the release CLI. The first-film demo uses a debug build.

```sh
git submodule update --init --checkout third_party/externals/fixtures
bin/check-fixtures
(cd runtime && just host-bin release)
export NOTHING_BIN="$PWD/runtime/target/release/nothing"
export PATH="$PWD/runtime/target/release:$PATH"
```

The tests use `NOTHING_BIN`. The [film examples](python/examples/README.md)
also call `nothing` by name. In the same shell, after the portable setup above,
check reader acceptance, then compare rendered frames in both writers
and the manual.

```sh
python -IB sdk/parity/matrix.py --nothing "$NOTHING_BIN"
SDK_PICTURES=1 python -IB -m unittest discover -s sdk/parity
SDK_PICTURES=1 node sdk/tools/docs.mjs check
```

See the [development harness](python/harness/README.md) for motion, Metal
and standalone preview comparisons. The [SDK backlog](TODO.md#active)
records the remaining platform and distribution checks.
