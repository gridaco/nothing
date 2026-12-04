# N4 spatial adapter for Cycles

N4 translates its evaluated spatial meshes, material slots, and part poses
into render requests for [cycles-rs](../../../libs/cycles-rs/README.md).
N4 selects which frame to trace, composites the result, and admits completed
pictures to its Final cache.

## Provision

On Apple Silicon macOS, provision [OpenUSD](../openusd/PROFILE.md#local-sdk-and-tests)
and the [Cycles bundle](../../../libs/cycles-rs/README.md#build-and-render).
From `n4/`, build the headless CLI with its optional Cycles feature.

```sh
../libs/cycles-rs/tools/provision.sh
cargo build --locked --release -p n4-engine --features cycles --bin n4
```

## Qualify the integration

From `n4/`, require the bundle to verify spatial texture mapping and
material updates through the adapter.

```sh
cargo test --locked -p nothing-spatial-cycles --features cycles-rs/require-sdk --test bridge
```

The [headless calibration example](examples/spike/main.rs) checks spatial
lights, cameras, textures, and comparison with the wgpu renderer. After
provisioning both bundles, build and run it from `n4/`.

```sh
cargo build --locked --release -p nothing-spatial-cycles --example spike
./target/release/examples/spike calib --device METAL
./target/release/examples/spike textures
```

The Field Unit qualification records the earlier spatial authoring workflow.
Historical qualification script (`b95c2ded:n4/adapters/cycles/tools/qualify.py`) ·
[Historical qualification receipt](verification/macos-arm64.json) ·
[Path-traced Final design](../../wg/rfcs/0009-path-traced-final.md)
