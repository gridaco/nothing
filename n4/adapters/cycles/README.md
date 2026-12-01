# Cycles adapter

The [Rust session](src/lib.rs) sends geometry, materials, lights and incremental edits to a [C interface](native/n4_cycles.h) over Cycles. The engine uses this adapter for shots that request a path-traced Final. The spatial wgpu renderer supplies the Draft. The bridge is pinned to Apache-2.0 Cycles `v5.3.0`. Review the C++ interface and [build patch](patches) when updating the pin. [Design and qualification](../../wg/rfcs/0009-path-traced-final.md)

## Provision

The crate builds without the SDK and reports `available() == false`. To provision the macOS arm64 bundle, install Xcode, Git, Git LFS, Ninja, CMake and Python 3. Run from the repository root. The script downloads about 2.6 GB, checks the pinned commits and can resume after a failure.

```sh
adapters/cycles/tools/provision.sh
cargo build --locked --release -p nothing-spatial-cycles --examples
```

Keep `libn4cycles.dylib`, `lib/` and `source/` together in `.local/cycles/install`, or set `N4_CYCLES_DIR` to another bundle prefix. Metal compiles its kernels from `source/` on first use. Enable the engine's `cycles` feature to generate Finals.

## Check

The bridge tests skip rendering if the bundle is absent. To require it and exercise cancellation on Metal, run the following command.

```sh
N4_REQUIRE_CYCLES=1 N4_CYCLES_TEST_DEVICE=METAL cargo test --locked -p nothing-spatial-cycles --test bridge
```

The [headless example](examples/spike/main.rs) checks light units, cameras and texture handling. The Field Unit shot also needs the [OpenUSD SDK](../openusd/PROFILE.md#local-sdk-and-tests) at build time and Python with Pillow and NumPy to prepare artwork. For an independent image comparison, use the [Blender reference](reference/blender_reference.py).

```sh
./target/release/examples/spike calib --device METAL
./target/release/examples/spike textures
python3 adapters/cycles/shots/field-unit-reflection/make_inputs.py
./target/release/examples/spike render --shot .local/cycles/shots/field-unit-reflection/shot.json \
  --frames 0..51 --samples 64 --denoise --masks --out .local/cycles/out/range
```

## Settings worth knowing

The bridge sets defaults for `CYCLES_CONCURRENT_STATES_MAX`, `CYCLES_CONCURRENT_STATES_BASELINE` and `CYCLES_CONCURRENT_STATES_MIN` to bound in-flight paths. Set them before launch to tune memory use. Denoising and intermediate snapshots also consume time and memory. [Measurements on an M4 Pro](verification/macos-arm64.json)

## Known traps

- Include `scene/shader.h` before `scene/background.h` so `Background::set_shader` resolves the shader overload.
- The bridge converts sRGB texture values to linear floats. With normalization off, a rect light's strength is radiance times π.
- Use `Session::with_snapshots` for intermediate frames. The blocking render path uses background scheduling. A watcher cancels the in-flight batch through the path tracer and progress object so the next render can reuse the device.
- Change `REVISION` and the [Final store's `TRACER`](../../engine/src/graphics/final_store.rs) together when bridge changes alter rendered pixels.
