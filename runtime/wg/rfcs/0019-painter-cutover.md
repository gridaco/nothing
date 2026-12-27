# RFC 0019 — Nothing's own 2D painter replaces Skia

**Status: approved on 23 December 2026, and implemented.** The format
owner reviewed the [shader contract](#your-own-shader) on 27 December.
That added `bounds()` and the reserved names. The contract stays
provisional and may change. Of [the finish line](#the-finish-line), the
review films on Windows are still open, and so are whole scenes in the
preview on Windows and Linux. No slower machine was available, so that
measurement is skipped. Finished frames of the scenes in the repository
look the same on Windows and Linux as on macOS wherever the fonts are
the same, and the painter's own tests cover the faster quality of the
preview there. So far all of that ran only on machines that paint in
software. Apart from what the review added, the rest of the text is the
decision as it was approved.

The native engine will paint every 2D picture itself, in the preview and
in exports. Skia leaves completely. The change reaches people in one
step, once it has passed [the finish line](#the-finish-line).

One new feature comes with it: an author's own shader, on a layer or on
a camera. **It adds two elements to NCF and lets a camera own a
filter.** Replacing Skia by itself needs no change to NCF, and
`.timeline` doesn't change at all.

N2 keeps its own Skia under its
[freeze contract](../../../n2/AGENTS.md#the-freeze-contract-v1). 3D
already has its own renderer and is not part of this work.

## What stays and what changes

| | |
| --- | --- |
| Stays the same | Layout, line breaks, colors, blending, layer order, masks, blur size and timing. |
| May change | Single pixels along edges. The hairlines that show between some touching shapes go away. |
| Changes on purpose | Footage inside a scene shrinks and enlarges smoothly. NCF doesn't say how footage is scaled, so the format stays as it is. |

Existing films switch without a setting and look the same to the eye.
The yardstick is today's own two painters, on the graphics card and on
the processor. A frame passes when ours is about as close to today's
picture as those two are to each other. A person looks at every frame
that doesn't pass, in motion and at normal size, and decides.

A preview may show a draft while something moves. When the picture
stops, it shows the finished frame. An export is always finished.

On a fast Mac, moving through a film should show it nearly finished. A
film full of video still waits for its video to be read. No other
machine gets a promise until one has been measured.

## Where things live

| | What it decides |
| --- | --- |
| Scene, `.nothing` | How things look, including which shader a layer or a camera uses. |
| Timeline, `.timeline` | Placement, tracks and timing. It never decides how things look. |
| Frame description | What one frame shows. The engine works out every shape, picture, effect and camera for that moment before it paints anything. |
| Painter | How a description becomes pixels. |

The first two are files, and people write them. The other two stay
inside the engine and can be rewritten at any time, as long as the
finish line still holds. The frame description is new. Three rules keep
later work possible:

1. It is complete. Painting never goes back to the scene for more.
2. It says where each thing stands. File order is not assumed to be
   picture order, because tilted planes can already cross.
3. It keeps the camera's movement apart from each thing's own. Motion
   blur will need both.

## Your own shader

**Provisional. The format owner reviewed it on real shots, and it may
still change.** Its format, its SDK calls and its painting code stay
apart from each other and from the rest of the painter, so the contract
can be redone by itself.

A look is its own WGSL file. The scene links it as one more step in the
[`<filter>` list](../../../ncf/spec/filters.md), on a layer or on a
camera. A layer here is a shape, a group, or a placed clip or scene.

```xml
<group id="knitter">
  <filter>
    <shader href="../looks/pencil.wgsl">
      <param name="amount" value="0">
        <animate attributeName="value" fill="freeze">
          <key frame="46" value="0" ease="linear"/>
          <key frame="64" value="1"/>
        </animate>
      </param>
      <param name="paper" value="#F6EFE0FF"/>
    </shader>
  </filter>
  …
</group>

<camera id="wide" center-x="840" center-y="486" zoom="1.25">
  <filter><shader href="../looks/tv.wgsl">…</shader></filter>
</camera>
```

```wgsl
fn effect(p: vec2f, color: vec4f, amount: f32, paper: vec4f) -> vec4f
```

```python
pencil = knitter.shader("../looks/pencil.wgsl", amount=0, paper="#F6EFE0FF")
pencil.amount.linear([(46, 0), (64, 1)], fill="freeze")
```

JavaScript gets the same two calls.

| Added to NCF | Meaning |
| --- | --- |
| `<shader href="…">` in a `<filter>` | One step in the list, like `<blur>`. The link is resolved like any other in the scene. |
| `<param name="…" value="…">` in a `<shader>` | One control: a number, or a color written `#RRGGBBAA`. Its `value` can be keyed. |
| `<filter>` in a `<camera>` | Works on the scene's finished picture, after focus blur. Only the camera in use applies, and only to its own scene. |

The rules:

1. **Inputs.** The first two are the point and the color there. Every
   one after them is a control: `f32` is a number and `vec4f` a color.
   The scene gives every control a value. One that is missing,
   misspelled or of the wrong kind is an error that names it.
2. **Units.** On a layer, the point is in the layer's own units, so the
   look moves, turns and grows with it. On a camera it is in the
   frame's units, so the look keeps its size on the screen.
3. **Color.** Linear and premultiplied, as in every other filter step.
4. **Time.** There is no built-in clock and no memory of earlier frames.
   A look moves because a control is keyed, so jumping to a frame gives
   the same picture as playing to it.
5. **Nearby points.** `source(q)` gives the color of the same picture at
   another point. Past the edge, a layer reads as transparent and a
   camera repeats the edge of the frame, as NCF's
   [blurs](../../../ncf/spec/filters.md#operations) do. A file that calls
   `source` runs only in Nothing.
6. **The box.** A look paints inside the box around the picture it
   receives. `bounds()` gives that box: left, top, width and height, in
   the same units as the point. So one file fits artwork of any size. To
   go further, as an outline does, the file adds a second function,
   `reach`. It takes the same controls and answers how far. `bounds()`
   leaves that out. It runs only in Nothing, like `source`, and names
   that begin with `nothing_` are kept for functions that come later.
7. **Errors.** The message names the file and the line or the control.
   The preview keeps the last good picture and shows the error. An
   export stops.
8. **Trust.** A shader is code. A project you don't trust runs none of
   its shaders until you say yes.

The three additions join NCF as [Level 2](../../../ncf/spec/README.md#level-2)
rules. A reader that doesn't know them refuses the scene and names the
element. The standalone previewer writes SVG, which can't hold a shader,
so it refuses too. Its best-effort mode draws the layer without the look
and says so. The normative text lands with the code, marked provisional,
with the small example, visible result and expected edit that
[NCF's doctrine](../../../ncf/DOCTRINE.md#evidence-for-a-design-decision)
asks of every addition.

A look in a `<filter>` repaints a finished picture. It never moves
shapes. A shader that does would be another kind, with rules of its own.
How a look meets a group with depth is undecided. The first version can't
reach a fill or a stroke by itself, what is behind a layer, earlier
frames, another picture or a blurred copy. A look for a whole film is
linked from the camera of each scene.

Other tools draw the same lines. SwiftUI's
[color shaders](https://developer.apple.com/documentation/swiftui/view/coloreffect%28_:isenabled:%29)
take a position, a color and then the author's own inputs. Figma puts a
shader [on a layer](https://help.figma.com/hc/en-us/articles/41175721167767).
Godot keeps [color apart from moving points](https://docs.godotengine.org/en/stable/tutorials/shaders/introduction_to_shaders.html).

## The order

| Stage | Done when |
| --- | --- |
| 1. Describe each frame before it is painted | Today's painter works from the description alone, and no picture changes. |
| 2. Our painter | It draws everything NCF has, and Skia no longer paints scenes. |
| 3. Your own shader | Both shader shots run in the preview and in exports. |
| 4. Skia's other jobs | No program we ship calls Skia. |
| 5. Delete Skia | No build, test, notice or page needs it. |

- **One branch.** All of it happens on one branch, which merges once. No
  release has two painters.
- **Replace, then delete.** Each part of Skia goes only when its
  replacement matches the reference, a program built from the last
  commit before this work.
- **No shortcuts.** No feature is dropped and no check is
  loosened on the way.

## What Skia does today

| Job | Where it goes |
| --- | --- |
| Painting scenes: fills, strokes, gradients, pictures, footage, masks, blends, filters, glass, shadows, brushes, bent pictures and tilted planes | Our painter, in stage 2. It takes its outlines from Skia until stage 4. |
| Outlines: turning a stroke into a shape, measuring along a path, merging shapes, finding the shape under the pointer | Our own code, in stage 4. `kurbo`, already in the engine, handled strokes, lengths and trims in [an earlier study](https://github.com/gridaco/nothing/issues/154). Merging shapes is untested. |
| Finding installed fonts, and a stand-in for a missing letter | A font lookup that doesn't need Skia, in stage 4. Scenes already lay out their text and [paint letters as shapes](../../../ncf/spec/text.md) without Skia's layout. |
| Reading PNG and JPEG files that are brought in as media | The [reader scenes already use](../../../ncf/shared/image/src/lib.rs), in stage 4. It has to keep [every promise the import makes](../../spec/image-formats.md#native-media-import). |
| The editor's handles, guides and labels, and the player's timeline strip | Our painter, in stage 4. |
| A live drawing on a 3D object | Our painter, in stage 4. No film can reach it yet, but [hybrid shots](https://github.com/gridaco/nothing/issues/215) will need it, so it is not dead code. |
| The older title path and Skia's paragraph layout | Removed. No film can reach them. |
| Older kinds of picture: rectangle, path, image, SVG and label | Checked first. No document seems to reach them. What they still carry is written down before they go. |
| The build option for its second painter, and the switch between the two | Go with stage 2. |
| Legal notices and pages that name Skia | Go with stage 5. |

## What changes for hosts

These change when the branch merges, together with the
[render request contract](../../spec/render-requests.md#render-policy-and-diagnostics).

| Today | Without Skia |
| --- | --- |
| A host can ask for the graphics card or the processor to paint. `NOTHING_SKIA_GPU=0` makes the processor the default. | There is one painter. Asking for the processor is an error, not a quiet substitute. |
| When the graphics card fails to paint a frame, best effort paints it once on the processor. | That frame fails and says why. A lost graphics device still gets one retry on a fresh one. |
| A render receipt names its painter, `cpu` or `gpu`. | It always says `gpu`. The field stays, because the published Python SDK refuses any other word. |
| Some tests paint without any graphics device. | They use a software one, as the Linux release checks already do. |

Every render already needs a graphics device to stack its layers. Our
painter has to run on every device the engine accepts today.

## The finish line

The branch can merge when all of these hold:

- The four review films, and every scene in the repository that today's
  engine can draw, pass on macOS, Windows and Linux, in the preview and
  in exports. Two of the films are in
  [gridaco/examples#1](https://github.com/gridaco/examples/pull/1). The
  other two aren't published yet.
- Two shader shots run there too: a character as a trembling paper
  cut-out, on a layer, and a TV picture that rolls and tears, on a
  camera.
- The [masked TV scene](https://github.com/gridaco/nothing/issues/212)
  that loses the graphics device today exports. There is no second
  painter to fall back on.
- A slower machine has been measured.
- The format owner has reviewed the shader contract.
- No build, program or test of the native engine calls Skia.

The last release with Skia stays available, so that pictures can still
be compared with it.

## What is known so far

A throwaway painter was compared with today's engine on one Apple M4
Pro. It never ran inside the engine.

- **Films.** 19 of our 22 match. One of those was judged by eye, because
  it sits just over the measured limit. Of the other three, two need
  tilted planes or a depth camera, and one looks cleaner in ours.
- **Scenes.** 289 match, of the 312 that can run from the engine's
  examples and from NCF's examples and conformance cases. The other 97
  scenes in the repository weren't run. Reading them turned up no
  further missing feature.
- **Still missing.** Tilted planes and depth cameras, which the starter
  project uses, painted masks, inner and box shadows, and some scattered
  brushes.
- **Speed.** It paints each frame several times, shifted by less than a
  pixel, and averages the results: 8 times while moving and 64 for a
  finished frame. Moving frames took from a quarter of today's time to a
  third longer. Finished frames took from half of today's time to over
  five times as long, so they are not faster yet. Both painters were
  timed with the faster scene reading in the [changelog](../../CHANGELOG.md).
- **Not tested.** Windows, Linux, slower machines, and merging shapes
  without Skia. A shader linked from a scene has run only in a browser
  trial.

It also taught four things the real painter has to keep:

1. Smooth the edges in a scene's stored colors, then stack scenes in
   linear light, as today. Smoothing in linear light made light type up
   to 8% heavier.
2. Read textures and grain once per pixel. Otherwise grain goes soft.
3. Copy what is behind glass once and share it. Separate copies cost
   more, and nobody could see a difference.
4. Keep glows in more than 8 bits. Otherwise a glow ends in a faint
   outline.

## What this replaces

- [gridaco/nothing#154](https://github.com/gridaco/nothing/issues/154)
  proposed this move but kept Skia for text layout. Scenes now lay out
  their own text, so nothing is left for it to do. Colors blend as they
  do today. NCF now defines
  [brightness masks](../../../ncf/spec/graphics.md#mask-on-a-shape), and
  says that a letter with only color artwork is reported, not painted.
- RFC 0016, an early draft on shaders, left the tree on 20 December
  2026. Three of its rules live on here: no memory between frames, the
  last good picture after an error, and an explicit yes for project
  code. Its first trial could only thin a picture, with one control.

Flutter made the same move. It
[removed Skia on iOS first](https://flutter.dev/blog/whats-new-in-flutter-3-29)
and [kept Skia's text layout](https://flutter.googlesource.com/mirrors/flutter/+/5a0a353303c7bc74268c76faaa1cc53c18990d21/docs/engine/impeller/docs/faq.md).

## Left for later

- Motion blur and glow. How a file asks for them is a separate NCF
  decision.
- Texture inside the ink of a line.
- A shader that moves shapes, and one that decides how a 3D surface
  answers light. Both wait for 3D.
- 3D itself, and whether a scene is [a stack or a space](0018-hybrid-scene.md).
  This plan forces no answer.
