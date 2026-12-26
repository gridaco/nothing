# Work on the libnothing manual

The website publishes this manual at [/docs/sdk](https://nothing.graphics/docs/sdk).
Run the following commands from the repository root. Use Node 24,
pnpm 11.5.2 and uv 0.14.0 with Python 3.12 available. The [documentation doctrine](../DOCUMENTATION.md)
covers content and evidence.

```sh
uv python install 3.12
npm ci --ignore-scripts --prefix sdk/js
pnpm --dir www install --frozen-lockfile
node sdk/tools/docs.mjs dev
```

Open `/docs/sdk` at the address printed by Next.js. To choose a port,
run `node sdk/tools/docs.mjs dev --port 3461`. Stop with Ctrl-C.
The preview watches prose, example files, borrowed Python sources and SDK
implementation sources. A prose edit refreshes the pages. An example edit
reruns the affected case. A package source edit rebuilds the packages and
reruns all cases. Restart after editing tooling, verifiers or package manifests.

## Make one edit

| Goal | Edit | What updates |
| --- | --- | --- |
| Explain a revision | [Moving-light guide](../docs/guides/first-cut.md) | Guide and plain-text exports |
| Change the moving light | [Python](../docs/examples/first-cut/main.py) or [TypeScript](../docs/examples/first-cut/main.ts) | Language tab, download and checkout README block |
| Revise an expected outcome | [Reviewed positions](../docs/examples/first-cut/expected.json) and the corresponding programs | Results table and independent checks against both writers |
| Explain a call | Its Python docstring or TypeScript declaration comment | Installed help and the generated reference |

The last verified example stays visible if a script fails. Fix the source
reported in the terminal and save again. Use `sync` to refresh tracked files.

## Add a guide

Start with [Station](../docs/guides/station.md). One name connects the
guide, programs and evidence. Use lowercase words separated by hyphens.

1. Write `docs/guides/station.md` under the SDK root. Start the front
   matter with a single-line `title` followed by `description`. Explain
   the request, how to run the edit and one thing it must preserve.
   Optionally list the relevant reference names on a third line, for
   example `calls: Scene.action, Action.play, Play.retime`. Include both
   spellings for language-specific names. The site links the guide and
   the matching entries in both directions. Unknown spellings fail.
2. Put the complete [main.py](../docs/examples/station/main.py) and
   [main.ts](../docs/examples/station/main.ts) in `docs/examples/station/`.
   Each runs in an empty folder with its package installed.
3. Add [expected.json](../docs/examples/station/expected.json) beside
   them. Each row has the same keys. Their order in the first row sets
   the column order. Use numbers or short text. Choose the observations
   independently of what the programs currently emit.
4. Put this link on its own line where the programs should appear.

   ```md
   [Recut the arrival](../examples/station/)
   ```

The site derives navigation, language tabs, downloads, tables and text
exports. Link between guides with ordinary relative Markdown links such
as `[Setup](first-cut.md#set-up-a-folder)`.

For a Python-only program, explain the boundary and put
`{ "language": "python" }` in `example.json` beside `main.py`, as in the
[handoff](../docs/examples/handoff/). For a shared guide with an external
drawing, see the [bird example](../docs/examples/bird-pair/example.json).
Both programs run beside the same unmodified drawing. A new asset needs
an explicit source, redistribution review and inclusion in each consuming
workflow. The guide cannot request arbitrary files from the checkout.

## Reuse a check

The [shared runner](../parity/verify_example.py) checks each writer's
files against the guide's own table. By default it loads
`parity/<guide-name>.py` with hyphens changed to underscores. To reuse
the same observations in another guide, add `example.json` beside that
guide's programs and expected rows.

```json
{ "verify": "first-cut" }
```

For example, keep the moving light's two takes, filenames and frame
addresses. If the shorter move ends at 112 instead of 96, put 68 at
frame 6 in the revised column. The [existing check](../parity/first_cut.py)
will test both programs against those new values. Each writer can fail
independently, even when the files agree with each other.

For a different observation, follow [Station](../parity/station.py).
Declare `WRITERS`, `FRAMES` and `COLUMNS` in display order. Implement
`check(folder, rows)` for one writer and return the named paths to open.
Use `pictures(entries, rows, sample)` for independent frame controls.
The runner owns table validation, per-writer errors, native opening and
repeat sampling with `sample(path, frames, seek=frame)`. Keep negative
tests in the [parity harness](../parity/README.md) and record them in
the [semantic audit](../parity/semantics.md).

## Reuse a Python example

[Peach](../docs/guides/peach.md) explains why the task is Python only.
Its [example.json](../docs/examples/peach/example.json) names the original
script under `python/examples/`, its sibling helpers and the argument lists
for both runs. Put this file beside the expected rows. The verifier receives
one output folder containing both runs.

The site includes the named files in the text export and builds a ZIP with
those same files. Edit [peach.py](../python/examples/peach.py) or
[_short.py](../python/examples/_short.py) in place. Adding a file to the
source folder leaves the download unchanged.

The Python cookbook comes from the [wheel description](../python/README.md).
Edit a recipe there. The [manual builder](docs/manual.mjs) groups sections
by chapter and rewrites links between them. Keep runnable examples in
`python` fences and examples requiring a native setup in `py` fences.
The [distribution test](../python/examples/test_distribution.py) runs
the portable blocks and the starter. The [site smoke check](../../www/scripts/smoke-sdk.mjs)
compares both kinds of block with the delivered text.

## Review API coverage

```sh
node sdk/tools/docs.mjs coverage
node sdk/tools/docs.mjs coverage --base HEAD
node sdk/tools/docs.mjs coverage --base HEAD --json > /tmp/libnothing-api.json
```

`check` prints the totals automatically. `coverage` skips example execution
and shows counts by declaration kind and unexplained exports. Use
`--json` to inspect every name, signature, explanation and reference link.
Only the reviewed extract goes to the site. The comparison report stays
outside the website and the packages.

| Count | What it measures |
| --- | --- |
| Exports | Python `__all__` names in public modules. TypeScript exports of each typed entry point, including type-only names. Runtime imports check the declared JS values. |
| Members | Public members reached through SDK classes and returned handles. An inherited operation can appear on several receivers. A path identifies a receiver, and may need arguments to run. |
| Direct help | Active entries with nonempty installed help or declaration comments. Review accuracy, units and examples separately. |
| Owner notes | Fields and type aliases explained by their defining class or module. The JSON report counts these under `missingHelp` for direct help and separately under `withOwnerNote`. |
| Unexplained | Active entries with neither direct help nor an owner note. |
| Linked | Active entries that resolve to a reference heading or an alias. |
| Reference entries | Distinct headings after grouping shared definitions. A single Python `Sequence.slip` explains the linked and inline handles. |
| Retired | Migration shims such as Python `sequence.trim`. They remain visible for comparison and are excluded from active counts. |

`--base` accepts a local Git revision. Both packages are built separately
at each revision and inspected with the same readers. The report lists
added and removed names, signature changes and help edits. An older base
without the two authoring packages shows an unavailable comparison.
The [portable workflow](../../.github/workflows/check-libnothing-parity.yml)
includes a pull request summary on Python 3.12. To reproduce it locally,
run `node sdk/tools/docs.mjs check --base <base-sha>`.

Review new names in the generated diff. A stale extract, an unexplained
active entry, a missing target or a duplicate spelling fails `check`.
Regeneration cannot promote an operation to public support. Use the
[Python review index](../python/harness/surface.md), [TypeScript consumer
tests](../js/test/) and [behavior checks](../parity/README.md) to decide
what a reader can rely on. A signature alone cannot detect a change in
behavior, such as a different default inside a TypeScript function.

## Extend the reference

The [Python reader](docs/python_api.py) and [TypeScript reader](docs/js-api.mjs)
follow the introductory calls for captures, track edits and timing.
The independent surveys of [Python](docs/python_surface.py) and
[TypeScript](docs/js-surface.mjs) supply the rest of each profile.
Document a Python field or type alias on its own line in the class or
module docstring, for example `width — Width of the measured line in scene units.`
Use the operation's own docstring or declaration comment for a call.

The [reference builder](docs/reference.mjs) assigns each source file to
a topic. Choose a topic when introducing a new file. An addition in an
existing file inherits its topic. Check the public spelling, acquisition
and aliases in the extract. Follow a public call to its returned handle.
For example,
`Scene.sequence` and `Composition.place` both return a handle with `slip`,
but one takes seconds and the other takes whole source frames.

## Before review

```sh
node sdk/tools/docs.mjs sync
node sdk/tools/docs.mjs check
```

Both commands build a wheel and npm archive in temporary directories,
install them offline using the prepared tools and locked dependencies,
run each program and check each displayed `main.ts` file with strict TypeScript.
Set `UV_PYTHON=3.11` to repeat with the minimum supported Python.

- `sync` updates the [API extract](../docs/generated/api.json) and the marked
  sections of the [checkout README](../README.md). Review the diff.
  Author expected results by hand.
- `check` is the default. It also runs the installed Python guide and
  starter and the JavaScript examples in the installed npm README. It
  fails on stale files and leaves the checkout unchanged. The portable
  workflow also tests broken edits such as moving the train's return or
  removing the smile.
- For native admission, use the [native setup](../README.md#build-the-native-runtime-for-sdk-checks)
  to set `NOTHING_BIN` to a CLI built from this checkout.
  On a Metal host, include `SDK_PICTURES=1` to check every guide's
  rendered observations. Examples include static poses, source frames,
  protected shots and repeated requests after a backward seek.

```sh
NOTHING_BIN="$PWD/runtime/target/release/nothing" SDK_PICTURES=1 node sdk/tools/docs.mjs check
```

The [website checks](../../www/README.md#build-the-sdk-manual)
verify the built pages and downloads. Merging to `main` deploys the manual.
Package publication follows the [release guide](../../runtime/RELEASING.md).
