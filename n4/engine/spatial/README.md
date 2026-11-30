# Spatial rendering and OpenUSD coverage

N4 draws rigid objects with native artwork on their surfaces. [Field Unit](../../examples/field-unit/README.md) uses this for the recorder's live display, nameplate and animated hinge.

## Development boundaries

The [scene crate](scene/src/lib.rs) owns CPU geometry, materials and decoded images. The [OpenUSD adapter](../../adapters/openusd/PROFILE.md) produces this representation from a composed USD stage. The [wgpu renderer](wgpu/src/lib.rs) draws it on a device supplied by its caller. The engine owns the [spatial render pass](../src/render/gpu/spatial.rs), timeline clocks and native artwork. A shot may request a path-traced Final from the [Cycles adapter](../../adapters/cycles/README.md).

Run these from the repository root. The CPU reader suite needs the [OpenUSD SDK](../../adapters/openusd/PROFILE.md#local-sdk-and-tests). The studio tests and headless example use a GPU and generate their own geometry.

```sh
python3 fixtures/usd/seam.usdz.py
cargo test --locked -p nothing-openusd --features require-sdk
cargo test --locked -p nothing-spatial-wgpu --test studio
cargo run --locked -p nothing-spatial-wgpu --example headless
```

## Coverage

| Change | Where to verify it |
| --- | --- |
| Stage import and motion | The [reader tests](../../adapters/openusd/tests/rigid.rs) check hierarchy, rigid time samples, material subsets, indexed UVs and packaging. The [import profile](../../adapters/openusd/PROFILE.md) lists supported geometry, sampling modes and diagnostics. Stage time codes are explicit. The N4 shot controls the recorder at its authored pivot. |
| Rasterization and lighting | The [studio tests](wgpu/tests/studio.rs) check shadows, reflections, texture channels and tangent normals. The [engine relight test](../tests/studio_relight.rs) checks that changing and restoring the shot's light restores its pixels. |
| Authored projects and edits | The [engine import tests](../tests/usd_asset.rs) open a project, prepare the mesh and exercise reload. [Field Unit](../../examples/field-unit/instrument.xml) combines a keyed hinge with live surface artwork. |
| Path-traced Final | The [engine tests](../tests/path_trace.rs) exercise Final requests and cache invalidation. Use a provisioned Cycles bundle to trace frames. The [qualification receipt](../../adapters/cycles/verification/macos-arm64.json) records one arm64 run. |

## Updating coverage

For an importer change, add a small source stage and assert the normalized data or diagnostic. For a visible change, add a renderer check and exercise a shot through the engine. Record the build, hardware and resolution for playback claims. [USD fixtures and large-stage checks](../../fixtures/usd/README.md) · [Spatial design](../../wg/rfcs/0006-spatial-rendering.md) · [Path-traced Final](../../wg/rfcs/0009-path-traced-final.md)
