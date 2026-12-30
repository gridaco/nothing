# libnothing for JavaScript and TypeScript

Author animated [NCF scenes](https://github.com/gridaco/nothing/tree/main/ncf)
in memory with Node.js 24 or later. The JavaScript API is experimental and
covers a subset of the [Python SDK](https://github.com/gridaco/nothing/tree/main/sdk/python).
It has no paths, no rotation, no blur, no shadows and no curves between keys yet.
Choose Python for a drawing that needs one of them.
Authoring runs without a native runtime. ESM imports include TypeScript declarations.

In a fresh project, run `npm install libnothing`. Save the example as
`dot.mjs` and run `node dot.mjs`. npm also installs the native runtime on
supported platforms. Add `--omit=optional` to install just the authoring
tools. Keep the lockfile with your script. If you upgrade from 0.9.9, move
both `resolveRuntime` and the `NativeRuntime` type to `libnothing/runtime`.
The root entry point now exports the authoring tools.

[SDK manual](https://nothing.graphics/docs/sdk) · [Work from source](https://github.com/gridaco/nothing/blob/main/sdk/README.md#verify-a-checkout)

## Play a gesture twice

```js
import { writeFileSync } from 'node:fs';
import { Scene, ratio, seconds } from 'libnothing';

const scene = new Scene(320, 180, { fps: 24, background: '#202036FF' });
const dot = scene.group();
dot.circle({ at: [160, 132], r: 18, fill: '#FF8054FF' });

const hop = scene.action('hop', { duration: 12 });
const bounce = hop.linear(dot.y, [[0, 0], [6, -84], [12, 0]]);
hop.play({ start: 0 });
const again = hop.play({ start: seconds(1, 2) });
const firstCut = scene.freeze();

bounce.setKey({ frame: 6, value: -60 });
again.retime({ start: 16, rate: ratio(3, 2) });
writeFileSync('dot.nothing', scene.freeze().ncf());
```

Both hops now rise 60 pixels. Only the second hop changes timing. It starts
at frame 16 and takes eight frames. `firstCut.ncf()` still returns the
original bytes. Use integer frame addresses, `seconds(n, d)`
for exact times and `ratio(n, d)` for fractional rates. Both factories accept
safe integers or `bigint`. Omit untouched fields when revising a play.
Rejected changes leave the previous timing intact.

## Write a line of text

```js
import { writeFileSync } from 'node:fs';
import { Scene } from 'libnothing';

const scene = new Scene(320, 180, { fps: 24, background: '#202036FF' });
const title = scene.group({ at: [160, 100] });
const line = title.text('Night ', {
  at: [0, 0], font: 'Helvetica', size: 32, weight: 700, anchor: 'middle', fill: '#FFFFFFFF',
});
const word = line.span('boat', { fill: '#FFC773FF' });
word.fill.linear([[0, '#FFC773FF'], [24, '#FF8054FF']], { fill: 'freeze' });
writeFileSync('title.nothing', scene.freeze().ncf());
```

A line needs all six options. `at` is the middle of its baseline, and `anchor`
takes only `'middle'` so far. `font` names a family that is there wherever the
scene is painted. Write the line at `[0, 0]` and move its group. Then a
[shader](#repaint-a-picture-with-your-own-shader) on the group moves along.

## Choose an operation

- Use `scene.group()` for nested groups, circles, rectangles and centered
  single-line text with colored spans. Text and span copy preserve literal
  tabs. Each tab occupies four spaces in layout. Colors use `#RRGGBBAA`. A helper can
  read `group.fps` before adding children, even on an unfinished scene.
  This read-only ratio has exact `bigint` numerator and denominator fields.
- Add motion through a property or action. Keep the track returned by
  `linear` or `hold` to revise an existing key in its authored unit.
  A property shortcut such as `dot.y.setKey` requires a single ordinary
  track. Action keys always require the returned track.
- Use `shader` on a group, a link, a checked placement or the camera to
  repaint it with your own function in a WGSL file.
  [Repaint a picture](#repaint-a-picture-with-your-own-shader) (provisional).
- Use `scene.sequence('actor.nothing', { start: 0, duration: 48 })` for a
  relative link. The caller supplies referenced files. Run `nothing check` on the
  saved document to validate links, control names and source clocks.
- Use `controls(bytes)` or `controls(firstCut)` to discover the declared
  frame rate, actions and bounded morph inputs in one document.
- Use `new Shot('dot', firstCut, { frames: 24 })` with `Composition.place`
  for checked frame windows and independent performances of a shared source.
  All shots must match the composition clock. A placement can delay an
  action or set a parameter. Pass a zero-frame delay or a `null` parameter
  to clear it. `composition.files()` returns a map of file names to bytes,
  including `main.nothing`. The caller owns file I/O.

Native validation, rendering and editor sessions live in Nothing.

## Repaint a picture with your own shader

A shader is a function of yours in a WGSL file. It gets a point and the
color there and returns the color you want instead. Here a boat turns into
a pencil drawing, then night falls over the whole picture. The calls and
the [rules for the file](https://github.com/gridaco/nothing/blob/main/ncf/spec/filters.md#shaders)
are provisional.

```js
import { mkdirSync, writeFileSync } from 'node:fs';
import { Scene } from 'libnothing';

const scene = new Scene(320, 180, { fps: 24, background: '#BFDCEBFF' });
const boat = scene.group({ at: [160, 110] });
boat.rect({ at: [0, 14], width: 120, height: 28, radius: 8, fill: '#B9552FFF' });
boat.rect({ at: [22, -46], width: 44, height: 76, radius: 0, fill: '#F7F1DCFF' });
const pencil = boat.shader('looks/pencil.wgsl', { amount: 0, paper: '#F6EFE0FF' });
pencil.amount.linear([[12, 0], [36, 1]], { fill: 'freeze' });

const view = scene.camera('view');
const dusk = view.shader('looks/dusk.wgsl', { amount: 0 });
dusk.amount.linear([[48, 0], [72, 1]], { fill: 'freeze' });
writeFileSync('boat.nothing', scene.freeze().ncf());

mkdirSync('looks', { recursive: true });
writeFileSync('looks/pencil.wgsl', `
fn effect(p: vec2f, color: vec4f, amount: f32, paper: vec4f) -> vec4f {
    let stripe = smoothstep(0.35, 0.65, abs(2.0 * fract((p.x + p.y) / 6.0) - 1.0));
    return mix(color, mix(color, paper * color.a, stripe), amount);
}
`);
writeFileSync('looks/dusk.wgsl', `
fn effect(p: vec2f, color: vec4f, amount: f32) -> vec4f {
    return mix(color, color * vec4f(0.05, 0.08, 0.2, 1.0), amount);
}
`);
```

A shader is a program, so the engine runs those of a file only if you say so.
`nothing check` runs none and needs no consent.

```sh
nothing check boat.nothing
nothing render --allow-shaders boat.nothing --frames 0,36,72 --out boat
```

- Every input after the first two is a control. Give each one a value by
  name, a number for an `f32` and a color for a `vec4f`. The returned
  handle has one property for each and no other. Keys keep the kind of the
  first value.
- The call refuses the names that WGSL reserves and those that the engine
  uses. The engine has `p`, `color`, `source`, `bounds` and all names that
  begin with `nothing_`.
- On a group, a link or a placement, `p` is a point in its own units.
  Circles and rectangles return no handle here. Put one in a group to
  repaint it alone.
- One file fits a picture of any size. In it `bounds()` gives the left edge,
  the top edge, the width and the height of what the shader repaints. So
  `(p - bounds().xy) / bounds().zw` goes from 0 to 1 across it.
  [What counts](https://github.com/gridaco/nothing/blob/main/ncf/spec/filters.md#where-it-paints)
- `scene.camera(name, { center, zoom, roll })` shows the scene through one
  still camera. Its shader works on the finished picture, and `p` counts
  from the top left corner of the frame. Moving cameras and cuts belong
  to the Python SDK for now.
- The path is relative to the `.nothing` file. Neither the call nor
  `freeze()` opens it. A mistake in the WGSL file, or a control that is
  missing or misspelled there, shows when the drawing is checked or painted.

## Supply keys and recover from an error

Pass an array of `[time, value]` pairs in strictly increasing time order.
Use an integer frame or `seconds(...)` for each time. A property or action
track needs at least two pairs. A placement parameter accepts one or more.
In TypeScript, use `as const` or the exported `Keys` type for a saved array.

The writer captures the array and each pair once. If you have a finite
iterator, save all its rows as arrays before calling the writer. It
refuses arrays that are themselves iterators, including coordinate pairs.
An error at `keys[2].time` means the third address needs attention. Repair
the data and retry on the same property. Keep the track for later edits.

In earlier builds, a noninteger frame could raise `RangeError`. It now
raises `TypeError`, as does an unsupported container or malformed pair.
An out-of-bounds integer, a length mismatch, too few keys or keys out of
order raise `RangeError`. Check both if you recover from invalid input.

## Revise one use of a source

A link starts at source time zero unless you pass `sourceStart` in exact
seconds. Its parent start, duration and crop edges each accept frames or
`seconds(...)`. Here the first six frames are removed while the picture at
frame 6 stays in place.

```js
import { Scene, seconds } from 'libnothing';

const page = new Scene(320, 180, { fps: 24 });
const link = page.sequence('train.nothing', {
  start: 0, duration: 24, sourceStart: seconds(1, 2),
});
link.crop({ start: 6 });   // Keep [6, 24). Frame 6 still shows source 3/4s.
link.move({ start: 9 });   // Move those pictures to [9, 27).
link.slip({ sourceStart: seconds(1) }); // Frame 9 now shows source 1s.
link.replaceWindow({ start: 2, duration: 26, sourceStart: seconds(1, 4) });
console.log(String(link.sourceTime(2))); // 1/4s
```

`Composition.place` offers the same edits in integer frames. For example,
`use.slip({ sourceStart: 24 })` selects source frame 24 at the current
start. The whole selection must fit the declared shot length. A link has
no declared length.

Supply `start`, exclusive `end` or both to crop within the current interval.
If the new duration falls between frames, the link saves it in exact seconds.
To extend the interval, supply all three fields to `replaceWindow`. Each edit
updates the same handle and returns `undefined`. Other uses, parent keys and
earlier captures stay in place. A failed edit leaves the last good selection
available for retry.

On either handle, `sourceTime(at)` accepts a parent frame or `seconds(...)`
and returns exact source seconds. It throws `RangeError` outside the active
interval, including at the exclusive end.

## Locate a native runtime

The `libnothing/runtime` entry point selects the Nothing editor runtime for
Apple Silicon macOS, Linux x64 with glibc, and Windows x64. Each release
pins its optional native packages to the same version.
To embed the editor, install matching packages
with `npm install --save-exact libnothing@VERSION @nothing-sdk/editor@VERSION`.
Include optional dependencies so npm can install the matching platform package.

The Windows runtime requires Direct3D 12 and the Microsoft Visual C++ v14 x64
Redistributable on a supported x64 edition of Windows 10 or 11.

Import `resolveRuntime` from `libnothing/runtime`. Pass the returned absolute
`executable` path for `nothing-host` to the editor SDK's Main binding.
The selector throws if the platform or runtime is unavailable.

Use the separate `nothing` CLI in the same runtime directory. On Windows,
use `nothing.exe` and `nothing-host.exe`.

On Apple silicon Macs the native package includes the editable
[Afterglow scene](https://github.com/gridaco/nothing/tree/main/runtime/examples/afterglow)
and the N3 renderer. From your installed project, copy the scene and try
one frame in motion and at full quality. Each run creates its own folder.

```sh
bin="$(node --input-type=module -e 'import {resolveRuntime} from "libnothing/runtime"; console.log(resolveRuntime().directory)')"
work="$(mktemp -d ./afterglow.XXXXXXXX)"
cp -R "$bin/../examples/afterglow" "$work/shot"
"$bin/nothing" render "$work/shot/main.nothing" --frames 36 --out "$work/draft"
"$bin/nothing" render "$work/shot/main.nothing" --frames 36 --final --out "$work/final"
```

[Native source and host contract](https://github.com/gridaco/nothing/tree/main/runtime)

[Runtime redistribution and corresponding source](https://github.com/gridaco/nothing/blob/main/runtime/docs/runtime-redistribution.md)
