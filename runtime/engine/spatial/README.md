# Spatial rendering and OpenUSD coverage

Nothing draws rigid objects with native artwork on their surfaces. The [recorder display fixture](../../fixtures/usd/recorder-display.md) exercises the OpenUSD import boundary.

## Development boundaries

The [scene crate](scene/src/lib.rs) owns CPU geometry, materials and decoded images. The [OpenUSD adapter](../../adapters/openusd/PROFILE.md) produces this representation from a composed USD stage. The [wgpu renderer](wgpu/src/lib.rs) draws it on a device supplied by its caller. The engine owns the [spatial render pass](../src/render/gpu/spatial.rs), timeline clocks and native artwork. A studio requests a path-traced Final from [N3](../../adapters/n3/README.md) on Apple silicon. A checkout can use [Cycles](../../adapters/cycles/README.md) as a comparison.

Run these from `runtime/`. The CPU reader suite needs the [OpenUSD SDK](../../adapters/openusd/PROFILE.md#local-sdk-and-tests). The studio tests and headless example use a GPU and generate their own geometry.

```sh
python3 fixtures/usd/seam.usdz.py
cargo test --locked -p nothing-openusd --features require-sdk
cargo test --locked -p nothing-spatial-wgpu --test studio
cargo run --locked -p nothing-spatial-wgpu --example headless
```

## Coverage

| Change | Where to verify it |
| --- | --- |
| Stage import and motion | The [reader tests](../../adapters/openusd/tests/rigid.rs) check hierarchy, rigid time samples, material subsets, indexed UVs and packaging. The [import profile](../../adapters/openusd/PROFILE.md) lists supported geometry, sampling modes and diagnostics. Stage time codes are explicit. The Nothing shot controls the recorder at its authored pivot. |
| Rasterization and lighting | The [studio tests](wgpu/tests/studio.rs) check shadows, reflections, texture channels and tangent normals. The engine relight test (`39af076a:engine/tests/studio_relight.rs`) checks that changing and restoring the shot's light restores its pixels. |
| Live surface sampling | A [single USD card with a video surface](../src/graphics/live_surface_cache.rs) exercises cache invalidation when the frame rate changes. The [recorder display](../../fixtures/usd/recorder-display.md) qualifies material bindings at the importer boundary. |
| N3 live and Final | The [device checks](../src/render/gpu/spatial/tests/n3.rs) exercise drawings, lighting, camera order, interruption and export. [Replay instructions](../../adapters/n3/README.md) |
| Cycles Final | The [Nothing adapter tests](../../adapters/cycles/tests/bridge.rs) exercise spatial conversion with a provisioned bundle. The [standalone bridge tests](../../../libs/cycles-rs/tests/bridge.rs) exercise the renderer directly. The [qualification receipt](../../adapters/cycles/verification/macos-arm64.json) records one arm64 run. |

## Updating coverage

For an importer change, add a small source stage and assert the normalized data or diagnostic. For a visible change, add a renderer check and exercise a shot through the engine. Record the build, hardware and resolution for playback claims. [USD fixtures and large-stage checks](../../fixtures/usd/README.md) · [Spatial design](../../wg/rfcs/0006-spatial-rendering.md) · [Path-traced Final](../../wg/rfcs/0009-path-traced-final.md)
