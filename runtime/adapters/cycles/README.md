# Nothing spatial adapter for Cycles

Nothing translates its evaluated spatial meshes, material slots, and part poses
into render requests for [cycles-rs](../../../libs/cycles-rs/README.md).
Nothing selects which frame to trace, composites the result, and admits completed
pictures to its Final cache.

## Run Recorder

On Apple Silicon macOS, provision [OpenUSD](../openusd/PROFILE.md#local-sdk-and-tests)
and the [Cycles bundle](../../../libs/cycles-rs/README.md#build-and-render).
Use [Recorder](../../examples/recorder/README.md) to exercise progressive
preview and Final through Nothing. [Aperture](../../examples/aperture/README.md)
is the minimal still. The native host and headless CLI both use the same
renderer.

## Qualify the integration

From `runtime/`, run the material translation test and the Recorder test with a
fresh Final store. The Recorder test requires the OpenUSD and Cycles bundles
and a Metal device. Set `LIBRARY_PATH="$(sdl2-config --prefix)/lib"` when SDL
comes from Homebrew.

```sh
cargo test --locked -p nothing-spatial-cycles --features cycles-rs/require-sdk --test bridge
NOTHING_3D=cycles NOTHING_FINAL_STORE="$(mktemp -d)" cargo test --locked -p nothing-engine \
  --features cycles,host-audio --test spatial_studio -- --ignored --nocapture
```

The [headless calibration example](examples/spike/main.rs) checks spatial
lights, cameras, textures, and comparison with the wgpu renderer. After
provisioning both bundles, build and run it from `runtime/`.

```sh
cargo build --locked --release -p nothing-spatial-cycles --example spike
./target/release/examples/spike calib --device METAL
./target/release/examples/spike textures
```

The Field Unit qualification records the earlier spatial authoring workflow.
Historical qualification script (`39af076a:adapters/cycles/tools/qualify.py`) ·
[Historical qualification receipt](verification/macos-arm64.json) ·
[Path-traced Final design](../../wg/rfcs/0009-path-traced-final.md)
