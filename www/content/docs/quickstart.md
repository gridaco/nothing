---
title: Quickstart
description: Install Nothing, animate a standalone scene, and edit and export a film.
---

Use Nothing to edit and sample a single `.nothing` scene or to compose
scenes, media, and sound into a film. This guide uses the native tools
shipped with [Nothing 0.9.9](https://github.com/gridaco/nothing/releases/tag/v0.9.9).

## Install the runtime

Use Node.js 24 or later. The npm selector installs a native runtime for
Apple Silicon macOS with Metal, Linux x64 with glibc 2.35 or later, or
Windows x64. On Ubuntu, install Vulkan and font libraries
(`libvulkan1`, `mesa-vulkan-drivers`, `libfontconfig1`, and
`libfreetype6`). Windows requires Direct3D 12 and the Microsoft Visual C++
v14 x64 Redistributable. [Runtime requirements](https://github.com/gridaco/nothing/blob/main/runtime/RELEASING.md)

Run these commands in a new working directory.

```sh
npm init -y
npm install --save-exact --include=optional libnothing@0.9.9
```

`resolveRuntime()` returns the worker's executable path and its directory.
The released CLI is `n4` (`n4.exe` on Windows), beside that worker. Save
this launcher as `n4.mjs` in the working directory.

```typescript
import { spawnSync } from "node:child_process";
import { join } from "node:path";
import { resolveRuntime } from "libnothing";

const { directory } = resolveRuntime();
const cli = join(directory, process.platform === "win32" ? "n4.exe" : "n4");
const result = spawnSync(cli, process.argv.slice(2), { stdio: "inherit" });
if (result.error) throw result.error;
process.exitCode = result.status ?? 1;
```

```sh
node n4.mjs --help
```

## Animate a standalone scene

Save [Moving Locator](https://nothing.graphics/format/moving-locator/source.nothing) as
`moving-locator.nothing` in the working directory. This scene animates a
stroke reveal and moves an arrow along the same contour. Validate it and
render frames 0 and 18.

```sh
node n4.mjs check moving-locator.nothing
node n4.mjs render moving-locator.nothing --frames 0,18 --strict --out locator-before
```

Open the source in a text editor. Change the arrow's fill from `#FFC23DFF`
to `#E887F0FF`, then save and reopen the file. Check that the new color is
present. Render frame 18 again and compare
`locator-before/001-f0018.png` with `locator-after/000-f0018.png`.

```sh
node n4.mjs check moving-locator.nothing
node n4.mjs render moving-locator.nothing --frames 18 --strict --out locator-after
```

The arrow changes color while its movement and the stroke reveal retain
their authored keys. [Attached drawables](https://nothing.graphics/docs/format/spec/attached-drawables)

## Edit and export a film

Download the [0.9.9 source ZIP](https://github.com/gridaco/nothing/archive/refs/tags/v0.9.9.zip).
Extract it and copy the complete `n4/examples/route-card` folder into your
working directory as `route-card`. The film's `composition.timeline`
places `route.nothing` twice over a map, using an in-point on the second
placement. Film frames 30 and 60 sample the same moment in the route.

```sh
node n4.mjs check route-card
node n4.mjs render route-card --frames 30,60 --strict --out route-before
```

In `route-card/route.nothing`, change the arrow's upper paint from
`#F9DE6680` to `#F5B8FF80`. Save and reopen the source. Validate the film
again, open both rendered PNGs to check the new color in both placements,
then export the edited film.

```sh
node n4.mjs check route-card
node n4.mjs render route-card --frames 30,60 --strict --out route-after
```

Compare `000-f0030.png` and `001-f0060.png` between `route-before` and
`route-after` before exporting. Use fresh output paths if you repeat any
render or export.

```sh
node n4.mjs export route-card --strict --out route-card.mp4
```

Play the four-second `route-card.mp4` to review both reveals. The native
runtime supplies the media tools for MP4 export. [Timeline format](https://nothing.graphics/docs/timeline) ·
[More editable films](https://nothing.graphics/docs/n4/examples)

## Open a film from the editor SDK

Install the SDK at the same version as the runtime. The SDK provides a
windowless client and Electron bindings for applications that embed Nothing.
Save this example as `review.mjs` and run `node review.mjs` beside
the `route-card` folder.

```sh
npm install --save-exact @nothing-sdk/n4-editor@0.9.9
```

```typescript
import { resolve } from "node:path";
import { NativeSession } from "@nothing-sdk/n4-editor/client";
import { resolveRuntime } from "libnothing";

const session = await NativeSession.open(
  resolveRuntime().executable,
  resolve("route-card"),
  AbortSignal.timeout(60_000),
  { renderPolicy: "strict" },
);
try {
  const picture = await session.seek(30);
  console.log(`Frame ${picture.frame}: ${picture.width} × ${picture.height}`);
} finally {
  await session.close();
  await session.closed;
}
```

For an Electron window with a timeline and preview, see the
[published editor SDK guide](https://www.npmjs.com/package/@nothing-sdk/n4-editor/v/0.9.9).

## Save an edit from Python

The [0.9.9 Python wheel](https://pypi.org/project/libnothing/0.9.9/)
requires Python 3.9 or later, POSIX file locking, and the native CLI.
The published package lists macOS. On macOS, set `N4_BIN` to the installed
CLI and create a virtual environment in the working directory.

```sh
export N4_BIN="$(node --input-type=module -e 'import { join } from "node:path"; import { resolveRuntime } from "libnothing"; console.log(join(resolveRuntime().directory, "n4"));')"
python3 -m venv .venv
.venv/bin/python -m pip install 'libnothing==0.9.9'
```

Run this with `.venv/bin/python` from the same directory. It edits the arrow
paint in the scratch copy, validates and saves the source, and opens it again.
The indexes count XML element children from zero.

```text
from n4 import Project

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

## Build the CLI or desktop from source

For contributor builds, use `just host-native` from `runtime/` and run the
resulting `target/debug/nothing`. The checkout also builds the
compatibility names `n4` and `n4-host`. The source-built Electron desktop app opens
both film folders and standalone scenes. From `runtime/`, run
`just editor examples/route-card --frame=30` with the desktop prerequisites.
The documented packaged desktop checks use Apple Silicon macOS with Metal.
[Native build setup](https://github.com/gridaco/nothing/blob/main/runtime/engine/README.md#build-and-run) ·
[Desktop setup](https://github.com/gridaco/nothing/blob/main/runtime/hosts/electron/README.md#run-the-harness)
