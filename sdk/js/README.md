# libnothing for JavaScript and TypeScript

Author animated [NCF scenes](https://github.com/gridaco/nothing/tree/main/ncf)
in memory with Node.js 24 or later. The JavaScript API is experimental and
covers a subset of the [Python SDK](https://github.com/gridaco/nothing/tree/main/sdk/python).
Authoring runs without a native runtime. ESM imports include TypeScript declarations.

For authoring with a supplied archive, run
`npm install --omit=optional ./libnothing-VERSION.tgz` in a fresh project,
substituting the archive filename. Save the example as
`dot.mjs` in that project and run `node dot.mjs`. Keep the lockfile with
your script. If you upgrade from 0.9.9, move both `resolveRuntime` and
the `NativeRuntime` type to `libnothing/runtime`. The root entry point
now exports the authoring tools.

In a source checkout, run `npm ci` and `npm test` in `sdk/js`. This builds
the package, type-checks a consumer and runs the plain JavaScript tests.
Save the example as `dot.mjs` in that directory and run `node dot.mjs`.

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
Apple Silicon macOS, Linux x64 with glibc, and Windows x64. Assembled
distributions pin each optional native package to the same version.
To embed the editor with a published version, install matching packages
with `npm install --save-exact libnothing@VERSION @nothing-sdk/editor@VERSION`.
Include optional dependencies so npm can install the matching platform package.

The Windows runtime requires Direct3D 12 and the Microsoft Visual C++ v14 x64
Redistributable on a supported x64 edition of Windows 10 or 11.

Import `resolveRuntime` from `libnothing/runtime`. Pass the returned absolute
`executable` path for `nothing-host` to the editor SDK's Main binding.
The selector throws if the platform or runtime is unavailable.

Use the separate `nothing` CLI in the same runtime directory. On Windows,
use `nothing.exe` and `nothing-host.exe`.

[Native source and host contract](https://github.com/gridaco/nothing/tree/main/runtime)

[Runtime redistribution and corresponding source](https://github.com/gridaco/nothing/blob/main/runtime/docs/runtime-redistribution.md)
