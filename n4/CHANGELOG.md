# Changelog

## Unreleased

- Build and direct a character with the [Pip tutorial](docs/character-motion.md). Level 1 actions reuse a gesture at different times and speeds, and each placement can save its own performance. Use `follow` and `aim` to move drawings with a joint. The [gallery](examples/gallery.md) includes Wren’s two waves and Arcade V3’s painted head turn, both editable and dedicated to CC0.
- Clipped pass-through shapes and groups now preserve Multiply and Screen against the existing backdrop. Clip, mask and opacity apply together. [Example and checks](../ncf/conformance/clips/03-pass-through.expect)

- N4 implements the [ratified NCF Level 1 still-image contract](../ncf/spec/still-images.md) for image paints and mesh textures. Both accept PNG, JPEG, static WebP, single-image GIF and static SVG with `viewBox` support. Both readers apply JPEG orientation and preserve transparency, including lossy and lossless WebP alpha. Match each file's suffix to its contents. Use PNG cutouts for older readers and timed sequences for animated GIF or WebP. APNG is rejected as a still.

- N4 now validates and renders [Level 1 character rigs](../ncf/spec/README.md), including shape keys, bones, painted meshes, warps and springs, in every build. Older scenes keep their host metadata and document paint order. [Compatibility and rendering limits](docs/tests.md#character-and-rig-motion)
- Level 2 adds `type="scatter"` for [scattered copies](../ncf/spec/brush-strokes.md#scattered-copies) and `type="stretch-progressive"` for [progressive reveal](../ncf/spec/brush-strokes.md#progressive-reveal). Existing `stretch` still refits. A seeded copy keeps its size and angle draws as it travels. Scatter checks both sides of a closed seam and draws each selected copy once. Check [reader support and host metadata](../ncf/spec/README.md#brush-compatibility) before exchanging files.
- Brushed outlines now follow device magnification, and fitting visits the runs each edge reaches. A tonal margin no longer displaces real ink at crossings. NCF sampling preserves entering copies at exact spline boundaries. Brush errors identify the responsible element.

- Deeply nested groups in a `.nothing` scene can be opened, checked and rendered without overflowing the XML parser or the group traversal. Inspection shows up to 256 layers per branch and flags omitted descendants in the last visible layer's `info`.
- The project preflight command is now `n4 check`, renamed from `n4 validate`.
- The native npm runtimes bundle an H.264/AAC MP4 export helper for macOS arm64, Linux x64 GNU, and Windows x64.
- The `@nothing-sdk/n4` preview selects a native Windows x64 editor runtime alongside macOS arm64 and Linux x64 GNU.
- New `.timeline` files start with `#timeline 0.9`. Existing unversioned timelines open and retain their header when edited.
- A timeline can declare its display name on the composition line. The opened timeline supplies the project name, and `n4 timeline rename` can update any timeline by path.
- N4 builds from `n4/`. The CLI is at `target/debug/n4`, the example films are under `examples/`, and the Python package is under `python/`.
- Editable scenes use the current NCF `.nothing` vocabulary. New projects, media drops, the native editor and Python share its source-preserving read and write path.
- Named NCF 2D cameras support pan, zoom, roll and held cuts on the scene clock.
- A trim or an `along` locator on an NCF `circle` or `ellipse` measures from the rightmost point, as the format specifies. It measured from the top before.
- An NCF stroke can carry a `brush` that draws SVG artwork along its contour. A trim on the same stroke writes the mark on, and the stroke's paint colors it. [Brush strokes](../ncf/spec/brush-strokes.md)
- An NCF brush reads the format's Level 2 rules: a PNG image as tonal artwork read by its alpha, a width profile along each piece, protected ends with `slice`, and a brushed trim of more than one lap that runs on past its start, up to 64 laps. [Level 2](../ncf/spec/README.md#level-2)
- A brushed stroke no longer stops the render with an internal error at a bend far tighter than its width that lies far along its route.
- Launch the Electron editor with `just editor` to open, create, or resume a recent project. Pass a project path to open it directly.
