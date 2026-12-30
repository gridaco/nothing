# Nothing command line

The `nothing` executable initializes and validates projects, inspects artwork, renders frames, exports movies and serves headless edit requests. From `runtime/`, run `just host-native` to build it with editor support, then try

```sh
target/debug/nothing init /path/to/new-film
target/debug/nothing check /path/to/new-film
target/debug/nothing check examples/route-card
target/debug/nothing inspect examples/route-card --placement 'V2:route.nothing@52'
target/debug/nothing --help
```

[Source quickstart](https://nothing.graphics/docs/quickstart)

For the [3D studio trial](../spec/spatial-trial.md), use
`nothing render examples/recorder/studio/main.nothing --frames 59 --final --out /tmp/recorder-59`
from `runtime/` with a new output directory. The Apple silicon package uses
[N3](../adapters/n3/README.md). Look for `render.fidelity` equal to `final`
and `trace.graphics.n3_final` equal to one in `receipt.json`. Without
`--final`, an uncached studio gives a Draft with `trace.graphics.n3_live` equal to one. Movie export requires Final
and fails if the selected renderer cannot finish.

`nothing init <directory>` creates a 4.5-second teaser with a focus pull, a motion study grid, an editable word, a bouncing period, and a muted tap. The initializer can create the destination directory and preserves existing files. The generated film opens in the viewer and includes local instructions for editing it. [Starter film](../templates/blank/README.md) · [Authoring skill](../skills/nothing-film/SKILL.md)

`read-detail PROJECT --detail ID` returns `{"source": ...}` with the exact authored text. `patch-detail` reads pending source from stdin and returns the same shape with one attribute patched. Use the project-relative scene path for `ID`. Element indexes count XML element children from zero. A patch preserves the rest of the source. `check PROJECT --detail ID` checks a pending scene supplied on stdin.

```sh
target/debug/nothing patch-detail examples/route-card --detail route.nothing \
  --element 0,4,1,1,0 --attribute color --value '#F5B8FF80' \
  < examples/route-card/route.nothing
```

Use the returned source or the [Python SDK](../../sdk/python/README.md) to publish a file. The scene source carries the exact frame and second key addresses. `inspect --placement` reports the selected occurrence and its shared definition. The inspection JSON repeats the full path at each layer, so it shows the first 256 layers of each branch. The last visible layer's `info` reports any omitted descendants. The editor can still open the scene, and validation and rendering use the full tree.

`render`, `thumbnail`, and `export` use best-effort rendering. Successful
results can include structured diagnostics, and the CLI prints a summary to
stderr. Use `--strict` to fail if the requested sample needs a substitute
for a missing font family, or a missing-glyph mark. A scene can link
[shaders](../../ncf/spec/filters.md#shaders), which are programs. These
commands and `editor` run them only with `--allow-shaders`, so add it for a
project that you trust. Without it, `render`, `thumbnail` and `export` stop
before the first frame if any scene of the project links one. `check` and
`inspect` run nothing.

A shader that takes too long is refused with its file and line, because a
graphics card that is kept busy restarts for every open program. The engine
counts steps. A line such as `x = x * 1.5;` takes 8, a turn of a loop 24 and a
call of `source` 256. One point may take 524,288, which a loop with one call of
`source` reaches after about 1,700 turns. Stay far below that. A finished pixel
asks for up to 65 points, so that edges the shader draws come out smooth. If all
of them would take more than that number together, it asks for fewer, and the
edges get rougher. In such a loop that begins at about 25 turns. `render` writes
the time of each frame into `receipt.json`, as `compose_us` in microseconds.

Use `inspect PROJECT --check-inputs` for a handoff or an input audit.
It runs CPU asset checks and adds an `inputs` array to the full inspection.
These are absolute paths observed by the loader, including nested artwork,
media and present project font files. They can include aliases or paths
outside the opened folder. Check them against the intended delivery root.
Inspect each independent edit and cover separately. Unreferenced files,
installed fonts and the contents of opaque external formats require separate
accounting. Omit this flag for a single `--placement` or before sharing
inspection JSON that should omit local input paths.

Use `fonts` to inspect missing families across a project before rendering.
[Render policy](../spec/render-requests.md#render-policy-and-diagnostics)

The [command definitions](src/main.rs) live here. The [engine manifest](../engine/Cargo.toml) declares the binary and its features. The authoring references cover the project folder and timeline syntax. The editor control API defines the newline-delimited requests and replies. [Project guide](../format/spec/project-format.md) · [Timeline specification](../../timeline/spec/README.md) · [Editor control API](../spec/editor-session.md#control-api) · [CLI editor tests](../engine/tests/ncf_cutover.rs)

## Measure one line (experimental)

Build the checkout CLI as above and check for `measure-text` in `nothing --help`.
Supply plain UTF-8 on stdin. Use `printf` to preserve spaces and omit the final newline.

```sh
printf '%s' 'AV office' | target/debug/nothing measure-text --font-family 'Helvetica Neue' --font-size 48
```

The JSON object contains the line's total horizontal `advance` and an ordered
`clusters` array. Each entry gives a half-open UTF-8 byte range `[start, end)`,
the slice's start `x` from the left edge of the line, and its `advance` to
the next start or the end of the line. Distances include horizontal kerning
and use local scene units. For separate [NCF text](../../ncf/spec/text.md)
shapes, place each exact slice at the original baseline and add its `x` to the
line's left edge. Keep the start anchor. Use the reported positions even if
an isolated letter would advance farther. Spaces consume distance, and a
ligature may cover several letters.

Use `--entry` to measure a line before placing it in a project. Choose the
entry you will open for rendering, even when the text lives in a linked
scene elsewhere. For example, if the edit binds `Caption Sans` to a bundled
face, measure the title in that edit's font collection.

```sh
printf '%s' 'Double Cherry' | target/debug/nothing measure-text --entry /path/to/edit \
  --font-family 'Caption Sans' --font-size 42 --font-weight 900
```

Supply a project folder containing `composition.timeline`, that index file,
or an existing standalone `.nothing` file. Nothing reads the [font bindings](../format/spec/project-format.md#font-resolution)
beside the entry. A present manifest defines the entire collection.
A broken binding fails the query. With no manifest, or when you omit
`--entry`, Nothing uses installed fonts. The command checks the entry path and
loads its fonts without parsing the film or opening media. Use `nothing check`
to validate the project. Remeasure if the fonts or bindings change.

Use the same fonts and Nothing build for measurement and drawing. This command
takes a positive em size and an optional `--font-weight` from 1 through
1000 (default 400). It uses Nothing's nearest weight within the family.
It accepts one nonempty, unwrapped LTR
line of printable ASCII, Latin characters and combining diacritics
(U+0300–036F except U+034F).

The command exits with an error on unsupported input, unavailable families,
fallback, missing outlines for ink, nonpositive cluster advances or a split
grapheme. It also reshapes each slice alone and rejects a change to glyphs
or their positions. This check applies to individual slices. To move a word,
group its slices without reshaping them. Separate paints can still composite
differently where glyphs overlap.
