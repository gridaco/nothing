---
title: Quickstart
description: Build Nothing, animate a standalone scene, and edit and export a film.
---

Use Nothing to edit and sample a standalone `.nothing` scene or to compose
scenes, media, and sound into a film. Build the native tools from the
source checkout for this walkthrough.

## Build the runtime [#install-the-runtime]

These commands target an Apple Silicon Mac with Metal. Install the Xcode
Command Line Tools, Rust through [rustup](https://rustup.rs/), and Homebrew.
[Native setup](https://github.com/gridaco/nothing/blob/main/runtime/README.md#run-the-first-film)

```sh
brew install just ffmpeg sdl2 webp ninja
git clone https://github.com/gridaco/nothing.git
cd nothing
export NOTHING_CHECKOUT="$(pwd -P)"
(cd runtime && just host-native)
export NOTHING_BIN="$NOTHING_CHECKOUT/runtime/target/debug/nothing"
export NOTHING_HOST_BIN="$NOTHING_CHECKOUT/runtime/target/debug/nothing-host"
"$NOTHING_BIN" --help
work="$(mktemp -d)"
cd "$work"
```

## Animate a standalone scene

Copy [Moving Locator](https://nothing.graphics/format/moving-locator/source.nothing)
from the checkout. This scene animates a stroke reveal and moves an arrow
along the same contour. Validate it and render frames 0 and 18.

```sh
cp "$NOTHING_CHECKOUT/ncf/docs/media/moving-locator/source.nothing" moving-locator.nothing
"$NOTHING_BIN" check moving-locator.nothing
"$NOTHING_BIN" render moving-locator.nothing --frames 0,18 --strict --out locator-before
```

Open the source in a text editor. Change the arrow's fill from `#FFC23DFF`
to `#E887F0FF`, then save and reopen the file. Check that the new color is
present. Render frame 18 again and compare
`locator-before/001-f0018.png` with `locator-after/000-f0018.png`.

```sh
"$NOTHING_BIN" check moving-locator.nothing
"$NOTHING_BIN" render moving-locator.nothing --frames 18 --strict --out locator-after
```

The arrow changes color while its movement and the stroke reveal retain
their authored keys. [Attached drawables](https://nothing.graphics/docs/format/spec/attached-drawables)

## Edit and export a film

Copy the complete Route Card film from the checkout. Its
`composition.timeline` places `route.nothing` twice over a map, using an
in-point on the second placement. Film frames 30 and 60 sample the same
moment in the route.

```sh
cp -R "$NOTHING_CHECKOUT/runtime/examples/route-card" route-card
"$NOTHING_BIN" check route-card
"$NOTHING_BIN" render route-card --frames 30,60 --strict --out route-before
```

In `route-card/route.nothing`, change the arrow's upper paint from
`#F9DE6680` to `#F5B8FF80`. Save and reopen the source. Validate the film
again, open both rendered PNGs to check the new color in both placements,
then export the edited film.

```sh
"$NOTHING_BIN" check route-card
"$NOTHING_BIN" render route-card --frames 30,60 --strict --out route-after
```

Compare `000-f0030.png` and `001-f0060.png` between `route-before` and
`route-after` before exporting. Use fresh output paths if you repeat any
render or export.

```sh
"$NOTHING_BIN" export route-card --strict --out route-card.mp4
```

Play the four-second `route-card.mp4` to review both reveals. Nothing uses
FFmpeg to encode video and audio for MP4 export. [Timeline format](https://nothing.graphics/docs/timeline) ·
[More editable films](https://nothing.graphics/docs/film/examples)

## Open a film from the editor SDK

The source checkout's editor kit provides a windowless client and Electron
bindings. With Node.js 24 or later, save this script as `review.mjs` beside
the `route-card` folder and run `node review.mjs` from the same terminal.
It opens frame 30 using the worker built above.

```javascript
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";

const client = resolve(
  process.env.NOTHING_CHECKOUT,
  "runtime/web/editor-kit/src/client/index.ts",
);
const { NativeSession } = await import(pathToFileURL(client).href);
const session = await NativeSession.open(
  process.env.NOTHING_HOST_BIN,
  resolve("route-card"),
  AbortSignal.timeout(60_000),
  { renderPolicy: "strict" },
);
try {
  const picture = await session.seek(30);
  console.log(`Frame ${picture.frame}: ${picture.width} × ${picture.height}`);
} finally {
  await session.close();
}
```

[Editor kit guide](https://github.com/gridaco/nothing/blob/main/runtime/web/editor-kit/README.md)

## Save an edit from Python

Use Python 3.11 or later. Install the authoring SDK from the same
checkout. Saved edits use the native CLI selected by `NOTHING_BIN`.

```sh
python3 -m venv .venv
.venv/bin/python -m pip install "$NOTHING_CHECKOUT/sdk/python"
```

Run this with `.venv/bin/python` from the same directory. It edits the arrow
paint in the scratch copy, validates and saves the source, and opens it again.
The indexes count XML element children from zero.

```python
from nothing.editor import Project

scene = Project.open("route-card").scene("route.nothing")
scene.set_attribute([0, 4, 1, 1, 0], "color", "#9AC7FF80")
scene.write()

reopened = Project.open("route-card").scene("route.nothing")
assert "#9AC7FF80" in reopened.source
```

## Author a scene from the source checkout

The checkout's `libnothing` authoring SDK builds scenes in memory in Python
3.11+ and in JavaScript or TypeScript on Node.js 24+. In the First Cut
exercise, you animate a light, capture the scene with `scene.freeze()`, then
revise a key and capture the new take. Save each snapshot's `ncf()` bytes
to a `.nothing` file. The matching native runtime can open each saved file
on its own or in a film.
[First Cut for Python and TypeScript](https://github.com/gridaco/nothing/blob/main/sdk/README.md#make-a-first-cut-and-a-revision)

The checkout uses `import nothing` for Python authoring,
`from nothing.editor import Project` for saved edits, and
`libnothing/runtime` for JavaScript runtime lookup. Follow the checkout
installation and validation steps with a matching native build.
[Source checkout checks](https://github.com/gridaco/nothing/blob/main/sdk/README.md#verify-a-checkout)

## Open the desktop viewer

From a terminal with the desktop prerequisites installed, run the Electron
reference app against the edited copy. The viewer opens film folders and
standalone scenes.

```sh
film="$PWD/route-card"
(cd "$NOTHING_CHECKOUT/runtime" && just editor "$film" --frame=30)
```

[Desktop setup](https://github.com/gridaco/nothing/blob/main/runtime/hosts/electron/README.md#run-the-harness)
