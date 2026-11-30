# OpenUSD fixture inventory

The shared reader suite works offline with the small N4-authored controls below once the SDK is installed. The original stages and texture are dedicated to the public domain under [CC0 1.0](../../LICENSES/CC0-1.0.txt).

| Input | What it establishes |
| --- | --- |
| [Animated hinge](hinge.usda) | Parent hierarchy, units, Z-up conversion, pivot and time-sampled transforms. The subdivision diagnostic test removes the explicit polygon scheme from this fixture. |
| [Indexed card](seam.usda), [quadrants](quadrants.png) | Two triangles share a position with different UVs. The original 2×2 swatch is red, green, blue and half-alpha white. The color and roughness connections read it with different color and channel semantics. |
| [Packed channels](packed-channels.usda) | A sublayer of the indexed card binds its raw texture to normal, occlusion and metallic inputs. |
| [Enamel swatch](enamels.usda) | Three triangular faces share smooth normals across material subset boundaries. The center face has a cobalt clearcoat. |
| [Field Unit](../../examples/field-unit/README.md) | A product-scale, original DCC export. The integration suite checks its assembly, child pivot and addressable material slots. |

Run `python3 fixtures/usd/seam.usdz.py` from the repository root before SDK-backed tests or packaging the standalone reader. The [generator](seam.usdz.py) uses Python’s standard library to build `seam.generated.usdz` from `seam.usda` and `quadrants.png`. The package retains their bytes, member paths and USDZ alignment.

The CPU suite edits a temporary copy of the indexed card to exercise a texture with an authored fallback and no file, and a binding whose image has gone missing. It also writes temporary stages to exercise references, rebinding after a file edit and an unsupported skeletal binding. [Regression tests](../../adapters/openusd/tests/rigid.rs)

## Production-scale qualification

The small fixtures isolate individual reader features. To qualify a large stage, start with one camera and the base geometry. Record unresolved dependencies, unsupported geometry and material types, visible discrepancies, cold-open time, peak memory, seek latency and final-frame time. Repeat with higher-resolution textures and any procedural dependencies. Record the stage revision and licenses before adding a case to the public suite.
