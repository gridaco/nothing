# Changelog

## Unreleased

## 0.9.10

This release introduces scene authoring in Python and TypeScript and gives the
engine, CLI and packages the Nothing name. The scene and timeline formats stay
the same, and saved projects open as before.

**Author scenes with libnothing**

- Build scenes in Python with `import nothing`, or in JavaScript and TypeScript
  with `import { Scene } from 'libnothing'`. Keep the handles you create, revise
  a key and capture each take with `freeze()`.
  [Make your first two takes](https://nothing.graphics/docs/sdk/guides/first-cut)
- Python covers the wider set of drawing tools, rigs, timelines and project
  edits. TypeScript covers shapes, text, tracks, actions and shot placements.
  The JavaScript API is experimental. [SDK manual](https://nothing.graphics/docs/sdk)

**Rendering and playback**

- Long gradients keep every stop on Metal. Clipped backdrops, diamond paint and
  closed compound strokes render reliably.
- Gain on a nested sequence follows each parent clock, for every audio sample,
  in playback and export.
- Parameter keys land on their exact times in the host and in saved
  performances.
- `nothing measure-text` measures a line with the project's own fonts
  (experimental).
- `nothing check` validates each source range from its own in-point.

**Upgrading from 0.9.9**

The earlier names have no aliases. Update them together.

| 0.9.9 | 0.9.10 |
| --- | --- |
| `n4` command | `nothing` |
| `N4_BIN`, `N4_HOST_BIN` | `NOTHING_BIN`, `NOTHING_HOST_BIN` |
| Python `from n4 import Project` | `from nothing.editor import Project` |
| Python `Project.open(path, n4=...)` | `Project.open(path, executable=...)` |
| `import { resolveRuntime } from 'libnothing'` | `import { resolveRuntime } from 'libnothing/runtime'` |
| `@nothing-sdk/n4-editor` | `@nothing-sdk/editor` |
| `@nothing-sdk/n4-<platform>` | `@nothing-sdk/runtime-<platform>`, installed by `libnothing` |

## 0.9.9

This is the first coordinated release of N4 as `libnothing` on npm and PyPI.

- The native runtime selector now publishes as `libnothing`. Switch the
  `@nothing-sdk/n4` dependency and imports to `libnothing`. The runtime still
  includes the `n4` CLI. For the earlier timestamp helpers, use
  `libnothing@0.1.1`.
- The Python authoring SDK installs as `libnothing` from PyPI. Import it with
  `from n4 import Project` and point it at a native `n4` CLI.

## N4 0.9.8 candidate

This is the first N4 npm candidate with character rigs and brushed strokes.
The NCF and timeline versions stay unchanged.

**Character rig and motion**

- Build a character with the [Pip tutorial](docs/character-motion.md). N4 validates and renders [Level 1 rigs](../ncf/spec/README.md#character-and-rig-motion) in every build, including shape keys, skinning, two-bone IK, painted meshes, warps and springs.
- Reuse a gesture at different speeds and save a separate performance for each placement. Use `follow` and `aim` to move drawings with a joint. Try delaying the second wave in [Wren](examples/wren/README.md) or reversing the head turn in [Arcade V3](examples/arcade/README.md). Both editable [gallery films](examples/gallery.md) are dedicated to CC0.
- Image paints and mesh textures share the [still-image contract](../ncf/spec/still-images.md). Both accept PNG, JPEG, static WebP, single-image GIF and static SVG with `viewBox` support. Both readers honor JPEG orientation and preserve transparency, including lossy and lossless WebP alpha.
- Clipped pass-through shapes and groups preserve Multiply and Screen against the existing backdrop. Clip, mask and opacity apply together. [Example and checks](../ncf/conformance/clips/03-pass-through.expect)

**Brushed strokes**

Try [Offbeat](examples/offbeat/README.md) to compare the opening write-on with a refitted stroke, or change the spacing of the final dots. [Koi Pond](examples/koi-pond/README.md) shows layered ink and washes.

- `stretch` fits an SVG or PNG strip to each visible piece. The stroke supplies the paint. Level 2 supports PNG alpha, width profiles, protected ends and refitted closed spans up to 64 laps.
- [`stretch-progressive`](../ncf/spec/brush-strokes.md#progressive-reveal) keeps the grain and width profile in place as trim reveals the mark. A protected end shapes the advancing bristles.
- [`scatter`](../ncf/spec/brush-strokes.md#scattered-copies) places whole copies at fixed local intervals. Trim hides marks and phase moves them. Seeded size and angle stay with each traveling copy. Overlapping tips accumulate alpha by default or take the maximum. Each center counts once at a closed seam.
- Brushed outlines follow device magnification. Fitting visits only the runs each edge reaches. Tight bends render without an internal error, and tonal margins no longer displace ink at crossings. Sampling preserves entering copies at exact spline boundaries. Brush errors identify the responsible element.

**Editor and scene loading**

- Deeply nested scenes open, check and render without overflowing the XML parser or group traversal. Inspection shows up to 256 layers per branch and flags omitted descendants in the last visible layer's `info`.
- Pressing `M` or calling `timeline.addMarkerAtSkim()` uses the skim frame or parked playhead across tracks. A selected clip covering the frame takes priority, followed by the topmost enabled clip. Only a gap across eligible tracks gets a ruler marker.

**Upgrading from 0.9.7**

- Upgrade readers before using character rigs or brushes. Older scenes keep their host metadata and document paint order. When adding [rig syntax](../ncf/spec/README.md#rig-syntax-and-host-attributes), qualify conflicting host labels first. [Compatibility and rendering limits](docs/tests.md#character-and-rig-motion)
- Match image suffixes to file contents and check the [still-image limits](../ncf/spec/still-images.md#reader-limits-and-compatibility), including 8,192 pixels per axis. Use PNG cutouts for older readers and timed sequences for animated GIF or WebP. APNG is rejected as a still.
- Check brush host metadata for the [nine newly reserved names](../ncf/spec/README.md#brush-compatibility) and move collisions into a host namespace.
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
