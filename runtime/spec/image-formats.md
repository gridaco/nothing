# Still images and animated image footage

## Authoring and recognition

In a `.nothing` scene, use `<image href>` to fill a shape or `<mesh href>`
to bend the artwork. Both use the [NCF Level 1 still-image contract](../../ncf/spec/still-images.md).
The path is relative to the declaring scene. Its suffix must match the
file contents. The same file can supply both a paint and a texture.

| Artwork | Suffix | How the scene uses it |
| --- | --- | --- |
| PNG | `.png` | Preserves transparency, including palette transparency. APNG is rejected even when it contains a separate default image. |
| JPEG | `.jpg`, `.jpeg` | Opaque. Baseline, progressive and grayscale photographs use their EXIF orientation for dimensions and pixels. |
| Static WebP | `.webp` | Lossy or lossless with alpha. Use the coded dimensions and orientation. An animation container is invalid even with one frame. |
| Single-image GIF | `.gif` | Uses the entire logical canvas, including frame offsets and palette transparency. Count image descriptors. A loop extension alone does not make the image animated. |
| Static SVG | `.svg` | Self-contained artwork with internal references and embedded still rasters. Give a mesh SVG a `viewBox` or explicit dimensions. Outline text. Scripts, animation and external resources are unsupported. |

The first use below fills a square with a centered crop. The second
uses the full 64 × 48 drawing as the rest grid for two triangles. The
[postcard scene](../../ncf/conformance/still-images/01-postcards.nothing)
shows the same operations with all five formats.

```xml
<scene width="128" height="48" frame-rate="24">
  <shape>
    <rect width="48" height="48" anchor-u="0" anchor-v="0"/>
    <fill><paint><image href="card.svg"/></paint></fill>
  </shape>
  <mesh x="64" href="card.svg" points="0,0 64,0 64,48 0,48" triangles="0 1 2 0 2 3"/>
</scene>
```

With no intrinsic proportions an SVG paint uses its local paint bounds.
A [painted mesh](../../ncf/spec/painted-meshes.md#texture-files) needs
a stable texture grid that stays fixed when vertices move. Preserve that
grid and its origin when replacing artwork. The two uses share the same
source alpha and color conversion. Each painter premultiplies before
filtering. [Still-image conformance cases](../../ncf/conformance/still-images/README.md)

## Native media import

The native [raster importer](../engine/src/render/image.rs) can inspect
assets independently of a scene. It recognizes WebP and GIF by signature
and uses Skia for PNG and JPEG. A successful media probe only establishes
what this importer can open. When a [media drop creates a scene](editor-session.md#bringing-media-in),
its image references must also meet the NCF rules above. Brush artwork
has its own [SVG and tonal PNG profiles](../../ncf/spec/brush-strokes.md).

Use a timed sequence for animated WebP or multi-image GIF. This placement
begins at frame 12 and plays seven scene frames from the start of the file.

```xml
<sequence href="assets/pointer.webp" begin="12f" dur="7f" source-start="0s"/>
```

Animated image footage is silent and composites over the artwork below.
Nothing seeks through partial frames with transparency, including GIF
restore-previous disposal. APNG playback remains deferred.
[Sequence timing](../../ncf/spec/sequences.md) · [WebP container](https://datatracker.ietf.org/doc/html/rfc9649) · [GIF89a](https://www.w3.org/Graphics/GIF/spec-gif89a.txt) · [PNG specification](https://www.w3.org/TR/png-3/)

## Playback contract

- **Time and trims.** One pass through the asset defines its source duration. Keep the embedded repeat count as metadata. Authors can repeat the placement in the edit. Compare rational source time with half-open display intervals. Keep every positive delay, including short holds. Project ticks sample whichever source frame covers that instant. Existing source-in and duration limits apply.
- **Missing or zero delays.** GIF expresses delays in hundredths of a second. Nothing assigns a 100 ms hold to a GIF image with zero or absent delay. This editorial default lets untimed multi-image GIFs play deterministically. Reject interactive GIFs that request user input. WebP expresses durations in milliseconds. Apply a zero-duration WebP frame’s blend and disposal to the canvas without displaying an interval. Reject a WebP animation with zero total duration.
- **Displayed pixels.** Decode at the logical canvas size. Preserve the displayed image before disposal, including partial-frame offsets. A transparent GIF palette entry leaves the destination pixel in place. Respect local palettes, interlace, keep, restore-background and restore-previous. For GIF overlay import, initialize the canvas and clear disposal rectangles to transparency when the corresponding first or disposing image declares transparency. Otherwise use the valid global background color, falling back to transparent if unavailable. WebP uses replace or source-over and a transparent initial and disposal background. Apply the still WebP color contract and carry alpha through resizing and compositing. The two codecs deliver the same complete frame representation to the renderer. [WebP color and alpha](../wg/rfcs/0010-webp-import.md)
- **Seeking.** A direct seek, forward play and a reverse scrub to the same source instant must yield the same pixels. Index timings once per accepted source revision. Reuse sequential decoder state and cache displayed frames within a byte budget. On a cold miss, replay from the start or from a checkpoint containing the state needed for the next frame. Bound input, frame count, decoded allocations and retained decoder state before accepting a source.

## Decoder ownership and qualification

NCF preview and Nothing use [one still-image reader](../../ncf/shared/image/src/lib.rs).
Its raster output is straight sRGB RGBA8. [Nothing's picture cache](../engine/src/render/ncf/paint/image.rs)
shares immutable snapshots between paints and meshes while a revision is
live. Reuse requires a matching format, resolved path and identical bytes.
A change at the same path creates a new snapshot. The cached SVG source
can supply a fitted paint and a separate fixed-size texture.

The [JPEG controls](../../ncf/shared/image/src/jpeg.rs) exercise all eight
EXIF orientations, grayscale, untagged CMYK and a linear RGB profile.
[PNG controls](../../ncf/shared/image/src/png.rs) include palette alpha,
gamma, grayscale ICC and animation refusal. See [how to run both readers](../docs/tests.md#still-images).

Nothing recognizes GIF and WebP by signature and bounds the encoded input before selecting a decoder. Each animation adapter validates the source and reconstructs full-size straight RGBA8 frames. Nothing owns the display clock, source trims, resizing, worker-local seek state and cache budget for both codecs. [Animation reader](../engine/src/media/animation.rs) · [Still reader](../engine/src/media/still.rs)

WebP stills use `image-webp`. For animation, libwebpdemux returns a reconstructed straight RGBA canvas, with coverage beyond opaque patches even when the file omits the alpha flag. Both readers share ICC conversion to sRGB before composition. [Still reader](../engine/src/media/webp.rs) · [Animated reader](../engine/src/media/webp/animation.rs) · [Canvas assembly](https://datatracker.ietf.org/doc/html/rfc9649#section-2.7.2)

For GIF, the Rust `gif` crate reads indexed pixels, palettes and frame controls. Nothing treats the palette triplets as sRGB and applies offsets, transparent indices and disposal in display order. A restore-previous frame saves the pixels it will overwrite so the next frame can recover the canvas that preceded it. The still importer and the timed reader share [one canvas decoder](../../ncf/shared/image/src/gif.rs). The format adds no native SDK dependency. [GIF adapter](../engine/src/media/gif.rs) · [Decoder](https://docs.rs/gif/0.14.2/gif/struct.DecodeOptions.html)

The engine checks the full compressed stream when accepting a revision. Workers share the immutable bytes and exact display index. Each worker opens its own cursor for a source and output size. Its frame cache shares a byte budget across profiles. On a reverse miss the cursor resets and decodes from the beginning. Retained codec working memory counts toward the cache budget even for a tiny thumbnail. A larger cursor may be used transiently and released after the read. Animated image previews use the original footage. The compositor converts straight color to linear premultiplied samples before filtering. A source thumbnail preserves straight alpha. A composed thumbnail shows the finished picture. [Media profiles](../engine/src/media/assets.rs) · [Seek and cache](../engine/src/media.rs) · [Compositor](../engine/src/render/gpu.rs)

**WebP control.** The original 4×2 control draws three colored 2×2 patches held for 40/80/20 ms. At 50 fps the display intervals are `[0,2)`, `[2,6)` and `[6,7)`. Seek backward through a disposal boundary over a moving background and compare every pixel with independent still witnesses. Check raw and composed thumbnails, a transparent primary shot, the encoder's input hash and a cold worker after rejecting a corrupt replacement. The codec and compositor suites also exercise fractional rates, zero-duration frames, ICC conversion, resizing, translucent edges, source blur and history. [Fixture generator](../fixtures/images/webp/patches.webp.py) · End-to-end checks (`b95c2ded:n4/engine/tests/animated_images.rs`) · [GPU checks](../engine/src/render/gpu/timed_alpha_tests.rs)

**GIF control.** On an 8×4 canvas, a temporary green patch overwrites red and covers part of a transparent area. When blue appears elsewhere, the green must disappear, revealing both the original red and the moving plate through the restored hole. The following yellow frame must also expose the plate where blue cleared. The four holds are 40, 60, 20 and 80 ms. At 50 fps, their onsets are frames 0, 2, 5 and 6. Read across both boundaries in either direction. [Fixture generator](../fixtures/images/gif/restore.gif.py) · End-to-end checks (`b95c2ded:n4/engine/tests/animated_images.rs`)

## Native raster import compatibility

- **Skia still decoders.** Preserve the native import boundary and add original CC0 controls for any replacement. Metal qualification on Apple M4 Pro covered transparent PNG, baseline and progressive RGB JPEG, grayscale JPEG and one untagged CMYK sample. All eight JPEG EXIF orientations matched their references. A JPEG with an embedded linear RGB profile matched LittleCMS within one 8-bit level per channel. Preserve oriented dimensions for JPEG picking and painting and the coded orientation for WebP. [Fixture policy](../docs/assets.md)
