# OpenUSD rigid mesh import profile

`nothing_openusd::load(path, prim)` opens a composed stage at its default pose. `load_at(path, prim, time_code)` samples rigid transforms at a USD time code chosen by the caller. Both return owned [CPU geometry, parts, material slots and images](../../engine/spatial/scene/src/lib.rs).

| Source feature | Reader behavior |
| --- | --- |
| Composition and coordinates | Resolve references, include the selected root transform and express positions relative to its parent. Convert stage units to meters and Z-up to right-handed Y-up. |
| Hierarchy and motion | Retain visible transformable nodes' absolute prim paths, parents, triangle ranges, rest frames and authored pivots. Sample the ordered transform stack, including interpolation between source keys. [Animated hinge](../../fixtures/usd/hinge.usda) |
| Geometry | Read polygonal triangles and simple quads, authored or flat normals, named material slots and per-triangle subset assignments. Specify `subdivisionScheme = "none"`. [Enamel swatch](../../fixtures/usd/enamels.usda) |
| UVs | Resolve a single, optionally indexed coordinate set per mesh with constant, uniform, vertex, varying or face-varying interpolation. Preserve seams and the lower-left UV origin. [Indexed card](../../fixtures/usd/seam.usda) |
| Materials and images | Read the universal opaque `UsdPreviewSurface`, including diffuse, normal, roughness, metallic and occlusion maps through `UsdUVTexture` and `UsdPrimvarReader_float2`. Follow forwarded primvar names. Retain channel, color interpretation, scale and bias. Resolve external or packaged PNG/JPEG images to top-down straight RGBA8, once per resolved source. [USDZ fixture generator](../../fixtures/usd/seam.usdz.py) |
| Visibility and diagnostics | Skip invisible, guide and proxy surfaces. Stage cameras and lights belong to the host. Report animated visibility, deformation, skinning, blend shapes, point instances, unsupported subdivision, invalid topology, missing images and unsupported material networks. Diagnostics identify the prim or input. [Reader tests](tests/rigid.rs) · [Traversal](native/usd_mesh.cpp) |

Sampled textures require authored `repeat` wrapping on both axes and explicit `raw` or `sRGB` color space. MaterialX, procedural graphs, arbitrary UV transforms, animated material inputs and round-trip USD writing fall outside this reader profile. [Preview Surface specification](https://openusd.org/release/spec_usdpreviewsurface.html)

## Local SDK and tests

From the repository root, provision the macOS arm64 development SDK used in CI.

```sh
micromamba create --yes --prefix "$PWD/target/openusd-sdk" --channel conda-forge openusd=26.05 python=3.12
python3 fixtures/usd/seam.usdz.py
cargo test --locked -p nothing-openusd --features require-sdk
cargo test --locked -p nothing-openusd --no-default-features
```

The default `sdk` feature looks in `target/openusd-sdk` or the prefix selected by `OPENUSD_DIR`. With no local SDK it builds the stub. An explicit invalid prefix or `require-sdk` makes missing headers an error. Use `--no-default-features` to test the stub on a provisioned machine. The bridge exports `DEP_NOTHING_OPENUSD_LIBDIR` for dependent executables' runtime search paths.

With the SDK and Metal, run `cargo test --locked -p n4-engine --test usd_asset` for accepted revisions, uploaded mesh reuse and failed reload behavior. [Engine import tests](../../engine/tests/usd_asset.rs)

## Standalone macOS qualification

The arm64 CPU reader bundles its dynamic libraries, plugin registry, schemas and available dependency notices with bundle-relative Mach-O links and ad-hoc code signatures. Use the pinned SDK and a fresh package destination.

```sh
python3 fixtures/usd/seam.usdz.py
cargo build --release --locked -p nothing-openusd --features require-sdk --example inspect_stage
python3 adapters/openusd/tools/package_macos.py target/release/examples/inspect_stage \
  target/openusd-sdk /tmp/nothing-usd-reader
python3 adapters/openusd/tools/verify_macos_bundle.py /tmp/nothing-usd-reader \
  --sdk target/openusd-sdk \
  --stage examples/field-unit/assets/field.usdc /World/Recorder 29928 229 10 0 \
  --stage fixtures/usd/seam.generated.usdz /Card 2 1 1 1
COPYFILE_DISABLE=1 tar -czf /tmp/nothing-usd-reader-macos-arm64.tar.gz -C /tmp nothing-usd-reader
```

The verifier relocates the reader, checks links and signatures, denies access to development paths, file writes and network, and verifies import counts for composed USDA, USDC and textured USDZ. The [local receipt](verification/macos-arm64.json) records a same-machine run.

On another Apple Silicon Mac, unpack the archive and run `./nothing-usd-reader/check-reader.sh` with the system shell and utilities. The [two-runner workflow](../../.github/workflows/usd-reader-macos.yml) automates a fresh-host check and compares the Field Unit import with the producing runner.
