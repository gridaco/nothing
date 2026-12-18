# libnothing

Author a scene in memory. Keep handles for revisions, then capture a drawing
with `scene.freeze()`. Each capture owns its bytes. Save `drawing.ncf()` as
a `.nothing` file and use [N4](../n4/README.md) to validate or render it.

[Choose an operation](#what-each-package-covers) · [Python guide](python/README.md)
· [JavaScript and TypeScript guide](js/README.md) · [Contributor checks](#where-to-make-a-change)

## Make a first cut and a revision

Both packages here are private development builds. Use this checkout for
the examples. Each script moves a light across a shot, then shortens its
travel from 112 to 72 units over the same 12 frames. Run either example
in a fresh folder to keep both versions.

### [Python 3.11+](python/README.md)

From a fresh environment at the repository root, run
`python -m pip install ./sdk/python`. For a complete short film,
`python -m nothing` prints a runnable script.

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

### [JavaScript and TypeScript](js/README.md)

In `sdk/js` with Node 24+, run `npm ci` and `npm test`. Create an empty
directory inside `sdk/js`, save the following as `light.mjs` there and
run `node light.mjs` from that directory. Node can then resolve the
checkout's own package by name.

```js
import { writeFileSync } from 'node:fs';
import { Scene } from 'libnothing';

const scene = new Scene(160, 90, { fps: 24 });
const light = scene.group({ at: [24, 45] });
light.circle({ at: [0, 0], r: 6, fill: '#FF8054FF' });
const travel = light.x.linear([[0, 24], [12, 136]], { fill: 'freeze' });
const first = scene.freeze();
travel.setKey({ frame: 12, value: 96 });
const revised = scene.freeze();

writeFileSync('first.nothing', first.ncf());
writeFileSync('revised.nothing', revised.ncf());
```

Run `n4 check first.nothing` and `n4 check revised.nothing` with a matching
CLI. At frame 6, the centre of the light should be at x = 80 in the first
take and x = 60 in the revision. The track's `fill` keeps the light at
its destination on frame 12. The scene's `freeze()` captures the authored
drawing so the first take still ends at x = 136.

## What each package covers

The [capability matrix](parity/capabilities.md) defines the internal
authoring profiles, shared edits and evidence for native playback.
Use the [audit](parity/README.md#check-the-capability-matrix) to look up
the files behind an individual NCF field, track or morph target.

| Task | Entry point |
| --- | --- |
| Author shapes, motion, reusable actions and linked shots | `nothing` in Python and `libnothing` in JavaScript. The [shared cases](parity/README.md) exercise a subset in both languages. |
| Crop, move, slip or replace one placement | [Python](python/README.md#edit-one-placement) and [JavaScript](js/README.md#revise-one-use-of-a-source) share linked sequences and checked shots. Python also covers timeline rows, inline sequences and timed mattes. |
| Author rigs, brushes, typography and film timelines, inspect and deliver projects | [Python guide](python/README.md) and [examples](python/examples/README.md). See [NCF coverage](python/parity/README.md) for the limits. |
| Edit a saved source with native validation and stale-write protection | Python `from nothing.editor import Project`. Requires the N4 CLI and POSIX locking for writes. |
| Locate a packaged native host or embed the editor | JavaScript `libnothing/runtime` and the separate [N4 editor kit](../n4/web/editor-kit/README.md). |

The writers use native language types and share the [NCF contract](../ncf/spec/README.md).
Authoring needs no native runtime. Opening or rendering a saved document
can require a particular reader, fonts or assets.

### Moving from the earlier packages

For an existing [N4 0.9.9](../n4/CHANGELOG.md#099) integration, use
`from nothing.editor import Project` in place of `from n4 import Project`.
The minimum Python version is now 3.11. In JavaScript move
`resolveRuntime` to `import { resolveRuntime } from 'libnothing/runtime'`.
The root export is for authoring. These import changes require no edits
to a saved film.

## Where to make a change

| Change | Owner and first check |
| --- | --- |
| Python authoring, helpers or editing | [Source](python/src/nothing/) and [unit tests](python/tests/). Test the installed package to catch missing files or imports. |
| JavaScript behavior or TypeScript signatures | [Source](js/src/) and [consumer tests](js/test/). Run `npm test` in `sdk/js` to build, type-check and exercise the runtime calls. |
| NCF coverage or a shared edit | [Python inventory](python/parity/README.md) and [shared parity](parity/README.md). Check each writer against an independent expected result. |
| A consumer regression | Keep the smallest repeatable edit, refusal and retry in the [development harness](python/harness/README.md). Use [experiments](python/experiments/) for larger comparisons. |
| Native evaluation or playback | Follow [N4 test selection](../n4/docs/tests.md). Check the affected frame, sound or seek separately from file validation. |
| A support decision | Update the [review record](../n4/wg/sdk-harness/domain-ledger.md#how-to-update-this-file). Keep [open questions](../n4/wg/todos/sdk.md) and [release policy](../n4/RELEASING.md#libnothing-and-the-n4-version) with N4. |

For a portable pass, use a fresh Python 3.11+ environment and Node 24+
at the repository root. Leave `N4_BIN` and `SDK_PICTURES` unset.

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

The [harness options](python/harness/README.md) add native motion, Metal
and preview comparisons. No private film or historical wheel is required.
