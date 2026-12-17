# N4 command line

The `n4` executable initializes and validates projects, inspects artwork, renders frames, exports movies and serves headless edit requests. From `n4/`, run `just host-native` to build it with editor support, then try

```sh
target/debug/n4 init /path/to/new-film
target/debug/n4 check /path/to/new-film
target/debug/n4 check examples/route-card
target/debug/n4 inspect examples/route-card --placement 'V2:route.nothing@52'
target/debug/n4 --help
```

`n4 init <directory>` creates a 4.5-second teaser with a focus pull, a motion study grid, an editable word, a bouncing period, and a muted tap. The initializer can create the destination directory and preserves existing files. The generated film opens in the viewer and includes local instructions for editing it. [Starter film](../templates/blank/README.md) · [Authoring skill](../skills/n4-film/SKILL.md)

`read-detail PROJECT --detail ID` returns `{"source": ...}` with the exact authored text. `patch-detail` reads pending source from stdin and returns the same shape with one attribute patched. Use the project-relative scene path for `ID`. Element indexes count XML element children from zero. A patch preserves the rest of the source. `check PROJECT --detail ID` checks a pending scene supplied on stdin.

```sh
target/debug/n4 patch-detail examples/route-card --detail route.nothing \
  --element 0,4,1,1,0 --attribute color --value '#F5B8FF80' \
  < examples/route-card/route.nothing
```

Use the returned source or the [Python SDK](../../sdk/python/README.md) to publish a file. The scene source carries the exact frame and second key addresses. `inspect --placement` reports the selected occurrence and its shared definition. The inspection JSON repeats the full path at each layer, so it shows the first 256 layers of each branch. The last visible layer's `info` reports any omitted descendants. The editor can still open the scene, and validation and rendering use the full tree.

`render`, `thumbnail`, and `export` use best-effort rendering. Successful
results can include structured diagnostics, and the CLI prints a summary to
stderr. Use `--strict` to fail if the requested sample needs a substituted
painter, a substitute for a missing font family, or a missing-glyph mark.
Use `fonts` to inspect missing families across a project before rendering.
[Render policy](../spec/render-requests.md#render-policy-and-diagnostics)

The [command definitions](src/main.rs) live here. The [engine manifest](../engine/Cargo.toml) declares the binary and its features. The authoring references cover the project folder and timeline syntax. The editor control API defines the newline-delimited requests and replies. [Project guide](../format/spec/project-format.md) · [Timeline specification](../../timeline/spec/README.md) · [Editor control API](../spec/editor-session.md#control-api) · [CLI editor tests](../engine/tests/ncf_cutover.rs)
