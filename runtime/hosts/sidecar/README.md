# Native sidecar

`nothing-host` exposes a Rust session over control and picture pipes to Electron and windowless clients. The sidecar routes requests to the engine and editor. Its public behavior is defined by the [host protocol](../../spec/host-protocol.md) and [editor commands](../../spec/editor-session.md#control-api).

From `runtime/`, run `just watch-project examples/route-card 24` to build the sidecar and observe revision changes at frame 24. `n4-host` remains available for older callers. [Wire client](../../web/editor-kit/src/client/) · [Frame parity check](../../web/editor-kit/test/native-contract.mjs)
