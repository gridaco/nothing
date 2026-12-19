# Nothing specifications

Follow these contracts when changing the format, engine or a host.

| Current contract | What it owns | Executable evidence |
| --- | --- | --- |
| [.timeline composition index](../../timeline/spec/README.md) | Composition settings and names, placement identity, clocks, tracks, source references, and markers | [Format tests](../format/tests/index.rs), [index tests](../engine/tests/index.rs) |
| [NCF 2D scenes](../../ncf/spec/README.md) | Artwork, scene time, and asset references | [NCF tests](../format/tests/ncf.rs), [SDK edits](../../sdk/python/parity/test_authoring.py) |
| [Nothing project guide](../format/spec/project-format.md) | Project display conventions, covers, font bindings, and media profiles | [Project initialization](../engine/tests/project_init.rs) |
| [Perspective camera optics](../../ncf/spec/perspective-camera-optics.md) | Spatial trial for projected 2D planes, camera selection, clip depths and circular-aperture focus | [UI Assembly](../examples/ui-assembly/README.md), [focus fixture](../../ncf/conformance/cameras/perspective-focus.nothing), [optical measurements](../format/tests/perspective_optics.rs) |
| [Still images and animated image footage](image-formats.md) | [NCF paints and mesh textures](../../ncf/spec/still-images.md) accept PNG, JPEG, static WebP, single-image GIF and static SVG. Nothing also plays animated WebP and GIF. | [Shared still-image cases](../../ncf/conformance/still-images/README.md), [media tests](../engine/src/media/tests.rs), [image renderer tests](../engine/src/render/image/tests.rs) |
| [Editor session](editor-session.md) | Revision-scoped picking and selection, HUD, edit commands, history and writeback | [NCF command pipe](../engine/tests/ncf_cutover.rs), [geometry](../engine/src/editor/geometry.rs), [media placement](../engine/tests/ncf_timeline.rs) |
| [Render requests](render-requests.md) | Picture sources and samples, output resolution, admission, completion, and latest-only streams | [Fitted raster and readback tests](../engine/src/render_snapshot.rs), [runtime tests](../engine/src/render_runtime.rs), [CLI and sidecar pixels](../web/editor-kit/test/native-contract.mjs), [Electron viewer sizing](../hosts/electron/test/electron-skim.cjs) |
| [Host protocol and live refresh](host-protocol.md) | Control and picture transport, reload, damage and thumbnail invalidation | [Client tests](../web/editor-kit/test/client.test.ts), [native host contract](../web/editor-kit/test/native-contract.mjs) |
| [Spatial profile](../engine/spatial/README.md) | Shared 2D/3D depth, imported geometry and materials, scene integration and current coverage | [OpenUSD import profile](../adapters/openusd/PROFILE.md), [headless GPU host](../engine/spatial/wgpu/examples/headless.rs) |

## Decisions and open questions

Use the [regression guide](../docs/tests.md) and [performance guide](../docs/performance.md) to choose a check. The [working group](../wg/README.md) holds design decisions, research and proposals. Planned work and open decisions are in the [backlog](../wg/todos/README.md).

The [standalone spatial studio trial](spatial-trial.md) opens an imported USD asset and lights through Nothing and uses the optional [Cycles adapter](../adapters/cycles/README.md) for its Final. The [Path-traced Final design](../wg/rfcs/0009-path-traced-final.md) records the earlier spatial authoring workflow.
