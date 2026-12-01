# Native sidecar

`n4-host` exposes a Rust session over control and picture pipes to Electron and windowless clients. The sidecar routes requests to the engine and editor. Its public behavior is defined by the [host protocol](../../spec/host-protocol.md) and [editor commands](../../spec/editor-session.md#control-api).

From the repository root, run `just watch-project examples/signal-atlas 42` to build the sidecar and observe revision changes at frame 42. [Wire client](../../web/editor-kit/src/client/) · [Frame parity check](../../web/editor-kit/test/native-contract.mjs)
