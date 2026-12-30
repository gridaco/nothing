# Native library adapters

These adapters connect third-party libraries to Nothing. The engine chooses source frames, mixes audio, and decides when a rendered Final can be reused.

| Adapter | Boundary |
| --- | --- |
| [FFmpeg](ffmpeg/video_decoder.c) | Native indexed video decoding. The engine also invokes FFmpeg and ffprobe for media inspection and export. |
| [WebP](webp/webp_animation.c) | Open a libwebp animation decoder and check the canvas dimensions and frame count against the engine’s index. |
| [OpenUSD](openusd/PROFILE.md) | Read a composed USD stage into the shared CPU scene representation. |
| [N3](n3/README.md) | Trace a Final or an interactive Draft on the 2D painter's Metal device on Apple silicon. |
| [Cycles](cycles/README.md) | Build and render a Cycles scene for a path-traced Final using the optional provisioned SDK. |

The engine build script compiles the FFmpeg shim with the `native-decode` feature and the WebP shim for every build. OpenUSD and Cycles have their own build scripts and SDK checks. The importer shares the [USD fixtures](../fixtures/usd/README.md) with the engine. The scene model and Draft renderer live under [engine/spatial](../engine/spatial/README.md).
