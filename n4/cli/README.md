# N4 command line

The `n4` executable validates projects, inspects artwork, renders frames, exports movies and serves headless edit requests. From the repository root, run `just host-native` to build it with editor support, then try

```sh
target/debug/n4 validate examples/signal-atlas
target/debug/n4 --help
```

The [command definitions](src/main.rs) live here. The [engine manifest](../engine/Cargo.toml) declares the binary and its features. Use the [authoring format](../format/spec/project-format.md) for file semantics and the [editor control API](../spec/editor-session.md#control-api) for newline-delimited requests and replies. [CLI editor tests](../engine/tests/editor_cli.rs)
