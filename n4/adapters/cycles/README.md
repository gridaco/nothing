# Cycles adapter

The [Rust session](src/lib.rs) sends geometry, materials, lights and incremental edits to a [C interface](native/n4_cycles.h) over Cycles. The engine's spatial renderer uses the adapter for a path-traced Final and uses wgpu for a Draft. The bridge is pinned to Apache-2.0 Cycles `v5.3.0`. Review the C++ interface and [build patch](patches) when updating the pin. [Path-traced Final design](../../wg/rfcs/0009-path-traced-final.md)

## Provision

The crate builds without the SDK and reports `available() == false`. To provision the macOS arm64 bundle, install Xcode, Git, Git LFS, Ninja, CMake and Python 3. Run from `n4/`. The script downloads about 2.6 GB, checks the pinned commits and can resume after a failure.

```sh
adapters/cycles/tools/provision.sh
cargo build --locked --release -p nothing-spatial-cycles --examples
```

Keep `libn4cycles.dylib`, `lib/` and `source/` together in `.local/cycles/install`, or set `N4_CYCLES_DIR` to another bundle prefix. Metal compiles its kernels from `source/` on first use. The `cycles` engine feature enables the native renderer's Final pass.

## Project qualification

The end-to-end Field Unit qualification requires NCF vocabulary for perspective cameras, USD placement, lighting, live materials and path tracing. The qualification script and its XML project generator record the retired authoring workflow behind the published measurement. For current verification, run the bridge tests and standalone adapter example below. Historical qualification script (`b95c2ded:n4/adapters/cycles/tools/qualify.py`) · [Measurement receipt](verification/macos-arm64.json) · [NCF follow-ups](../../wg/todos/ncf.md)

## Check

The bridge tests skip rendering if the bundle is absent. To require it and exercise cancellation on Metal, run the following command.

```sh
N4_REQUIRE_CYCLES=1 N4_CYCLES_TEST_DEVICE=METAL cargo test --locked -p nothing-spatial-cycles --test bridge
```

The [headless adapter example](examples/spike/main.rs) checks light units, cameras, and texture handling.

```sh
./target/release/examples/spike calib --device METAL
./target/release/examples/spike textures
```

## Settings worth knowing

The bridge sets defaults for `CYCLES_CONCURRENT_STATES_MAX`, `CYCLES_CONCURRENT_STATES_BASELINE` and `CYCLES_CONCURRENT_STATES_MIN` to bound in-flight paths. Set them before launch to tune memory use. Denoising and intermediate snapshots also consume time and memory. [Measurements on an M4 Pro](verification/macos-arm64.json)

## Known traps

- Include `scene/shader.h` before `scene/background.h` so `Background::set_shader` resolves the shader overload.
- The bridge converts sRGB texture values to linear floats. With normalization off, a rect light's strength is radiance times π.
- Use `Session::with_snapshots` for intermediate frames. The blocking render path uses background scheduling. A watcher cancels the in-flight batch through the path tracer and progress object so the next render can reuse the device.
- Change `REVISION` and the [Final store's `TRACER`](../../engine/src/graphics/final_store.rs) together when bridge changes alter rendered pixels.
