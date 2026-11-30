# N4 command line

The `n4` executable initializes and validates projects, inspects artwork, renders frames, exports movies and serves headless edit requests. From the repository root, run `just host-native` to build it with editor support, then try

```sh
target/debug/n4 init /path/to/new-film
target/debug/n4 validate /path/to/new-film
target/debug/n4 validate examples/signal-atlas
target/debug/n4 --help
```

`n4 init <directory>` creates a film from the bundled [blank template](../templates/blank/) and [authoring skill](../skills/n4-film/SKILL.md). The initializer can create the destination directory and preserves existing files. The generated film opens in the viewer and includes local instructions for editing it.

The [command definitions](src/main.rs) live here. The [engine manifest](../engine/Cargo.toml) declares the binary and its features. Use the [authoring format](../format/spec/project-format.md) for file semantics and the [editor control API](../spec/editor-session.md#control-api) for newline-delimited requests and replies. [CLI editor tests](../engine/tests/editor_cli.rs)
