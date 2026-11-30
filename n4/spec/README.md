# N4 specifications

Follow these contracts when changing the format, engine or a host. Each row links to a runnable check.

| Current contract | What it owns | Executable evidence |
| --- | --- | --- |
| [Composition index](../format/spec/project-format.md) and [visual XML](../format/spec/sequence-xml.md) | Placement identity, clocks, artwork and asset references | [Format tests](../format/tests), [index tests](../engine/tests/index.rs), [SDK edits](../python/tests/test_xml_authoring.py) |
| [Primary raster image import](image-formats.md) | PNG, JPEG, WebP and GIF stills. Seekable WebP and GIF footage with alpha | [Animated seek and export](../engine/tests/animated_images.rs), [still render](../engine/tests/image_motion.rs) |
| [Editor session](editor-session.md) | Revision-scoped picking and selection, HUD, edit commands, history and writeback | [Command pipe](../engine/tests/editor_cli.rs), [geometry](../engine/tests/editor_geometry.rs), [media placement](../engine/tests/editor_media.rs) |
| [Host protocol and live refresh](host-protocol.md) | Control and picture transport, reload, damage and thumbnail invalidation | [Client tests](../web/editor-kit/test/client.test.ts), [selective invalidation](../web/editor-kit/test/selective-invalidation.mjs) |
| [Spatial profile](../engine/spatial/README.md) | Shared 2D/3D depth, imported geometry and materials, scene integration and current coverage | [OpenUSD import profile](../adapters/openusd/PROFILE.md), [headless GPU host](../engine/spatial/wgpu/examples/headless.rs) |
| [Path-traced Final](../wg/rfcs/0009-path-traced-final.md) | Draft and Final for a spatial scene, the identity of a finished picture, range rendering and export through an optional Cycles bridge | [Engine tests](../engine/tests/path_trace.rs), [qualification script](../adapters/cycles/tools/qualify.py) |

## Decisions and open questions

Use the [regression guide](../docs/tests.md) and [performance guide](../docs/performance.md) to choose a check. The [working group](../wg/README.md) holds design decisions, research and proposals. Planned work and open decisions are in the [backlog](../wg/todos/README.md).
