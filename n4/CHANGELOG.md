# Changelog

## Unreleased

### N4 0.9.8 candidate

This is the first N4 npm release to support [brushed strokes](../ncf/spec/brush-strokes.md).
Try the silent [Offbeat](examples/offbeat/README.md) project to compare the
opening write-on with a refitted stroke, or change the spacing of the final dots.
[Koi Pond](examples/koi-pond/README.md) shows layered ink and washes.

- `stretch` fits an SVG or PNG strip to each visible piece. The stroke supplies the paint. Level 2 supports PNG alpha, width profiles, protected ends and refitted closed spans up to 64 laps.
- [`stretch-progressive`](../ncf/spec/brush-strokes.md#progressive-reveal) keeps the grain and width profile in place as trim reveals the mark. A protected end shapes the advancing bristles.
- [`scatter`](../ncf/spec/brush-strokes.md#scattered-copies) places whole copies at fixed local intervals. Trim hides marks and phase moves them. Seeded size and angle stay with each traveling copy. Overlapping tips accumulate alpha by default or take the maximum. Each center counts once at a closed seam.
- Brushed outlines follow device magnification. Fitting visits only the runs each edge reaches. Tight bends render without an internal error, and tonal margins no longer displace ink at crossings. Sampling preserves entering copies at exact spline boundaries. Brush errors identify the responsible element.
- Deeply nested scenes open, check and render without overflowing the XML parser or group traversal. Inspection shows up to 256 layers per branch and flags omitted descendants in the last visible layer's `info`.
- Pressing `M` or calling `timeline.addMarkerAtSkim()` uses the skim frame or parked playhead across tracks. A selected clip covering the frame takes priority, followed by the topmost enabled clip. Only a gap across eligible tracks gets a ruler marker.

**Upgrading from 0.9.7**

- Upgrade readers before writing brushes. Check host metadata for the [nine newly reserved names](../ncf/spec/README.md#brush-compatibility) and move collisions into a host namespace. The NCF and timeline versions stay unchanged.
- Review existing `circle` and `ellipse` animations. Trim and `along` now measure from the rightmost point, as the format specifies. Earlier N4 builds measured from the top.

### Earlier changes

- The project preflight command is now `n4 check`, renamed from `n4 validate`.
- The native npm runtimes bundle an H.264/AAC MP4 export helper for macOS arm64, Linux x64 GNU, and Windows x64.
- The `@nothing-sdk/n4` preview selects a native Windows x64 editor runtime alongside macOS arm64 and Linux x64 GNU.
- New `.timeline` files start with `#timeline 0.9`. Existing unversioned timelines open and retain their header when edited.
- A timeline can declare its display name on the composition line. The opened timeline supplies the project name, and `n4 timeline rename` can update any timeline by path.
- N4 builds from `n4/`. The CLI is at `target/debug/n4`, the example films are under `examples/`, and the Python package is under `python/`.
- Editable scenes use the current NCF `.nothing` vocabulary. New projects, media drops, the native editor and Python share its source-preserving read and write path.
- Named NCF 2D cameras support pan, zoom, roll and held cuts on the scene clock.
- Launch the Electron editor with `just editor` to open, create, or resume a recent project. Pass a project path to open it directly.
