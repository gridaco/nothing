# Changelog

## Unreleased

## 0.9.12

On **Apple silicon Macs**, the native runtime in `libnothing` now opens
the [3D studio trial](spec/spatial-trial.md) and traces its light with
[N3](adapters/n3/README.md). OpenUSD reads the models. Both ship in the
macOS arm64 npm package. Try [Afterglow](examples/afterglow/README.md),
a three-second move around a glowing tabletop television included in
that package. Change the sun’s
color and watch the reflection move across a chrome ball.

- Use `nothing render --final` for stills. Movie exports and parked seeks
  in the editor worker also ask for the finished picture. The player
  shows progressive samples as it refines.
- N3 draws moving previews, progressive updates and exports on the same
  GPU as Nothing’s 2D painter. During playback you see bounced light and
  reflections from the first frame. The lower-resolution preview can
  shimmer along fine edges. Only finished pictures enter the Final store.
- Existing scenes and timelines need no conversion. The 3D trial uses
  a standalone `.nothing` scene that references rigid USD models. The
  Linux and Windows packages continue to support 2D rendering only.
  The Python package provides authoring. Install the native runtime
  through npm for rendering.

## 0.9.11

The engine has a painter of its own in place of Skia, and a scene can bring its
own shaders. For that the scene format gains `<shader>`, `<param>` and a
`<filter>` on the camera, all of them provisional. The timeline format stays the
same. Regular scenes and timeline projects open as before.

**Upgrading**

- The Electron editor keeps its settings in the Nothing profile. Before the
  first launch you can [import your previous profile](hosts/electron/README.md#import-a-profile),
  including recent projects, Assistant drafts, timeline size and shader decisions.
- The private studio and mesh-point trials have new XML namespaces.
  [Convert a copy](format/migrations/ncf.md#private-scene-extensions) before
  editing a scene that uses either trial. The CLI and SDK imports are unchanged.
- Developers using Cycles should [rebuild the bridge](../libs/cycles-rs/README.md).
  The viewer rebuilds its disk cache on first use. Existing renders and the
  original cache are left in place.

**A painter of its own**

- The engine paints scenes with a painter of its own, always on the graphics
  card. The processor painter is gone, so setting `NOTHING_SKIA_GPU` is an
  error now. Without a graphics card, a driver that works in software still
  renders, such as Mesa's on Linux. That is much slower than the processor
  painter was: a large frame can take seconds. A frame that can't be painted
  fails and says why, and in which scene.
- Skia is gone from the engine. The programs are almost a third smaller, and a
  first build needs neither Ninja nor a download of Skia. In the npm packages
  the notices of the Rust crates are in `third-party/rust` now.
- The engine looks for installed fonts by itself. It finds the same ones as
  before. If the system can't be asked, the error says why.
- Previews show a draft while something moves: while a film plays, while you
  scrub or hover over the timeline, and while you drag a layer. The finished
  frame follows as soon as it stops. `nothing render`, thumbnails and exports
  are always finished.
- A frame that the graphics card gave up on is painted again on a fresh start
  of the card. If that fails too, the error says why and which scene it was.
  On a Mac such a frame used to be shown or exported with parts missing.

**Shaders and filters**

- A layer or a camera can have a [shader of your own](../ncf/spec/filters.md#shaders):
  a WGSL function in a file beside the scene, with numbers and colors that the
  scene sets and keys. It works in the units of what it is on, wherever that is
  moved, turned or enlarged. `bounds()` tells it how large that is, so one file
  fits a wide sign and a small coin. The
  [Python and JavaScript SDKs](../sdk/README.md) can link one, too. A mistake
  names the file, the line and the reason, or the control. `nothing check` finds
  most of them and runs nothing. One that takes too long ends with an error, and
  isn't tried again and again. The rules are provisional.
- The shaders of a project run only with your consent, because a shader is a
  program. The desktop app asks once for each film, or for a scene without one,
  and keeps the answer on your computer. **File → Run This Project's Shaders**
  changes it. `nothing render`, `thumbnail`, `export` and `editor`, the native
  player and `nothing-host` take `--allow-shaders`.
- A camera can have a [`<filter>`](../ncf/spec/filters.md#on-a-camera) of its own, with
  every blur and shadow that a layer can have. It works on the finished picture
  of the camera's scene. Past the frame the colors at its edge go on, so a blur
  leaves no dark rim. This is provisional, too.

**Pictures**

- [Linked SVGs](engine/paint/svg/README.md) in fills, masks and meshes now
  use the same painter as the rest of the scene. Their edges can change
  slightly, especially where strokes overlap. The SVG reader also picks up
  the 0.51 fixes for filters and gradients. An existing project needs no
  changes.
- Strokes and trims are exact at any size. The edge of a stroke could be off by
  a fifth of a unit. A stroke that is wider than the bend it follows fills the
  middle of it, where it used to leave a hole.
- No thin line shines through where shapes meet or cover each other exactly.
- A blur or a shadow can be as wide as you like. Those wider than 532 pixels
  used to look as if they had 532.
- Planes that are out of a camera's focus blur smoothly. A strong blur used to
  show copies of the picture.
- A shadow without any blur stays crisp while it moves slowly. It used to jump
  from pixel to pixel or turn soft in between.
- Blurs, shadows and glass look right on a steeply tilted plane. All of the
  plane used to smear, or it vanished.
- Text on a steeply tilted plane stays readable. A plane too large to draw in
  full detail spends that detail on its artwork, not on the empty ground.
- A backdrop blur at the edge of the frame keeps its colors when its group has
  a shadow that falls far, or a wide blur. It used to get a dark rim there.
- A scene with a masked group can leave the frame. The frame used to fail with
  "backdrop mask has no viewport".
- A masked group can be turned while it is scaled down to almost nothing. The
  frame used to fail with "backdrop mask transform is singular".
- A scene can hold hundreds of masked images. Such a scene used to lose the
  graphics card on its first frame.
  ([#212](https://github.com/gridaco/nothing/issues/212))
- A brushed stroke in groups that stretch it far more one way than the other
  paints in a fraction of a second. It could take minutes.
- Scenes with many keys render faster because the engine reads each scene file
  once instead of on every frame.
- Scenes with hundreds of words play several times as fast. The engine used to
  set nearly every word anew for each frame, even when nothing about it had
  changed.
- Scenes with hundreds of brush strokes render a little faster. The engine used
  to work out most points along a stroke four times for each frame.
- Of a scene that is larger than its film, only the part that shows is painted,
  unless a camera moves over it. Heavy scenes render faster that way.
- A brush whose PNG file is cut off or damaged is an error now, and the message
  names the brush. It used to paint a part of the file, or nothing.
- On Windows neither a scene nor a timeline can name a file from the root of a
  drive any more, such as `/art/hand.png`. A timeline can't name one on another
  drive or on a server either. All of them are relative, and other systems never
  took such a name.

**Footage and exports**

- Exported films match the preview. Export applied the Rec. 709 camera curve,
  which crushed shadows. It now keeps the preview's colors and tags the file as
  sRGB. The engine takes these files back as footage.
- An export that stops says at which frame. It used to blame the encoder for a
  frame that couldn't be painted.
- Others can open an exported film, the files of a new one and the scenes that
  the editor creates, like any new file of yours. Only you could read them.
- Films with movies in them play far more smoothly. For most movies the graphics
  card now does the last step, which took the processor longer than reading the
  file. A movie on the timeline that is larger than the film gains less.
- Footage inside a scene stays smooth when it is enlarged or turned, like a
  still. An enlarged clip used to show square pixels.
- Footage inside a scene stays smooth when it shrinks. Small clips used to
  flicker and show jagged edges.
- A movie shows at an odd width or height, too, for example in a film that
  measures 853 by 480 pixels. It used to give an error in place of the picture.
  For the same reason the timeline showed nothing of movies of some sizes, such
  as 2560 by 1600.

**Editor and app**

- Arrow keys move the selected layer in the app again. The layer did move in
  its file, but the app refused the answer. Then nothing else worked until the
  film was closed and opened.
- The app can open and edit a film that has a soft line break (U+2028) in a
  text, a marker or the name of a file. Text that you paste from another app can
  hold one. The film used to close with an error about JSON.
- Selecting and dragging are quick in a scene with thousands of layers, also many
  of them together. The editor used to read the whole scene again for each layer,
  so a drag could take seconds to begin.
- Typing stays quick in a long text whose font lacks the letters, such as Korean,
  Japanese or Thai in Helvetica Neue. With 240 letters in it, each new one could
  take seconds.
- A text with half an emoji no longer closes the film when you paste it. Another
  program can cut one in two. The half shows as a replacement character.
- A scene or a composition that you bring into a film from its folder can be
  changed like the others. Changes to such a scene were never saved, and some
  later ones to other scenes weren't either. A composition couldn't be changed
  at all, and renaming one of its markers closed the film.
- You can trim a clip inside a composition that the film also shows in part. If
  that part cut off the end of the clip, the film closed with an error.
- With `--manual-save`, a draft is saved whole when you drop a picture into a
  composition and then take that composition out of the film. The save used to
  stop at the picture, and what came after it wasn't written.
- If a newly linked file can be read but not painted, the editor goes on as
  soon as you mend it. It used to need a reload by hand.
- The list of media works with a named pipe in the film's folder. The editor used
  to wait for the pipe and answered nothing more.
- Edits, undo and redo are quick in a scene with movies that is open by itself,
  as they are in a film. Each one used to read the movies again from start to
  end. The native player did that, too, whenever a file changed on disk.
- You can select a layer in a window that is wider than 8,192 pixels, across
  several large screens. The editor used to lose its connection there.
- A marquee in the editor finds every layer that it touches. It could miss very
  large ones.
- Turning or moving a layer in the editor writes only the values that change.
  It could also write a move of 0.000000001.
- The editor paints the outline, the handles and the labels of a selection on
  the graphics card, too. They follow faster in a large window. The digits of
  a turned label used to stand unevenly. The native player does the same with
  the strip under a film.
- A PNG that is stored lying on its side is no longer cropped when you drop it
  into a film. The new scene used to have the size from before the turn.

**For hosts and scripts**

- For hosts that embed the editor kit: pass `shaders` to `bindViewer`.
  `NativeSession.beginOpening` takes its options as one object now, like
  `NativeSession.open`.
- Hosts can seek while an export runs. `seek` used to fail with "export in
  progress", so a film that an export stopped would have kept its draft.
- For hosts of the editor: the reply to `layerGeometry` has no `clips`, and its
  `visibility` is never `empty`. Both belonged to kinds of layers from before
  `.nothing` files, which no film can hold.
- For scripts that read the `receipt.json` of `nothing render`: `ncf_paints`
  counts the scenes that were painted for a frame, and `ncf_hits` those that
  were still there. They replace `raster_paints`, `graphic_uploads`,
  `ncf_gpu_paints` and `raster_hits`. Everything about titles and other kinds of
  layers from before `.nothing` files is gone, and with it the fields
  `paragraph_lines`, `reused_paragraph` and most of `request`. They said the
  same for every film.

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

The earlier names have no aliases. Update the command, imports and
native packages together. The [original upgrade table](../archive/cutover.md)
is available with the release records.

| Integration | Use from 0.9.10 |
| --- | --- |
| CLI | `nothing` |
| Executable overrides | `NOTHING_BIN`, `NOTHING_HOST_BIN` |
| Python editor | `from nothing.editor import Project` |
| Python executable selection | `Project.open(path, executable=...)` |
| JavaScript runtime selector | `import { resolveRuntime } from 'libnothing/runtime'` |
| Editor package | `@nothing-sdk/editor` |
| Native packages | `@nothing-sdk/runtime-<platform>`, installed by `libnothing` |

## 0.9.9

This was the first coordinated release of `libnothing` on npm and PyPI.
It moved the native selector to `libnothing` and shipped the Python editor
under its previous import name. For the earlier timestamp helpers, use
`libnothing@0.1.1`. See the [archived instructions](../archive/cutover.md)
for the CLI and editor names used in that release.

## 0.9.8 candidate

This is the first native npm candidate with character rigs and brushed strokes.
The NCF and timeline versions stay unchanged.

**Character rig and motion**

- Build a character with the [Pip tutorial](docs/character-motion.md). Nothing validates and renders [Level 1 rigs](../ncf/spec/README.md#character-and-rig-motion) in every build, including shape keys, skinning, two-bone IK, painted meshes, warps and springs.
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
- Review existing `circle` and `ellipse` animations. Trim and `along` now measure from the rightmost point, as the format specifies. Earlier Nothing builds measured from the top.

### Earlier changes

- The project preflight subcommand was renamed from `validate` to `check`.
- The native npm runtimes bundle an H.264/AAC MP4 export helper for macOS arm64, Linux x64 GNU, and Windows x64.
- The preview package selects a native Windows x64 editor runtime alongside macOS arm64 and Linux x64 GNU.
- New `.timeline` files start with `#timeline 0.9`. Existing unversioned timelines open and retain their header when edited.
- A timeline can declare its display name on the composition line. The opened timeline supplies the project name, and the `timeline rename` subcommand can update any timeline by path.
- The native workspace grouped the CLI, example films and Python package together. See the [archive](../archive/cutover.md) for the original paths.
- Editable scenes use the current NCF `.nothing` vocabulary. New projects, media drops, the native editor and Python share its source-preserving read and write path.
- Named NCF 2D cameras support pan, zoom, roll and held cuts on the scene clock.
- Launch the Electron editor with `just editor` to open, create, or resume a recent project. Pass a project path to open it directly.
