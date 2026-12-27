# libnothing

**Python 3.11+**. Run `python -m pip install libnothing` and use
`import nothing as n`. Drawing, animation authoring and sampling Python
functions need only the standard library.
Package versions follow the Nothing release line. Check the installed version with `python -m pip show libnothing`.
For repeatable native work, use a CLI from the same release.

[SDK manual](https://nothing.graphics/docs/sdk)

## Choose a setup

| Job | What you need |
| --- | --- |
| Write NCF, freeze drawings, assemble timelines or sample a Python producer | This package alone. Keep the source script for revisions. |
| Inspect and deliver projects | A separate Nothing CLI with `inspect --check-inputs`. Check every entry, including alternate cuts and covers. |
| Measure type against a project | Nothing with `measure-text --entry` and that entry's font files. Substituting installed fonts can change the layout. |
| Render a frozen drawing | A compatible Nothing CLI and Metal on an Apple Silicon Mac. The renderer uses installed fonts for a standalone drawing. |
| Edit saved projects with `from nothing.editor import Project` | A compatible Nothing CLI and POSIX file locking. |

The native examples were checked on macOS. Python support on a machine
does not establish native playback there. Pin the exact package
version with each production. Install into a fresh environment when
changing builds. To roll back, reopen your saved work in the previous
environment.

To start a drawing, create a [working Scene](#keep-a-working-drawing-and-hand-off-a-revision).
Call `scene.freeze()` for an immutable `Drawing` and keep editing the scene.
After `import nothing`, `help(nothing)` shows how to print this guide offline.

## Make a film

Start in a fresh environment and a blank directory.

```sh
python -m pip install libnothing
python -m nothing > short.py
python short.py
```

`python -m nothing` prints an editable Python script and a short tool
guide. Running the script writes `on-my-way/`. The first shot says
“On my way!” and the second says “Still in bed.” Each shot starts on
its own frame zero. The edit lives beside the two drawings.

```text
#timeline 0.9
composition fps 24/1 size 640x360
[0,48) V1 way.nothing
[48,72) V1 bed.nothing
```

Change `cut = 48` to `cut = 36` and pick a new folder in the script.
Both placements change while the drawings and 72-frame duration stay
the same. The script refuses an existing destination.

For review and export, use a compatible Nothing CLI on macOS with Metal,
Arial and FFmpeg. Use fresh output paths. Check `missingFamilies` in
the check result. A successful check can still report missing fonts.

```sh
nothing check on-my-way
nothing render --strict on-my-way --frames 0,47,48,71 --out review
nothing export --strict on-my-way --out short.mp4
```

## Pick a tool

| Job | Start with |
| --- | --- |
| Cut, move or slip a single appearance, or choose a wider shot | [Edit one placement](#edit-one-placement). |
| Assemble a new project, add chapter or source markers, trim clips or take an excerpt | [Try `nothing.timeline.Timeline`](#cut-a-film-and-a-trailer-experimental). |
| Swap a reused shot, check assets and hand off the edit | [Use `replace_source` and `nothing.delivery`](#replace-a-shot-and-deliver-the-film-experimental). |
| Recheck a moved edit or find a source with no visible rows | [Use `nothing.delivery.verify` and `inspect`](#receive-an-edit-in-another-process). |
| Find the instant a shot or nested sequence is showing | [Follow `clip.source_time`](#follow-a-cue-through-two-clocks). |
| Draw a shot | `n.Scene`, then `rect`, `circle`, `ellipse`, `line`, [`polyline`](#revise-a-route), `polygon`, `text` and `group` |
| Cut holes in artwork or combine shapes | [Try `scene.boolean`](#open-a-crescent-moon-experimental) and move one operand. |
| Stack paints, animate a gradient or brush along a stroke | [Try `nothing.paint` and `stroke.brush`](#light-a-ring-then-draw-it-on-experimental). |
| Animate SVG curves, soften glass or add a shadow | [Try `path.d`, `backdrop_blur` and `box_shadow`](#morph-a-wave-behind-glass-experimental). |
| Give a layer or the whole picture a look of your own | [Try `shader` with a WGSL file](#repaint-a-picture-with-your-own-shader-provisional) (provisional). |
| Mix frames and seconds, ease a motion or overlap tracks | [Try `nothing.animation`](#land-on-an-exact-cue-experimental). |
| Pin a badge to an edge and wrap a styled title | [Try `shape.attached` and nested spans](#fit-a-title-to-a-ticket-experimental). |
| Reveal one drawable through another | [Try `mask` and `mask.mode`](#move-a-highlight-behind-a-word-experimental). |
| Slip a clip, animate gain or nest a timeline | [Try `scene.sequence`](#slip-a-picture-inside-a-fixed-reveal-experimental). |
| Clip to an animated image silhouette | [Try `scene.mesh` and `clip`](#clip-by-a-painting-experimental). |
| Pan, zoom, roll or cut between views of a drawing | [Try `scene.camera` and `scene.cut`](#cut-between-moving-views-experimental) (experimental). |
| Dissolve between shots, slide one over another or move an inset | [Try `nothing.edit`](#layer-editable-shots-experimental) (experimental). |
| Reveal several shots through a moving opening or share a matte | [Try `film.masked` and `film.matte`](#mask-a-stack-of-shots-experimental) (experimental). |
| Hold drawings on twos or vary their exposure | [Try `nothing.exposure.Sheet`](#hold-drawings-through-a-cut-experimental) (experimental). |
| Move a dot through stops and revise one bend | [Use `polyline`, `stroke` and separate `x.linear` and `y.linear` tracks](#revise-a-route). |
| Move several things together | `group.x.linear`, `group.rotation.linear` or `group.opacity.hold` |
| Repeat a gesture while the scene keeps moving | [Try `scene.action` and `action.play`](#play-a-gesture-twice-experimental) (experimental). |
| Expose a parameter on a group | [Give an independent morph both bounds](#turn-and-blink-independently-experimental) with `group.morph("turn", min=-1, max=1)`. |
| Turn a face, blink or cross-fade expressions | [Try `group.morph`, `property.target` and `group.pose`](#turn-and-blink-independently-experimental). |
| Aim, follow, bend an arm or swing a pendant | [Try constraints and springs](#reach-for-a-moving-target-experimental). |
| Bind points to bones or bend paintings on a grid | [Try `skin` and `warp`](#bind-a-contour-and-bend-two-paintings-experimental). |
| Give two copies different performances | [Set a parameter or delay an action](#direct-two-copies-of-one-drawing-experimental). |
| Find what an artist lets you change in a received drawing | [Read `nothing.edit.controls`](#discover-a-drawings-controls-experimental) on a file or frozen drawing. |
| Change the color of a word | `word = line.span("Go", fill="white")` then `word.fill.hold` |
| Replace text or resize a word | [Try `value.hold` and `size.linear`](#change-a-word-in-place-experimental) (experimental). |
| Check whether a line fits in a particular edit | [Measure it with `entry=`](#move-the-letters-experimental) to include that edit's font bindings. |
| Move letters independently or along a path | [Measure a line with Nothing](#move-the-letters-experimental) using `nothing.typography` (experimental). |
| Draw a line with a moving tip | [Try `polyline`, `path`, `stroke` and `attach`](#follow-a-contour-experimental) (experimental). |
| Reach a polyline vertex at a chosen time | [Try `nothing.recipes.vertex_progress`](#reach-a-bend-on-cue-experimental). |
| Preserve a revision | `scene.freeze()` returns a `Drawing`. Save its `ncf()` bytes. |
| Use a computed or external source | `n.Source` calls your function with exact local seconds. You supply the producer, data and any cache. |
| Render PNGs of a drawing | `n.render` runs a separate Nothing executable. |
| Show a layer, highlight a word or split captions into pages | [Try `during`, `cue` and `pages`](#try-the-experimental-recipes). |
| Revise a highlight after another author adds a flash | [Keep both animation tracks](#share-a-highlight-and-a-fade). |
| Start after several actions finish | [Plan frames with `nothing.timing`](#follow-the-last-action-to-finish). |
| Edit a saved project | `from nothing.editor import Project` uses the native CLI and POSIX file locking. |

The four core entry points are `Scene`, `Drawing`, `Source` and `render`.
Use the documented operations on the handles they return. Their concrete
classes are internal. Import the optional modules explicitly. Pin the
exact build for experimental operations, which may change between builds.

## Cut a film and a trailer (experimental)

The train passes the window twice. The second pass starts later in the
same drawing. Give it another half second of breathing room, then
deliver the last two seconds on their own.

```python
from pathlib import Path
import nothing as n
from nothing.timeline import Timeline

train = n.Scene(320, 180, fps=24, background="#182139FF")
window = train.rect(at=(16, 90), width=36, height=24, fill="#FFCE62FF")
window.x.linear([(0, 16), (71, 304)], fill="freeze")

film = Timeline(320, 180, fps=24, name="Night train")
film.place("train.nothing", start=0, duration=48)
again = film.place("train.nothing", start=48, duration=48, source_start=12)
again.marker("light", at=24, label="Window lights up")
film.marker("return", at=48, label="Last train")

longer = film.with_gap(at=48, duration=12)
longer.place("train.nothing", start=48, duration=12, source_start=48)
trailer = longer.excerpt(start=longer.duration-48, duration=48)
files = longer.files(drawings={"train.nothing": train.freeze()},
                     timelines={"trailer": trailer})

def save(root, files):
    root.mkdir()
    for name, data in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
```

Call `save(Path("night-train"), files)` in a fresh directory.
The second pass moves from frame 48 to 60. Its source marker moves
from film frame 60 to 72 and appears at 12 in the trailer. Check
`nothing inspect night-train` and `nothing inspect night-train/trailer`.

- Use `track="V1"` (default) for a scene, movie or composition folder.
  Put a second scene such as `"captions.nothing"` on `"V2"` or higher.
  Place a sound or movie on `"A1"` or higher for audio. For example,
  `film.place("room.wav", track="A3", start=0, duration=96)` needs
  your own recording. `film.track("A3", enabled=False)` keeps its length.
- `film.duration` is the greatest exclusive end across all placements,
  including those on disabled tracks. A disabled A2 row spanning
  `[0,72)` followed by a V1 row spanning `[6,24)` gives 72 frames.
- Starts, durations and `source_start` count whole frames at the
  **containing timeline's fps**. Rows can meet at an exclusive end.
  Overlaps on the same track fail. A project needs at least one row.
  Rates take a positive `int` or `Fraction` through 240 fps. Each
  canvas axis takes 1–8192 integer pixels. Frame addresses, exclusive
  ends, rate components and track numbers must fit unsigned 32 bits.
- Iterate `film.placements` in time order. Each handle exposes `source`,
  `track`, `start`, `end`, `duration` and `source_start`. On the original
  film, `again.move(start=60)` keeps its source. Then
  `again.crop(start=64, end=100)` crops to absolute timeline frames
  and advances its in-point to 16. `again.slip(source_start=18)`
  changes only the in-point. A refused edit preserves the prior window.
- Marker IDs use ASCII letters, digits, underscores or hyphens and
  are unique across the file. Use `end=` for a range. Ruler cues
  follow timeline time. A placement marker carries source time
  and can become hidden by trimming. Both accept frames or `seconds(...)`.
- `excerpt` and `with_gap` return independent edits. An excerpt clips
  ruler ranges and rebases retained ruler cues, leaving attached
  annotations in source time. A trailing empty interval has no row to
  define its end and is refused. A gap shifts later rows and ruler cues,
  extends crossing ruler ranges and splits crossing clips. A source cue
  on the split goes right. Give a crossing source range two IDs before
  splitting it. Fill the gap with your own clips or leave black and silence.
- `film.index()` returns UTF-8 bytes for `composition.timeline`.
  `files()` can also include frozen drawings and additional indexes.
  Supply `drawings` and `timelines` as mappings keyed by project paths.
  Give all timelines paths from the same project root, using `/`.
  For example, `"train.nothing"` becomes `"../train.nothing"` in
  the trailer. Drawing contents keep their own relative references.
  To place a nested edit, use its folder as the source on V1. Included
  child edits must match the parent's size and rate and cover the
  requested window. Other resources stay external. Supply them beside
  the output and run `nothing check` for actual availability and media limits.

## Edit one placement

Keep the train's return on cue while trying a different entrance.

```python
from nothing.animation import seconds
from nothing.timeline import Timeline

film = Timeline(1280, 720, fps=24)
train = film.place("train.nothing", start=0, duration=24, source_start=12)
again = film.place("train.nothing", start=32, duration=8)

train.crop(start=6)       # Keep [6, 24). The train is already moving.
assert train.source_time(6) == seconds(18, 24)
train.move(start=9)       # Start that same selection three frames later.
train.slip(source_start=24)  # Same slot, later action.
train.replace_window(start=2, duration=26, source_start=6)
assert train.source_time(2) == seconds(6, 24)
assert again.source_time(32) == seconds(0)
```

All four edits take absolute keyword arguments and update one handle in
place. `crop` takes `start`, `end` or both. It keeps a nonempty part of
the old interval and preserves every retained sample. The end is exclusive.
Use `replace_window` with all three fields to extend a cut. Each edit
either succeeds or leaves the previous cut intact. A series of calls can
stop partway through. Other placements, parent keys and ruler cues stay put.

- Timeline rows and [checked shot placements](#layer-editable-shots-experimental)
  take whole frames, including for `source_start`. Rows cannot overlap on
  one track, even when disabled. Shots must fit their declared length.
  Remove adjoining dissolves on their stack with `dissolve(..., frames=0)`
  before editing. A timed matte has its own editable `.mask` placement.
- [Linked and inline sequences](#slip-a-picture-inside-a-fixed-reveal-experimental)
  take parent frames or `seconds(...)` and require `seconds(...)` for
  `source_start`. A crop keeps the duration's unit when possible and uses
  exact seconds for a partial frame. Writers cannot infer the length of a
  referenced file. Check playback with the real media.

For earlier drafts, `row.trim` still crops. A sequence's old `trim` raises
`TypeError` with migration guidance. Use `move` for a start-only patch,
`slip` for a source-only patch and `replace_window` for a new duration,
carrying forward any unchanged inputs from the original cut.

## Replace a shot and deliver the film (experimental)

A train window appears twice. The artist delivers a new movie. Keep
the gap, the second in-point and the edit you were already watching.

```python
from pathlib import Path
from nothing.delivery import deliver, inspect
from nothing.timeline import Timeline

cut = Timeline(1920, 1080, fps=24)
cut.place("window.nothing", start=0, duration=48)
cut.place("window.nothing", start=72, duration=24, source_start=96)

def handoff(movie: Path, folder: Path):
    revision = cut.replace_source("window.nothing", "takes/sky.mp4")
    ending = revision.excerpt(start=72, duration=24)
    files = revision.files(timelines={"ending": ending})
    receipt = deliver(folder, files, assets={"takes/sky.mp4": movie})
    first, again = inspect(folder).uses("takes/sky.mp4")
    assert again.source_time(72).frame(fps=24) == 96
    return receipt
```

Use a compatible five-second 24 fps movie with
`receipt = handoff(Path("sky.mp4"), Path("review"))`. A two-second
movie fits the first use and fails the second. After moving the
folder call `receipt.verify(new_folder)` to check the bytes and reopen
the edits. These calls require a local Nothing with `inspect --check-inputs`.
Pass `executable=` to select the binary.

- `replace_source` changes all direct placements of an exact authored
  path in a new timeline. It preserves tracks, trims and markers. Edit
  child timelines and artwork at their owners. Rebuild excerpts afterward.
- `deliver` takes a fresh folder under an existing parent. Pass mappings
  for `files` and `assets`. Supply each file by its destination name,
  including brush tips, sound,
  font bindings and licenses. Preserve paths relative to each drawing.
  Nothing checks all supplied indexes in filename order, then any standalone
  drawings in `also=("cover.nothing",)` in order, including repeats.
  Pass a reusable sequence. For a finite iterator, save
  `covers = tuple(incoming)` **before** the first attempt and reuse
  `also=covers` after repairs. One-shot iterators are refused unread.
  The receipt records `entries` and a read-only `sha256` map.
- `inspect(folder)` reports `fps`, `duration`, absolute `inputs`,
  `missing_families` and `placements`. Look up the exact definition ID
  as Nothing sees it, such as `"../takes/sky.mp4"` in the ending. Uses carry
  the occurrence `path`, `source`, `track`, `enabled`, `start`, `end`,
  `source_start` and `source_time` on the opened project's clock.
  Disabled rows count. This reports structure, including nested uses.
  `report.uses(id)` returns `()` for both an unknown string and a known
  definition cropped out of every placement. Check `id in report.definition_ids`
  on the same read. A file used inside artwork can be in `inputs` without
  having a definition in this edit.
- Use trusted inputs. Nothing reads references during preflight. Delivery
  rejects missing families and observed dependencies outside the supplied
  files. Installed fonts, other readers and device-specific rendering
  still need a recipient check. Use strict renders to review pictures.
  The host decides which revision to accept.

### Receive an edit in another process

Keep the two fields from the accepted receipt separately from the delivery.
For example, send `record = save_checks(receipt)` to another operator
through a trusted channel. JSON here is the caller's choice.

```python
import json
from pathlib import Path
from nothing.delivery import inspect, verify

def save_checks(receipt) -> str:
    return json.dumps({"entries": receipt.entries, "sha256": dict(receipt.sha256)})

def receive(folder: Path, record: str):
    checks = json.loads(record)
    verify(folder, entries=checks["entries"], sha256=checks["sha256"])
    ending = inspect(folder / "ending")
    source = "../takes/sky.mp4"
    if source not in ending.definition_ids:
        raise ValueError("Expected the replacement sky in the ending")
    return ending.uses(source)
```

`receive(new_folder, record)` returns the sky's appearances in the ending.
Both forms of `verify` check recorded files, including notices, reject
linked members and reopen the entries with Nothing. Supply every recorded
`composition.timeline` exactly once, including the root, and preserve
the standalone checks. Keep the original 64 lowercase hex digits per file.
Verification returns `None` on success. Repair a failed copy and retry
with the same record. Keep the folder stable while checking it.

A new input such as a font manifest can change the edit and fail verification
even when the recorded bytes match. Unused extra files are ignored. The
record cannot authenticate itself, infer an omitted cover or prove that a
take covers every requested frame.

## Follow a cue through two clocks

The film runs at 24 fps and the artwork at 30. The first visible frame
of the artwork is frame 15. A layer inside it starts on frame 12.

```python
import nothing as n
from nothing.animation import seconds
from nothing.timeline import Timeline

film = Timeline(320, 180, fps=24)
shot = film.place("coach.nothing", start=48, duration=72, source_start=12)
coach = n.Scene(320, 180, fps=30)
eye = coach.sequence(start=12, duration=60, source_start=seconds(1, 10))
cue = shot.source_time(48)
assert cue.frame(fps=30) == 15
assert eye.source_time(cue) == seconds(1, 5)
```

`source_time` takes an active parent frame or `seconds(...)` and returns
exact seconds. Chain calls through nested timelines, sequences and
`nothing.edit` placements, including dissolve handles. The end is
exclusive. For a cue between frames, keep the seconds value as a key.
`.frame(fps=...)` refuses to round. Read `.value` for a `Fraction`
in seconds. This maps placement windows. The native reader resolves
media, action repeats and evaluated motion.

## Edit a saved shot with Nothing

Open a saved source with `from nothing.editor import Project`. On macOS this uses
POSIX file locking and a separate Nothing CLI with `check` and `patch-detail`.
Put `nothing` on PATH or set `NOTHING_BIN`. An explicit `executable=` argument
to `Project.open` takes precedence. After making
the starter above, change the first shot's background and reopen it.

```py
from nothing.editor import Project

shot = Project.open("on-my-way").scene("way.nothing")
shot.set_attribute([], "background", "#173642FF")
shot.validate()
shot.write()
saved = Project.open("on-my-way").scene("way.nothing")
assert saved.source == shot.source
```

An empty path addresses the scene root. The second shot and the edit
stay intact. If another writer changes the file, reopen it before retrying.

## Keep a working drawing and hand off a revision

```python
import nothing as n

page = n.Scene(240, 120, fps=24, background="#112233FF")
bar = page.rect(at=(20, 60), anchor=(0, 0.5), width=60, height=24, fill="#248C89FF")
track = bar.width.linear([(4, 60), (16, 90)], fill="freeze")
bar.circle(r=6, uv=(1, 0.5), fill="white")
page.circle(r=2, at=(80, 60), fill="red")

first = page.freeze()
track.set_key(frame=16, value=140)
second = page.freeze()
assert first.ncf() != second.ncf()
```

The white circle follows the bar's right edge. At frame 16 its center
moves from x = 110 to x = 160 after the edit. The red circle stays at 80.
Both `Drawing` values keep their own UTF-8 bytes. The caller can save
`second.ncf()` to a `.nothing` file. Another NCF tool can edit the width
keys with the attachment intact. No authoring step writes a file.

- `Scene(width, height)` starts transparent. Give two `int` or `float`
  dimensions that stay positive and finite at single precision.
  `Scene(320.5, 180)` keeps its fractional width in the drawing.
  Omit both with `Scene(fps=24)` to inherit the viewport where you place
  the drawing. Standalone `n.render` needs both dimensions and rounds
  each up to whole pixels, from 1 to 8192 per axis.
  Optional `background` and shape `fill` take `#RRGGBBAA`,
  `"white"` or `"red"`. Shape fills also accept [paint layers](#light-a-ring-then-draw-it-on-experimental).
  Add `fps` for animation.
- Positions, rectangle anchors and attachment coordinates take pairs (lists or
  tuples). Positive y points down. A rectangle's `anchor` defaults to its
  center. `(0, 0)` means top left and `(1, 1)` bottom right. The same
  fractions apply to `uv`, including values outside the bounds.
  Use finite `int` or `float` geometry within single-precision range.
  Rectangle dimensions and circle or ellipse radii can be zero.
- Set `radius` on `rect` to round all four corners. Use
  `corners=(None, 0, 8, None)` to override them clockwise from top left.
  Zero stays square. Each `None` inherits the changing shared radius.
  NCF fits the corners to each sampled size, preserving authored values.
  Animate `width`, `height`, `radius`, `top_left_radius`, `top_right_radius`,
  `bottom_right_radius` or `bottom_left_radius` independently.
- Each shape call gives a handle to that one shape. Keep it or one of its
  properties across freezes. Calls copy input values immediately.
  A failed edit leaves earlier work intact.
- `width.linear(keys)` takes a list or tuple of at least two
  `(frame, value)` pairs in strictly increasing frame order. Use
  `width.hold(keys)` to keep each value until the next key. Both methods
  use the base value before the first key. At the final key
  `fill="remove"` (default) restores the base and `fill="freeze"` keeps
  the final value. `set_key` replaces an existing value. Missing keys and
  accidental duplicate tracks raise `ValueError`. For intentional overlaps
  or exact seconds see [the animation guide](#land-on-an-exact-cue-experimental).
- Frame numbers and both parts of the reduced scene frame rate must
  fit unsigned 32-bit integers.

See [Revise a route](#revise-a-route) for key and point inputs,
including wrappers and iterators.

To render a frozen drawing with the Nothing CLI on your path, call
`n.render(second, frames=[14, 8, 14])`. It returns one PNG byte string
per frame in order. Pass `executable="/path/to/nothing"` to select a binary.
The drawing is rendered alone, using host fonts. For a drawing that
references external assets or [shaders](#repaint-a-picture-with-your-own-shader-provisional),
save it beside those files and use
`nothing render` on disk. A missing executable
raises `FileNotFoundError`. An unsuccessful render raises `RuntimeError`.

In a standalone drawing, the latest end of a placement on the scene
timeline sets the exclusive end of the preview. Without placements,
request frame zero through the latest track end, including repeats and
camera cuts. A track bound to an action contributes its last play end.
Round up to a whole frame. A still has only frame zero.
In the bar example, frame 16 is the last available frame. Including
frame 17 in a request fails the whole batch. `fill="freeze"` keeps a
property's final value without extending the drawing's preview range.

For a longer hold, save `second.ncf()` as `bar.nothing` and place it
on a 24 fps timeline with `[0,24) V1 bar.nothing`. Render the project
with `nothing render`. The placement supplies frames 0 through 23 and the
bar stays 140 units wide from frame 16 through frame 23.

## Revise a route

Keep the arrival times and change the height of one stop. Keep each
track so you can revise the bend without recreating the drawing.

```python
import nothing as n

page = n.Scene(160, 90, fps=24, background="#10233CFF")
stops = [(20, 60), (80, 30), (140, 60)]
route = page.polyline(stops)
route.stroke("#7BD8D1FF", width=3, join="round", cap="round")
dot = page.circle(at=stops[0], r=5, fill="#FF8747FF")
x = dot.x.linear([(0, 20), (6, 80), (12, 140)], fill="freeze")
y = dot.y.linear([(0, 60), (6, 30), (12, 60)], fill="freeze")
first = page.freeze()

stops[1] = (80, 18)
route.set_points(stops)
y.set_key(frame=6, value=18)
second = page.freeze()
assert first.ncf() != second.ncf()
```

Use a **list or tuple** for points, track keys, per-interval easing
and gradient stops. Each pair must also be a list or tuple. Times must
increase strictly. Without `fill="freeze"` the underlying value resumes
at the last key. `set_points` keeps the vertex count and attachments.

- The read-only `Sequence` hints accommodate prebound values such as
  `list[tuple[int, int]]`. A type checker may also accept a `UserList`
  that these methods refuse. For a known finite input of pairs, save
  `keys = list(incoming)` before authoring. If the rows themselves are
  iterators, use `points = [(x, y) for x, y in rows]`. Keep the result
  for retries. Each edit copies its inputs and leaves older captures alone.
- `TypeError` signals an unsupported representation, including a list
  that is itself an iterator or a Boolean in an integer frame slot.
  `ValueError` signals a bad count, order or range. `points[2].y` means
  the third vertex's second coordinate. Repair that input and retry
  the rejected call on the same handle. Earlier successful calls stand.
- `Source.request` and `render` accept reusable ordered frame sequences
  such as `range` and `UserList` directly. They reject iterators before
  reading them. `Sheet` accepts an exposure stream and
  `pages` accepts a word stream. A failure can leave the stream partly
  or fully consumed. Save the rows beforehand if you need to retry.
  Pass a reusable sequence for the [page breaks](#try-the-experimental-recipes)
  and [extra delivery entries](#replace-a-shot-and-deliver-the-film-experimental).

## Land on an exact cue (experimental)

Make a bar enter slowly, wait, then jump at half a second. Keep the cue
fixed while changing the frame rate. On the second pass, briefly cover
the motion with a different position.

```python
import nothing as n
from nothing.animation import Spline, seconds

scene = n.Scene(320, 120, fps=24, background="#16263AFF")
bar = scene.rect(at=(30, 60), width=48, height=16, fill="white")
cue = seconds(1, 2)
motion = bar.x.animate(
    [(0, 30), (8, 120), (cue, 180), (24, 290)],
    ease=[Spline(.45, 0, .8, 1), "hold", "linear"], repeat=2,
)
accent = bar.x.hold([(28, 64), (32, 64)], overlap=True)
scene.background.linear([(0, "#16263AFF"), (cue, "#375180FF")], fill="freeze")
first = scene.freeze()
motion.set_key(at=cue, value=200)
accent.set_key(frame=28, value=90)
second = scene.freeze()
```

- Use integer frames or `seconds(1, 2)` wherever a track expects an
  address. `seconds` accepts an integer or a `Fraction`, with an optional
  positive integer denominator. Times are nonnegative. Give the scene
  an `fps` even for seconds alone. Neither float times nor unmarked
  fractions are valid addresses. The file keeps each unit. Two keys on
  one track must resolve to different, increasing instants. At 24 fps,
  12 and `seconds(1, 2)` collide. At 30 fps the cue lands on frame 15.
- For a continuous property use `animate(keys, ease=...)`. Give one
  `Spline(x1, y1, x2, y2)`, `"hold"` or `"linear"` for the whole track
  or a list or tuple of one per interval. All four Bézier coordinates
  range from 0 to 1. Each ease belongs to the key on the left. Match
  path commands or point counts across spline and linear intervals.
  For discrete properties such as text copy, use `hold` alone.
- On `hold`, `linear` or `animate`, `repeat=2` plays the interval
  from first to last key twice. The first key takes effect again at
  the interior boundary. The final boundary applies `fill`. Counts
  are positive integers through 4294967295. Omit `repeat` to play once.
- Use `overlap=True` to add another contribution. The most recently
  activated track wins, with later calls winning ties. Repeats keep
  their priority. On release the earlier track continues at the current
  instant. In the example, the accent covers frames 28 through 31.
- Keep the track returned by `linear`, `hold` or `animate`. Its only edit
  is `set_key`. Add another contribution through the property or action.
  A property such as `ball.y` can edit a single ordinary track directly.
  For an action or overlapping tracks it raises `ValueError`. Retain
  each track when creating it, or rebuild from your script to recover it.
- `set_key` matches the original unit,
  even at an equivalent instant. Edit a frame with `frame=` or give
  either kind of address with `at=`. If `motion.set_key(frame=12, value=200)`
  fails, the error points to the key in seconds on that track. Retry with
  `motion.set_key(at=seconds(1, 2), value=200)`. Failed edits preserve both tracks.

## Check a borrowed group's clock (experimental)

A helper can check the local frame rate before adding anything, even
when an unfinished action prevents a freeze. Read `group.fps` for an
exact, read-only `Fraction` or `None` on an untimed group. Equal rates
tell you nothing about ownership. Bind actions on their own scene.

```python
from fractions import Fraction
import nothing as n
from nothing.animation import seconds

def recording_light(parent, end=seconds(1, 2)):
    fps = parent.fps
    if fps is None or Fraction(6, fps) >= end.value:
        raise ValueError("Choose an end after frame 6 on a timed group")
    dot = parent.circle(at=(12, 12), r=5, fill="#FF3459FF")
    return dot.opacity.linear([(6, 0.25), (end, 1)], fill="freeze")

scene = n.Scene(160, 90, fps=24)
fade = recording_light(scene.group())
fade.set_key(frame=6, value=0.5)
```

## Open a crescent moon (experimental)

Slide a round cutout across a gold disc. The moving circle stays editable.
Rotating the result tilts the entire crescent.

```python
import nothing as n

scene = n.Scene(240, 180, fps=24, background="#171530FF")
moon = scene.boolean("subtraction", fill="#FFD980FF")
moon.transform(at=(120, 90), rotation=-20)
moon.circle(at=(0, 0), r=58)
cutout = moon.circle(at=(0, 0), r=58)
cutout.x.linear([(0, 0), (20, 42)], fill="freeze")
drawing = scene.freeze()
```

- Add at least two shapes to a Boolean before freezing. Use rectangles,
  circles, ellipses, polygons, closed paths, text or nested Booleans.
  The first shape supplies the region for subtraction. Only the result's
  paint appears. Switch operations with `moon.operation.hold` using
  `"union"`, `"intersection"`, `"subtraction"` or `"exclusion"`.
- On a rectangle, circle or ellipse, `at` moves the entire shape.
  `anchor=(0.5, 1)` places the bottom center there. `offset=(x, y)`
  slides the contour inside its local coordinates. Animate `anchor_u`,
  `anchor_v`, `offset_x` and `offset_y`. Change the radius with `circle.r`
  or the two radii with `ellipse.rx` and `ellipse.ry`.
- Call `transform` on any shape or group to update selected base values
  without disturbing tracks. Set `at`, `scale`, `pivot`, `skew_x`,
  `rotation`, `opacity` or `blend_mode`. Scale, horizontal shear and
  clockwise rotation act about a local pivot before translation. Shear
  angles must stay strictly between −90° and 90°.
- Key `x`, `y`, `scale_x`, `scale_y`, `pivot_x`, `pivot_y`, `skew_x`,
  `rotation` and `opacity`. Use `blend_mode.hold` to switch between
  `"normal"`, `"multiply"`, `"screen"` and `"pass-through"`. Shapes start
  in normal mode and groups in pass-through.

## Cut between moving views (experimental)

Follow a moving dot in close-up, then return to the wide view.

```python
import nothing as n

scene = n.Scene(320, 180, fps=24, background="#112233FF")
dot = scene.group(at=(80, 90))
dot.circle(at=(0, 0), r=8, fill="white")
motion = [(0, 80), (48, 240)]
dot.x.linear(motion, fill="freeze")

wide = scene.camera("wide")
wide.center_x.linear([(0, 160), (48, 208)], fill="freeze")
detail = scene.camera("detail", center=(80, 90))
detail.center_x.linear(motion, fill="freeze")
detail.zoom.linear([(0, 1), (48, 3)], fill="freeze")
scene.cut(to=detail, at=12)
scene.cut(to=wide, at=36)
picture = scene.freeze()
```

At frame 12 the detail camera has already reached x = 120 and zoom 1.5.
The dot appears at the viewport center with radius 12. Change `at=12` to
`at=18` and rerun. At frame 12 the wide view now shows the dot at x = 108
with radius 8. Both versions return to the same wide view at frame 36.
Only the cut address changes in `picture.ncf()`.

- `scene.camera("wide")` sets up an identity view. The first camera is
  active at frame zero. A single view needs no cuts. Names are unique
  within a scene and case-sensitive. Use one or more ASCII letters,
  digits, underscores or hyphens.
- `center=(x, y)` places that scene point at the viewport center. Omit
  it to use the viewport center itself. With `center=(80, None)`, the
  vertical center follows each viewport. Use `(None, 45)` for the reverse.
  Each axis keeps its base until its first key. `zoom=1` leaves size unchanged.
  Zoom must stay positive at single precision. `roll=0` keeps the view
  level. Positive degrees turn the camera clockwise, so at `roll=90`
  a point to the right of center appears above it. The background
  stays fixed.
- Animate `center_x`, `center_y`, `zoom` and `roll` independently with
  the same `linear`, `hold` and `set_key` methods as width. All cameras
  and artwork use the scene clock, including while another view is
  selected. A static view works without `fps`. Tracks and cuts require it.
- `scene.cut(to=detail, at=12)` takes a camera handle from this scene.
  Add cuts in increasing order after frame zero, using integer frames or
  exact seconds. Each cut takes effect at its instant and holds until the
  next. The last view stays selected. Use the first camera's handle to return.
- A camera takes `blur`, the shadows and
  [`shader`](#repaint-a-picture-with-your-own-shader-provisional), too. They
  work on the finished picture while the scene shows that camera. Lengths
  are units of the frame, and a zoom leaves them alone.
- To repeat a sequence of cuts, start with
  `scene.view.hold([(0, wide), (6, detail), (12, wide)], repeat=2)`.
  Keep the returned track to edit any camera key. `cut` cannot append
  to an explicit view track.

## Fit a title to a ticket (experimental)

Keep the badge on the ticket's right edge as the ticket grows.
Grow the title while its nested word takes a heavier weight. The reader
lays out the title again with the nested styling intact.

```python
import nothing as n

scene = n.Scene(360, 180, fps=24, background="#16263AFF")
layers = scene.group(name="tickets")
ticket = layers.rect(at=(180, 90), width=240, height=116, radius=12, fill="white")
badge = ticket.attached(u=1, v=0.5).circle(at=(0, 0), r=10, fill="red")
ticket.width.linear([(0, 240), (12, 300)], fill="freeze")
badge.v.linear([(0, 0.5), (12, 0.25)], fill="freeze")

title = ticket.attached(u=0, v=0).text(
    "Admit ", at=(16, 36), font="Arial", size=22, inline_size=200, fill="#16263AFF",
)
guest = title.span("one ", weight=700)
guest.span("guest", fill="red")
title.append("\nNorth entrance")
title.size.linear([(0, 22), (12, 26)], fill="freeze")
guest.weight.hold([(0, 400), (12, 700)])
title.inline_size.linear([(0, 200), (12, 260)], fill="freeze")
picture = scene.freeze()
```

- Use `shape.attached(...)` to add a shape, group or sequence directly
  to that shape. Set `behind=True` to paint beneath its geometry.
  Use `item.locate(...)` on a shape, group or sequence to set or revise
  the same bases. The nearest enclosing shape supplies the geometry,
  even through groups and inline sequences. Otherwise use the scene bounds.
- Give `u` and/or `v` for shares of the width and height. An omitted axis
  stays at the parent's origin. Alternatively give `along` for a share of
  contour length or `vertex` for a vertex index plus a fraction of the
  stretch to the next one. Closed contours wrap. On open contours stay
  within 0 to 1 or 0 to the last index. Scene edges and boxes have no
  vertices. Text, Boolean results and compound paths offer bounds alone.
  Each numeric locator accepts keys after you set its base. With `along`
  or `vertex`, try `orient="auto"` and `item.orient.hold` to switch facing.
  If a held geometry key adds a vertex or closes a path, author the
  geometry first. A locator key can then use the new range. Render just
  before and at the change to check that the right contour is active.
- Set `item.transform(order=2)` or animate `item.order`. Higher values
  paint later within the same scope. Equal values keep document order.
  Attachments keep document order with their host. A static `order`
  takes effect only in a document using rig syntax. Naming a group
  with `group(name="tickets")` or animating `order` enables sorting
  throughout that document, including inline sequences.
  Group, morph, camera and mesh names share a document. A group normally
  composites with opacity 1. Use `opacity=None` to omit that base.
  A group with no compositing operation has no order of its own.
- Nest `span(copy, font=..., size=..., weight=..., fill=...)` as needed.
  Each omitted font or paint field inherits independently. Use
  `append(copy)` for plain text after a span. Spaces, tabs, line breaks
  and surrounding whitespace are literal, including in `value.hold`.
  Only a text or span without child spans can key its copy. Use
  `font.hold`, `weight.hold` and `size.linear` on either owner.
- On text, `baseline_x` and `baseline_y` key the geometry's `at` position.
  The shape's `x` and `y` tracks move everything together. Use
  `direction="ltr"` or `"rtl"` and `anchor="start"`, `"middle"` or
  `"end"`. Both properties accept held keys. Set a positive `inline_size`
  for wrapping before keying it. A positive `line_height` sets the
  distance between baselines. Its default follows the sampled font size.
  Pass `weight=None` or `anchor=None` to omit those default bases.

## Move a highlight behind a word (experimental)

Slide a stripe across the letter shapes. At frame 12 let the source
paint's opacity affect the highlight.

```python
import nothing as n

scene = n.Scene(320, 120, fps=24, background="#16263AFF")
ink = scene.group()
ink.rect(at=(160, 60), width=320, height=120, fill="#5482CBFF")
stripe = ink.rect(at=(10, 60), width=64, height=120, fill="white")
stripe.x.linear([(0, 10), (24, 310)], fill="freeze")
mask = ink.mask(mode="geometry")
word = mask.text("GLOW", at=(160, 84), font="Arial", size=72, weight=700,
                 anchor="middle", fill="#FFFFFF80")
mask.mode.hold([(0, "geometry"), (12, "alpha")], fill="freeze")
picture = scene.freeze()
```

- Call `mask(mode=...)` on a shape, group or sequence. Add one source
  shape or mesh to install the mask. A failed source leaves the owner
  unchanged. Animate the source independently on the owner's clock.
  If another pending mask installs first, use that mask. Adding a source
  or writing through a mode property or track of the displaced mask raises
  `ValueError`. A failed first source alone still allows a retry.
- `"geometry"` reads closed outlines, glyphs or mesh triangles.
  `"alpha"` reads rendered opacity. `"luminance"` also accounts for
  brightness. Use a closed shape whenever a mode key selects geometry.
  The SDK checks declared modes and path keys. The reader evaluates
  the actual sampled geometry, layout and paint.
- A group or sequence needs a mask on that same owner before
  `backdrop_blur(sigma)`. A shape can use its geometry alone.

## Slip a picture inside a fixed reveal (experimental)

```python
from fractions import Fraction
import nothing as n
from nothing.animation import seconds

page = n.Scene(320, 180, fps=Fraction(30000, 1001))
take = page.sequence("./take.mp4", start=seconds(2), duration=60,
                     source_start=seconds(10))
take.gain.linear([(seconds(2), 0), (seconds(5, 2), 1)])
opening = take.mask().circle(at=(80, 90), r=36)
opening.x.linear([(seconds(2), 0), (seconds(3), 160)], fill="freeze")
repeat = page.sequence("./take.mp4", start=125, duration=seconds(1), gain=0)
title = page.sequence(start=125, duration=30)
title.content.rect(at=(160, 160), width=180, height=6, fill="white")
before = page.freeze()
take.slip(source_start=seconds(41, 4))
after = page.freeze()
assert before.ncf().replace(b'source-start="10s"', b'source-start="41/4s"') == after.ncf()
```

At parent time 2.5s the take now samples 10.75s. The opening and gain
still use parent time. The source in-point is in `seconds(...)` and defaults
to zero on insertion. A sequence requires scene fps. Its window excludes
the end. See [editing a window](#edit-one-placement) for the four edits
and how to migrate calls to `trim`.

Use `sequence` on a scene, group, shape attachment or inline `.content`.
Pass a relative path to footage, audio or a `.nothing` scene. Omit the
path for an inline sequence and add at least one drawable on `.content`
before freezing. The children use source time, inherit the scene's rate
and keep the enclosing geometry host. The placement owns its mask,
transform, order, filters and nonnegative linear gain. Gain defaults to
one. Zero mutes without hiding the picture.

The caller supplies all files. Python writes the paths without opening
them. The reader checks resource availability, duration and format.
Nothing samples each sequence's gain keys at audio rate on its parent clock,
including gain on an enclosing sequence. A morph target driving gain on
an audio path remains unsupported. For audio-only NCF references use
stereo 48 kHz PCM WAV and keep audio cuts on whole samples. A slip of
`seconds(1, 48000)` works and half that amount fails. Project audio
tracks have their own input rules.

For bundled drawings, `Composition.place` keeps integer frame
windows and its source and rate checks. It now accepts `gain=` and
`order=` and returns a maskable placement. Use clean placements with
opaque backgrounds for a dissolve.

## Clip by a painting (experimental)

```python
import nothing as n

page = n.Scene(160, 90, fps=24)
points = [(0, 0), (40, 0), (40, 40), (0, 40)]
edge = page.mesh("edge.png", name="edge", points=points,
                 triangles=[(0, 1, 2), (0, 2, 3)], opacity=0)
edge.x.linear([(0, 0), (12, 40)], fill="freeze")
light = page.circle(at=(40, 20), r=20, fill="white")
light.clip(edge)
drawing = page.freeze()
```

A mesh samples a still image at its original pixel coordinates. Use PNG,
JPEG, static WebP, single-frame GIF or self-contained static SVG. For SVG,
supply both width and height or a `viewBox` to define the sampling grid. List
triangles as triples of zero-based indices. Each `points` key must
preserve the point count. Key `x`, `y`, `opacity`, `order` or hold
`blend_mode`. The mesh can also be a mask's single local source.

Use `clip(first, second, invert=True)` on a shape, group or mesh to
keep the outside of two named meshes' combined paint. Omit `invert`
to keep the inside. A clip follows the textures' alpha even at zero
mesh opacity. Each source must be a distinct named mesh on the same
timeline, outside masks. No clip can be inside a mask or name its own
owner. Mesh names share the scene's ID space with groups and cameras.

## Layer editable shots (experimental)

A sun falls. A moon rises. Try a hard cut at frame 48, then let the two
skies blend for half a second. Both edits last 96 frames.

```python
import nothing as n
from nothing.edit import Composition, Shot


def sky(name, color, start, end):
    scene = n.Scene(320, 180, fps=24, background=color)
    disc = scene.group(at=(160, start))
    disc.circle(at=(0, 0), r=26, fill="white")
    disc.y.linear([(0, start), (53, end)], fill="freeze")
    return Shot(name, scene.freeze(), frames=54)


day = sky("day", "#DA673EFF", 38, 160)
night = sky("night", "#193361FF", 160, 38)
film = Composition(320, 180, fps=24)
left = film.place(day, start=0, duration=48)
right = film.place(night, start=48, duration=48, source_start=6)
cut = film.files()
film.dissolve(left, right, frames=12)
blend = film.files()
assert cut["day.nothing"] == blend["day.nothing"]
assert cut["night.nothing"] == blend["night.nothing"]
```

At frame 42 the upper picture begins at zero opacity. At 48 it shows
night frame 6 at half opacity over day frame 48. At 54 only night
remains. Shorten the dissolve by calling it again with `frames=6`.
Use `frames=0` to recover the hard cut. Neither change slips a drawing.
With only 53 frames of day, the 12-frame dissolve raises `ValueError`
with `outgoing day short by 1 frame`. The previous edit stays intact.

Each `files()` returns a fresh dictionary of filenames to UTF-8 bytes.
Write the three entries from `blend` to a new folder. The parent
`main.nothing` places `day.nothing` and `night.nothing` by reference.
Use a project timeline to place the composite. Save the returned
index as `composition.timeline` beside the drawings and render the
folder with Nothing. Compare frames 42, 48 and 54.

```python
from nothing.timeline import Timeline

edit = Timeline(320, 180, fps=24)
edit.place("main.nothing", start=0, duration=96)
index = edit.index()
```

For a slide and an inset, replace the lines from `film =` onward with
the following. Both copies of night read the same file. At film frame
60 the large picture shows source frame 18 and the inset shows frame 8.

```text
film = Composition(320, 180, fps=24)
film.place(day, start=0, duration=54)
large = film.place(night, start=42, duration=54)
large.x.linear([(42, 320), (54, 0)], fill="freeze")
inset = film.place(night, start=60, duration=36, source_start=8,
                   at=(12, 12), scale=(0.25, 0.25))
inset.x.linear([(60, 12), (90, 228)], fill="freeze")
slide = film.files()
```

- Use a lowercase ASCII stem of up to 247 characters for each `Shot`.
  Start with a letter or digit. Underscores and hyphens can follow.
  The name `main` and device names such as `con` and `com1` are reserved.
  Reuse the same `Shot` object to place it again.
- Give every drawing and composition the same positive `int` or
  `Fraction` fps. Declare the usable frame count yourself. A drawing's
  tracks limit standalone preview, while `frames` limits the source
  window for this edit. Use nonnegative integer frame addresses and
  positive durations. Counts and exclusive ends must fit unsigned 32 bits.
  At `start`, the shot shows `source_start` (default zero). Both advance
  one frame at a time. The end is exclusive. The saved in-point uses
  exact seconds, including at fractional rates.
- Placements paint in call order over transparency by default. A named
  group inside a linked shot enables sorting only in that shot. To put
  the large shot above the inset for film frames 60–71, add
  `large.order.hold([(60, 1), (72, 0)], fill="freeze")` before
  `film.files()`. The track enables sorting in the parent. Each shot resolves
  its camera and clips to its own canvas first. The picture starts at
  native size with its top left at (0, 0). Placements take the same
  [transforms](#open-a-crescent-moon-experimental) and tracks as a group,
  in film frames. Their blend modes are `"normal"` (default),
  `"multiply"` and `"screen"`. Transparent areas reveal lower layers.
- `dissolve` requires consecutive placements meeting at a cut, matching
  canvases and explicitly opaque scene backgrounds. An inherited canvas
  fits the composition. An explicit size must match exactly before pixel
  rounding. The dissolve checks the
  background alpha even if artwork appears to fill the canvas. Leave
  both placement transforms at identity, opacity at one and blending
  normal. Remove adjoining dissolves before adding tracks or effects. The overlap must
  be even. Each half must fit its placement and stay clear of neighboring
  dissolves. Supply that many spare frames after the outgoing window and
  before the incoming one. Only the incoming opacity ramps up, keeping
  full coverage throughout.

## Mask a stack of shots (experimental)

Move an arched window past the sun. The sky and sun are separate
shots. The opening moves while the sun stays at (160, 72).

```python
import nothing as n
from nothing.edit import Composition, Shot

blue = n.Scene(320, 180, fps=24, background="#275F91FF")
disc = n.Scene(320, 180, fps=24)
disc.circle(at=(160, 72), r=22, fill="#FFDE80FF")
sky = Shot("sky", blue.freeze(), frames=48)
sun = Shot("sun", disc.freeze(), frames=48)

film = Composition(320, 180, fps=24)
arch = "M-44 62 L-44 -20 Q-44 -64 0 -64 Q44 -64 44 -20 L44 62Z"
window = film.masked(arch, at=(60, 90))
window.place(sky, start=0, duration=48)
window.place(sun, start=0, duration=48)
window.mask.x.linear([(0, 60), (24, 160), (47, 260)], fill="freeze")
files = film.files()
```

The sun appears at frame 24. Change the middle key to 100 to hide
the sun at that frame. The two source files stay identical. Use
`film.place` before creating the window for a background and after it
for an unmasked foreground.

For a reusable matte, try two spotlights with the same drawing.
Both groups use one `spot.nothing`. Each use has its own placement
and clock.

```python
import nothing as n
from nothing.edit import Composition, Shot

blue = n.Scene(320, 180, fps=24, background="#275F91FF")
sky = Shot("sky", blue.freeze(), frames=48)
spot = n.Scene(80, 80, fps=24)
spot.circle(at=(40, 40), r=40, fill="#808080FF")
spot = Shot("spot", spot.freeze(), frames=48)
film = Composition(320, 180, fps=24)
for view in (
    film.matte(spot, mode="alpha", start=6, duration=36, source_start=4, at=(40, 50)),
    film.matte(spot, mode="luminance", start=6, duration=36, source_start=4, at=(200, 50)),
):
    view.place(sky, start=0, duration=48)
files = film.files()
```

From frame 6 through 41 the gray disc reveals the sky fully on the
left and at about half opacity on the right. Change gray to opaque
black to hide only the right picture. The matte itself contributes
no visible layer. Outside its placement interval coverage is zero.

- Both calls reserve a group in paint order. Inside, use `place` and
  `dissolve` as on the film. The mask covers the assembled group once,
  even where two shots overlap. A dissolve must stay inside one group
  or between adjacent top-level shots.
- `masked` takes one [path](#follow-a-contour-experimental). Close each
  drawn subpath with `Z` or `z`. Its default geometry mode uses the
  interior and takes no paint.
  For a painted path, supply `mode="alpha"` or `mode="luminance"`
  and a solid `fill`.
- `matte` requires a `Shot`, `mode="alpha"` or `"luminance"`, `start`
  and `duration`. Optional arguments are `source_start`, `at`, `scale`,
  `rotation`, `opacity`, `pivot`, `skew_x` and `blend_mode`. Only `place`
  takes `gain=` and `order=` at construction. Reuse the same shot to
  share an editable source. Each use keeps independent keys and in-points.
- `mask` controls the source only. Use `at`, `scale` and `rotation` when
  creating the group. Animate `mask.x`, `mask.y`, `mask.scale_x`,
  `mask.scale_y` and `mask.rotation` in film frames. Alpha and luminance
  masks also take `mask.opacity`. Alpha uses rendered opacity. Luminance
  multiplies that opacity by the weighted brightness in encoded sRGB.
  An opaque scene background contributes to both.

## Hold drawings through a cut (experimental)

An eye closes for three frames. Lengthen the blink to five frames,
then move the last five frames of the sequence to film frame 12.

```python
import nothing as n
from nothing.edit import Composition, Shot
from nothing.exposure import Sheet


def eye(name, height):
    scene = n.Scene(160, 120, fps=24)
    scene.rect(at=(80, 60), width=24, height=height, radius=12, fill="white")
    return Shot(name, scene.freeze(), frames=8)


opened, closed = eye("open", 32), eye("closed", 4)
blink = Sheet([(opened, 2), (closed, 5), (opened, 1)])
assert blink.at(blink.duration - 1) is opened

film = Composition(160, 120, fps=24)
cut = 3
for start, duration, cel in blink.spans(start=cut):
    film.place(cel, start=12 + start - cut, duration=duration)
files = film.files()
```

The eye is closed at sheet frames 2 through 6. Frame 3 therefore has
four closed frames left. The film shows the closed eye at 12 through
15 and opens at 16. To restore the shorter blink, change `(closed, 5)`
to `(closed, 3)` and rerun. The eye opens at film frame 14. To keep a
background moving every frame, place it first in the composition.

- Supply ordered `(cel, frames)` pairs with positive integer lengths.
  Use a list or tuple for each pair. The outer iterable can be a generator
  or `zip`, such as `Sheet(zip(cels, counts, strict=True))`. Sets
  and mappings are refused. Choose the order explicitly. Validation stops
  at the first invalid row. Retry from the saved rows or a new stream.
  The sheet copies the schedule once and keeps the original objects.
  Repeated cels keep separate holds. `at(frame)` returns the cel at any
  integer frame from zero up to, excluding, `duration`. Even a very long
  hold needs only one entry.
- `spans()` returns a tuple of `(start, duration, cel)` triples. Clip with
  `start=` and `end=` using `0 <= start < end <= sheet.duration`. The
  defaults are zero and the sheet duration. Each start is still a frame
  on the original sheet. Subtract the cut frame to place it in the excerpt.
- For twos, try `pairs = Sheet((i, 2) for i in range(4))`. Starting at
  sheet frame 3 gives indices 1, 2, 2. To start a fresh pair at the cut,
  count from zero on a new sheet such as `Sheet([(1, 2), (2, 2)])`,
  which gives 1, 1, 2. Validate requests on their original clock before
  selecting source addresses.
- The Python sheet neither samples nor caches results. Repeating a source
  address may give different pictures. A placed animated shot still plays.
  Use static shots with enough declared frames to cover each hold. Only
  the resulting placements reach the files. The usual placement limits apply.

## Play a gesture twice (experimental)

Make a ball hop twice as it travels to the right. Move just the second
hop, then make both hops higher. Give the second ball a late start on
each hop without changing its horizontal motion.

```python
import nothing as n
from nothing.edit import Composition, Shot

scene = n.Scene(160, 120, fps=24)
ball = scene.group(at=(20, 90))
ball.circle(at=(0, 0), r=10, fill="red")
ball.x.linear([(0, 20), (55, 140)], fill="freeze")
hop = scene.action("hop", duration=12)
height = hop.linear(ball.y, [(0, 90), (6, 30), (12, 90)])
hop.play(start=4, rate=2)
again = hop.play(start=24)
first = scene.freeze()
again.start = 30
height.set_key(frame=6, value=20)

shot = Shot("ball", scene.freeze(), frames=56)
film = Composition(320, 120, fps=24)
film.place(shot, start=0, duration=56)
right = film.place(shot, start=0, duration=56, at=(160, 0))
right.delay("hop", frames=6)
files = film.files()
assert files["ball.nothing"] != first.ncf()
```

The left ball now peaks at frames 7 and 36. The right peaks at 13 and
42. Both copies reference the same `ball.nothing`. Only `main.nothing`
records the delay. Call `right.delay("hop", frames=0)` to synchronize
the copies. Repeating the call replaces the delay in source frames.
The placement keeps its in-point and duration, so late plays can be cut off.

- Supply scene `fps`, a unique action name and a positive duration in
  frames or [exact seconds](#land-on-an-exact-cue-experimental). Names are
  case-sensitive and use ASCII letters, digits, underscores and hyphens.
  Schedule at least one play before freezing.
- Use `hop.linear(property, keys)`, `hop.hold(property, keys)` or
  `hop.animate(property, keys, ease=...)` on properties of a whole group,
  shape or mesh, unskinned mesh points, warp points, writable morph weights
  and IK, aim or follow mixes on the same scene timeline. For example,
  `ball.y` and `ball.opacity` can follow a play. Shape geometry such as
  a circle's radius, stroke width, views, placement properties and inline content
  cannot bind to the action. Local keys including their own
  repeats must fit one pass. Edit a key once to change every play.
- Keep `height` to revise the hop. Even with only one hop track,
  `ball.y.set_key(...)` cannot select it. Use `height.set_key(...)`.
  Pass `ball.y` when binding another action. To change just one play,
  use `again.retime(...)` or set `again.start`. Either edit can switch
  units. With `seconds` from `nothing.animation`, try
  `again.retime(start=seconds(5, 4))` to set an exact cue at 1¼ seconds.
  Read `at = again.start` and check `isinstance(at, int)`
  before doing frame arithmetic. Otherwise use `at.frame(fps=24)` for an
  exact conversion at this drawing's rate.
- Give `play` a start in frames or seconds, a positive `int` or `Fraction`
  for `rate` (default 1) and an optional `repeat` for whole passes. A play
  runs for `duration * repeat / rate`. Track and play both default to
  `fill="remove"`. To keep the final pose, freeze **both**.
- Try `again.retime(rate=2, repeat=2, fade_in=3, fade_out=2)` to replace
  several settings together. Fade lengths in scene frames or seconds
  span all passes together. Their sum must fit the playing time.
  A frozen play cannot fade out. Transforms fade against earlier motion.
  Opacity fades only with at least one linear or spline segment. Held
  opacity and discrete properties switch immediately.
- For overlap, count activation at the play start plus the first local
  key time divided by the rate. Later activation wins, then track order,
  then play order. All frame inputs must fit unsigned 32-bit integers.

## Turn and blink independently (experimental)

Move both eyes with one control. Give the far eye a smaller radius at
the end of the turn. Close both eyes with a separate blink. After the
first freeze, move only the far eye's halfway position.

```python
import nothing as n

scene = n.Scene(240, 160, fps=24, background="#182139FF")
face = scene.group(at=(120, 80))
face.circle(at=(0, 0), r=66, fill="#FFC252FF")
turn = face.morph("turn", min=-1, max=1)
blink = face.morph("blink")
near = face.ellipse(at=(-22, -8), rx=8, ry=12, fill="#182139FF")
far = face.ellipse(at=(22, -8), rx=8, ry=12, fill="#182139FF")

near.x.target(turn, 4)
far.x.target(turn, 46)
far.rx.target(turn, 5)
middle = far.x.target(turn, 32, at=.5)
near.ry.target(blink, 0)
far.ry.target(blink, 0)
turn.weight.linear([(0, 0), (24, 1)], fill="freeze")
blink.weight.linear([(15, 0), (18, 1), (21, 0)])

first = scene.freeze()
middle.set(38)
second = scene.freeze()
assert first != second
```

At frame 12 the far eye now sits at local x = 38. The turn still
finishes at frame 24 and the eyes close at frame 18.

- A morph belongs to its group and descendants on the same timeline.
  A sequence's placement, mask and effects stay on the parent clock.
  Declare new controls inside its inline content. Each control needs
  a unique scene ID, including across inline timelines.
- Set the base with `weight=` or `turn.set_weight(.25)`, default 0.
  Supply both `min` and `max` to offer a parameter to a host. A drive,
  combination or spring output stays private even with both bounds.
  An explicit base must fit the range. Keys can overshoot, and the reader clamps
  the sampled weight. Use `turn.weight.set_key(frame=24, value=.8)`
  to change a keyed weight independently of targets.
- Call `property.target(control, value)` with the **absolute** value at
  weight 1. Add in-betweens with `0 < at < 1` after the endpoint.
  Several properties can share a stop and several controls can add
  offsets to one property. Keep the returned handle to revise one
  value. A property with targets cannot also take a track.
- Try `rect.width.target(turn, 80)`, point lists or path data.
  Keyable properties such as brush spacing, morph weight, colors and
  held switches lack `target`. Author the base for a locator, individual
  corner radius, gradient coordinate, span size, line height or wrapping
  width. Match point counts, expanded path commands and arc flags.

### Drive a correction and switch drawings

Let a bent joint widen a disc. Light up a second disc only when the
joint bends and a separate control rises. Cross-fade two drawings, with
a separate highlight linked to the second drawing.

```python
import nothing as n
from nothing.animation import seconds

scene = n.Scene(200, 140, fps=24)
rig = scene.group(at=(90, 70))
upper = rig.group(name="upper")
lower = upper.group(name="lower")
upper.line((-60, 0), (0, 0)).stroke("white", width=8)
lower.line((0, 0), (50, 0)).stroke("white", width=8)
lower.rotation.linear([(0, 0), (20, 90)], fill="freeze")

bend = rig.morph("bend")
bend.drive_angle(upper, lower, [(0, 0), (90, 1)])
joint = rig.circle(at=(0, 0), r=5, fill="red")
joint.r.target(bend, 10)
switch = rig.morph("switch")
switch.weight.hold([(0, 0), (12, 1)], fill="freeze")
both = rig.morph("both")
both.combine([bend, switch], by="product")
lamp = rig.circle(at=(0, -30), r=5, fill="red")
lamp.transform(opacity=0)
lamp.opacity.target(both, 1)

round_tip = lower.group(name="round")
flat_tip = lower.group(name="flat")
shine = lower.group(name="shine")
round_tip.circle(at=(50, 0), r=8, fill="red")
flat_tip.rect(at=(50, 0), width=14, height=14, fill="red")
shine.circle(at=(48, -2), r=2, fill="white")
pose = rig.pose(switch, parts=[round_tip, (flat_tip, shine)], fade=seconds(1, 4))
first = scene.freeze()
pose.set_fade(3)
second = scene.freeze()
```

- Give a morph one weight source. For a drive or combine, leave out
  `weight`, keys and bounds. Use two or more increasing input values
  paired with output weights. Angles run from −180 to 180 degrees.
  To map another weight instead, try
  `rig.morph("soft").drive_weight(bend, [(0, 0), (.5, .2), (1, 1)])`.
  A drive holds its endpoint weights outside the curve. Combine two or
  more controls with `by="min"` or `by="product"`.
- Driven and combined weights can change contour geometry, mesh or
  warp points, opacity, order and helper group transforms. Keep those
  transforms off groups read by an angle drive, IK or bone spring and
  their ancestors. Nothing evaluates the resulting pose at each sample.
- A pose reads a keyed control or parameter. The nearest part wins,
  counting from zero, with ties rounded up. Each group can appear
  once across all poses. Relink parts with `pose.set_parts(...)`.
  Fades take frames or exact seconds. The default is half a second.

## Reach for a moving target (experimental)

The arm reaches for the red dot. The pointer aims at the same dot and
a marker follows its x position. A pendant swings as the hand moves.
Revise just the last x key, leaving all four relationships intact.

```python
import nothing as n
from nothing.animation import seconds

scene = n.Scene(240, 180, fps=24, background="#142239FF")
dot = scene.group(name="goal", at=(176, 80), order=1)
motion = dot.x.linear([(0, 176), (18, 122)], fill="freeze")
dot.y.linear([(0, 80), (18, 40)], fill="freeze")

upper = scene.group(name="upper", at=(72, 80))
upper.line((0, 0), (56, 0)).stroke("white", width=8)
lower = upper.group(name="lower", at=(56, 0))
lower.line((0, 0), (48, 0)).stroke("#4DCAB6FF", width=8)
arm = scene.ik([upper, lower], tip=(48, 0), target=dot, bend="cw")
arm.mix.linear([(0, 0), (6, 1)], fill="freeze")

pointer = scene.group(at=(36, 44))
pointer.path("M0 -5 L24 0 L0 5 Z", fill="white")
pointer.aim(dot)
marker = scene.group(at=(0, 160))
marker.circle(at=(0, 0), r=4, fill="red")
marker.follow(dot, axis="x")
pendant = lower.group(name="charm", at=(48, 0))
pendant.line((0, 0), (0, 18)).stroke("white", width=2)
pendant.circle(at=(0, 18), r=4, fill="#FFC252FF")
lower.spring([pendant], frequency=2, damping=0.3, reach=18, resets=[seconds(1)])
dot.circle(at=(0, 0), r=4, fill="red")

first = scene.freeze()
motion.set_key(frame=18, value=140)
second = scene.freeze()
assert first.ncf() != second.ncf()
```

- Give referenced groups a unique `name`. Pass their handles on the same
  timeline. `scene`, `group` and `sequence.content` can each own an `ik` or
  a bone `spring`. Start with a direct child and list its children in a chain.
  An IK chain has exactly two bones. Use `tip` in the second bone's local
  coordinates and choose the joint side with `bend="cw"` or `"ccw"`.
  Declare independent IK chains before ones that use their results. Within
  an owner, chains run in call order, before chains inside child groups.
- Each group can receive one `aim` (turn local +x) or `follow` (axes
  `"xy"`, `"x"` or `"y"`). Keep these groups outside shapes and warps.
  They cannot move inputs to other constraints or angle drives. All three
  controls accept `mix` from 0 to 1, default 1. Use `arm.set_mix(0.5)` to
  change the base and `arm.mix` for keys, including action tracks.
- Springs take frequency in hertz, a positive damping ratio, reach in
  timeline root units and an optional signed scale. Supply one number or
  one per link. Reset instants must increase, even when mixing frames
  and `seconds(...)`. A bone may belong to one IK chain or one spring.
  Nothing checks sampled transforms and lengths that depend on morph weights.

For a response to a turn parameter, use a group spring that writes
weights. This one moves a line's tip as the turn changes. The input translates
the pivot by 64 units and turns it 10 degrees per unit of weight. Each
degree of swing contributes 0.08 to the output weight.

```python
import nothing as n

scene = n.Scene(160, 160, fps=24)
rig = scene.group()
turn = rig.morph("turn", min=-1, max=1)
sway = rig.morph("sway")
turn.weight.linear([(0, 0), (8, 1), (24, 0)])
line = rig.line((80, 20), (80, 120))
line.stroke("red", width=4)
line.x2.target(sway, 110)
rig.morph_spring([sway], inputs=[turn.input(x=64, angle=10)],
                 frequency=2, damping=0.3, reach=70, scale=0.08)
drawing = scene.freeze()
```

Each input reads a keyed control or parameter. An output can have bounds
and targets. The spring supplies its weight. Leave the base weight, keys,
drive and combine unset.

## Bind a contour and bend two paintings (experimental)

Turn a ribbon's far end. The first point stays pinned, the two curve
handles follow the turn partway and the last point follows it fully.
Then rebind the whole line to the turning end.

```python
import nothing as n

scene = n.Scene(160, 120, fps=24)
pin = scene.group(name="pin")
tip = scene.group(name="tip", pivot=(80, 54))
tip.rotation.linear([(0, 0), (12, 45)], fill="freeze")
ribbon = scene.path("M20 54 C60 34 100 74 140 54")
ribbon.stroke("red", width=8)
bind = ribbon.skin(pin, tip, weights=[(1, 0), (.75, .25), (.25, .75), (0, 1)])
bent = scene.freeze()
bind.rebind(tip)
rigid = scene.freeze()
assert bent != rigid
```

- Use `skin` on paths, polygons, polylines and meshes. Give named group
  handles from the same timeline in column order. Each point needs one
  row of nonnegative weights summing to 1 within 0.001. The reader
  normalizes each row. For one bone, omit the rows to give it full weight.
  Use `rebind` to replace all bones and weights in one edit.
- Count every coordinate pair in an absolute `M`, `L`, `Q` or `C`, including
  implicit repeats. A `Z` or `z` takes no row. The skinned `d` or `points`
  can take morph targets. Animate the bones or morph weights to move it.
- Keep bones outside shapes. Keep locators off the bones, skinned artwork
  and their ancestors on this timeline. The SDK checks for zero base
  scales. Nothing checks the resolved rest transforms, including morphs.

Put two painted triangles under the same grids. A key lifts the right
side and a morph folds the left side. Each grid moves only mesh vertices.
For playback, supply two 100 × 80 stills beside the saved scene.
The [mesh texture formats](#clip-by-a-painting-experimental) include static SVG.

```python
import nothing as n

scene = n.Scene(100, 80, fps=24)
rig = scene.group()
fold = rig.morph("fold", min=0, max=1)
rest = [(0, 0), (100, 0), (0, 80), (100, 80)]
outer = rig.warp(width=100, height=80, columns=1, rows=1, points=rest)
inner = outer.warp(width=100, height=80, columns=1, rows=1, points=rest)
inner.mesh("blue.png", points=rest, triangles=[(0, 1, 2)])
inner.group().mesh("gold.png", points=rest, triangles=[(1, 3, 2)])
lifted = [(0, 0), (100, 0), (0, 80), (100, 60)]
outer.points.linear([(0, rest), (12, lifted)], fill="freeze")
inner.points.target(fold, [(15, 10), (100, 0), (0, 80), (100, 80)])
fold.weight.linear([(12, 0), (24, 1)], fill="freeze")
drawing = scene.freeze()
```

- Add a `warp` to a scene, group, inline sequence's `content` or another
  warp. Inside a warp, draw only meshes, nested warps and groups of them.
  The inner grid acts first. Use `at=(x, y)` for the top left, default (0, 0).
- Count 1 to 64 cells per axis. Write `(columns + 1) * (rows + 1)` points
  in parent coordinates, left to right from the top row. Omit `points`
  for a regular static grid. To animate or morph, supply the initial
  points and keep their count even on held keys.

## Discover a drawing's controls (experimental)

An artist sends a bird that hops. Find out which gestures and
expressions are available before directing a second copy.

```text
from nothing.edit import controls

bird = controls("bird-hop.nothing")
print(bird.fps, bird.actions)       # 24 ('hop',)
print(list(bird.parameters))       # ['blink']
```

For this 208 × 216 drawing, delay both hops on the right and close
its eye briefly. Save the new page beside the original.

```text
from pathlib import Path
import nothing as n

eye = bird.parameters["blink"]
page = n.Scene(416, 216, fps=24)
page.sequence("bird-hop.nothing", start=0, duration=48)
right = page.sequence("bird-hop.nothing", start=0, duration=48, at=(208, 0))
right.parameter(eye.name, [(0, eye.base), (8, eye.max), (12, eye.base)])
right.delay("hop", frames=6)
Path("pair.nothing").write_bytes(page.freeze().ncf())
```

- `controls(scene.freeze())` reads the same declarations in memory.
  The snapshot lists just this drawing's inputs. Inspect a linked child
  separately. The reader never opens other files or starts Nothing.
- `parameters` is a read-only mapping in declaration order. Each value
  has a `name`, `min`, `max`, `base` and `keyed` flag. The base is the
  declared weight or zero, clamped to the range. A keyed track can
  start elsewhere. Use `parameter(name, None)` to restore the source
  performance. Assigning the base would hold a constant weight.
- `actions` is a tuple of names. An action and a parameter can share a
  name. `fps` is an exact fraction or `None` for an untimed scene.
- A miss in `parameters` raises `KeyError` before changing the page.
  A file-backed placement accepts names without opening the source.
  If you already assigned `"wink"` and Nothing rejected it, clear that exact
  spelling with `right.parameter("wink", None)` before setting `"blink"`.
  Clear a misspelled delay with `frames=0`.
- Read errors propagate as `OSError`. Malformed XML and
  conflicting control declarations raise `ValueError`. This reads
  declarations from a valid source. Reread after the file changes and
  run `nothing check pair.nothing` to validate the edit and its dependencies.

## Direct two copies of one drawing (experimental)

Send the second copy a different tilt and delay its hop by a quarter
second. Both placements read the same frozen source.

```python
import nothing as n
from nothing.animation import seconds
from nothing.edit import Composition, Shot

scene = n.Scene(100, 100, fps=24)
tile = scene.group(at=(50, 55))
tile.rect(at=(0, 0), width=56, height=18, fill="red")
tilt = tile.morph("tilt", min=-1, max=1)
tile.rotation.target(tilt, 30)
hop = scene.action("hop", duration=12)
hop.linear(tile.y, [(0, 55), (6, 30), (12, 55)])
hop.play(start=0)
shot = Shot("tile", scene.freeze(), frames=24)
film = Composition(200, 100, fps=24)
left = film.place(shot, start=0, duration=24)
right = film.place(shot, start=0, duration=24, at=(100, 0))
left.parameter("tilt", -0.5)
right.parameter("tilt", [(0, 0), (12, 1), (seconds(1), 0)])
right.delay("hop", seconds=seconds(1, 4))
files = film.files()
```

- Give `parameter` one number or one or more increasing (time, value)
  pairs in source time. Values interpolate linearly, hold at both ends
  and clamp to the source range. A host input takes precedence. Call again
  to replace one assignment, or pass `None` to restore the source weight.
  Use `delay("hop", frames=6)` for source frames and zero to clear.
- A `Shot` checks names and times against its frozen drawing. Only morphs
  with both bounds and no drive, combine or spring writer accept input.
  On a miss, `parameter` and `delay` report available names for that
  operation when known. Retry on the same placement.
  A placement from `scene.sequence("tile.nothing", start=0, duration=24)`
  takes the same calls without opening the file. Nothing checks external
  names, source rates and the order of mixed frame and second addresses.
  Inline content, audio and footage cannot take saved performances.

## Move a group and keep the caption fixed

```python
import nothing as n

page = n.Scene(320, 180, fps=24, background="#112233FF")
badge = page.group(at=(100, 60))
badge.rect(at=(0, 0), width=96, height=36, radius=12, fill="#248C89FF")
badge.text("12", at=(0, 8), font="Arial", size=24, anchor="middle", fill="white")
badge.x.linear([(0, 100), (12, 220)], fill="freeze")
for axis in (badge.scale_x, badge.scale_y):
    axis.linear([(4, 1), (8, 1.25), (12, 1)])

line = page.text(
    "Gate", at=(160, 142), font="Arial", size=28,
    weight=700, anchor="middle", fill="white",
)
word = line.span(" open", fill="#FF000000")
word.fill.hold([(0, "#FF000000"), (8, "red")], fill="freeze")
picture = page.freeze()
```

At frame 8 the badge is centered at (180, 60) and scaled to 125%.
The word “open” turns red. Its transparent letters already occupied
space, so “Gate” stays in place.

- Scenes and groups accept shapes and groups in paint order.
  A group defaults to `at=(0, 0)`, `scale=(1, 1)`, `rotation=0`
  and `opacity=1`. It scales around its local origin, rotates clockwise
  in degrees, then translates. Negative scale reflects an axis. Opacity
  ranges from 0 to 1 and applies once to the whole group.
- A group's `x`, `y`, `scale_x`, `scale_y`, `rotation` and `opacity` take
  independent tracks on the scene clock. Each uses the same `linear`,
  `hold` and `set_key` methods as rectangle width.
- `text(copy, at=..., font=..., size=..., fill=...)` places one editable
  text block at its first baseline. Choose one family name, positive size, integer
  `weight` from 1 through 1000 (default 400) and `anchor` of `"start"`
  (default), `"middle"` or `"end"`. The reader resolves fonts and lays
  out the text. Use plain copy or start with `""` for spans alone.
- `line.span(copy, fill=...)` appends literal text with its own paint.
  Spaces and tabs are preserved exactly. Supply any word separators
  yourself. Literal line breaks are valid. Invalid XML characters are rejected.
  Keep each shaped cluster within one fill, including combining marks.
  `span.fill` keys the bottom local layer when it is solid. An inherited
  fill has no local layer. Give the span `fill=` or call `span.add_paint("red")`
  before keying it. For a paint stack use `span.paints[i]` to edit each layer.
  Linear keys interpolate straight sRGB and alpha separately. Use the
  same RGB at both ends of a fade to keep the hue.

## Change a word in place (experimental)

**One change takes two keys.** To change “Hill” to “Pier” at frame 24,
use `word.value.hold([(0, "Hill"), (24, "Pier")], fill="freeze")`.
The first key repeats the original copy. The second replaces it and
`fill="freeze"` keeps the new copy. For a whole line without spans,
use `line.value.hold` in the same way.

Make a station sign change at frame 24. Let the new name grow briefly
and settle. Then revise just that name.

```python
import nothing as n

scene = n.Scene(640, 180, fps=24, background="#112233FF")
line = scene.text("Next stop ", at=(320, 104), font="Arial", size=36,
                  anchor="middle", fill="white")
word = line.span("Hill", fill="white")
name = word.value.hold([(12, "Park"), (24, "Waterfront")], fill="freeze")
word.size.linear([(24, 36), (28, 48), (32, 36)])
word.fill.hold([(24, "red"), (32, "white")])
first = scene.freeze()
name.set_key(frame=24, value="Pier")
second = scene.freeze()
assert first.ncf() != second.ncf()
```

Both versions read “Next stop Hill” through frame 11 and “Next stop
Park” from 12 through 23. At frame 28, “Waterfront” in the first version
and “Pier” in the second are red at size 48. At frame 32 the new name
stays, back in white at size 36. The reader lays out the whole line at
each sample, keeping it centered on x = 320 as the word changes width.

- To replace an entire line, use `line.value.hold(keys)` on a line
  without spans. Once you add a span, use `span.value.hold(keys)` on
  the part that changes. Adding a span to a line with a value track
  also raises `ValueError`. Each copy key holds a literal string.
  Empty strings, repeated values, spaces, tabs and line breaks are valid.
  Pass characters such as `&` and `<` directly. Copy has no `linear` method.
- Both `line.size` and `span.size` take `linear` or `hold`. Give absolute
  font sizes in the same local units as `size=`. Base sizes and keys
  must stay finite and positive at single precision. A span inherits
  the enclosing size whenever its own size and track are absent or inactive.
- Supply scene `fps` and at least two keys in increasing time order.
  [Frame and time keys](#land-on-an-exact-cue-experimental) work on
  both text and spans.

## Move the letters (experimental)

Measure once with a matching Nothing CLI. Draw the title twice and rotate
just the first piece of the upper copy. Change `SPIN` to `SWIRL` and
rerun. The upper title still fits a 192-unit advance.

```text
import nothing as n
from nothing.typography import measure

scene = n.Scene(320, 220, fps=24, background="#182139FF")
line = measure("SPIN", font="Arial", size=72, weight=700)
fit = min(1, 192 / line.advance)
title = scene.group(at=(160, 80), scale=(fit, fit))
letters = line.draw(title, at=(0, 0), anchor="middle", fill="white")
letters[0].group.rotation.linear([(0, -30), (12, 0)])

arc = scene.path("M 20,190 Q 160,150 300,190")
lower = line.follow(arc, start=0.1, end=0.9, fill="red")
for part in lower:
    part.group.along.linear([(0, part.along - 0.1), (12, part.along)])
picture = scene.freeze()
```

To check a new label before placing it, pass the entry you will render.
Two edits can give the same family name different faces. For example,
put Aileron Black at `retail/type/Aileron-Black.otf`. Save this array as
`retail/ncf-fonts.json` beside `retail/composition.timeline`.

```json
[{"family": "Pip Sans", "weight": 900, "path": "type/Aileron-Black.otf"}]
```

Include every face the entry needs. Font paths start at the manifest's
folder and cannot contain `..`. If you also open `retail/lobby/` as its
own edit, give it its own `ncf-fonts.json` and `type/Aileron-Black.otf`.
It can still share drawings with the parent. Use the same family and
weight when measuring and drawing the label.

```text
from nothing.typography import measure

label = measure("Double Cherry", font="Pip Sans", size=42, weight=900, entry="retail")
print(label.advance)  # 301.938 with the retail project's Aileron Black
```

**Lift the second word as the spelling changes.** With this face,
`Double Cherry` fits 296 units at size 41. `Double Cherry!` needs 39.
The first word moves too. Measure both layouts at 39 and switch the
whole line at frame 6. Use the same motion on both.

```text
import nothing as n
from nothing.typography import measure

card = n.Scene(384, 96, fps=24)
for i, copy in enumerate(("Double Cherry", "Double Cherry!")):
    line = measure(copy, font="Pip Sans", size=39, weight=900, entry="retail")
    layer = card.group()
    _, word = line.draw(layer, by="word", at=(192, 60), anchor="middle", fill="white")
    layer.opacity.hold([(0, 1 - i), (6, i)], fill="freeze")
    word.group.y.linear([(0, word.y), (6, word.y - 8), (12, word.y)], fill="freeze")
drawing = card.freeze()
```

`word.text` is the original string. Calling `word.group.text(...)`
appends another child. For copy changes without independent word motion,
keep one [editable line or span](#change-a-word-in-place-experimental).

- `measure` runs `nothing measure-text` once. Use `executable="/path/to/nothing"`
  to choose a build. Give one nonempty left-to-right line of printable
  ASCII, Latin letters or combining accents (U+0300–036F except U+034F).
  Use one family, positive size and integer weight from 1 through 1000
  (default 400). The returned `advance` includes spaces at both ends.
  Ink can extend past the advance.
- `entry` accepts an existing project folder, `composition.timeline` or
  standalone `.nothing` file. For linked artwork pass the film entry.
  Its adjacent `ncf-fonts.json` supplies the entire font collection.
  A broken binding fails the query. Without a manifest, or with `entry`
  omitted, Nothing uses installed fonts. The query reads fonts without
  validating the film. Use a CLI with `measure-text --entry` and the
  same entry for playback. Standalone `n.render(drawing, ...)` uses
  installed fonts. It can fail on the alias or silently use another
  face with the same name.
- A missing executable raises `FileNotFoundError`. Invalid arguments
  such as empty copy raise `TypeError` or `ValueError`. A native refusal
  or invalid measurement raises `RuntimeError`. Nothing refuses fallback and
  clusters that would change shape when drawn alone. Where glyphs
  overlap, separately painted pieces can still blend differently.
- Each `draw` or `follow` adds fresh editable groups without running Nothing.
  Both return a tuple in reading order. Each record has `text`, `group`
  and the group's initial position. A group pivots at the midpoint of
  its advance on the baseline. Space advances count without adding
  groups. The default `by="cluster"` keeps a ligature or a letter with
  its accent together. Use `by="word"` for one group per stretch of
  nonspace clusters. Each cluster keeps its own text node inside.
- `draw` takes a scene, group or inline `sequence.content`. Give an
  `at` pair and choose the same `anchor` as for `text`. Use `part.x`
  and `part.y` for the local rest position. A group inside a warp
  refuses visible text before adding any children. Retry with the
  same measured line on a parent outside the warp.
- `follow` maps pivots onto a [contour that accepts attachments](#follow-a-contour-experimental).
  Each group faces the tangent. Read `part.along` for the initial position and animate
  `part.group.along`. Supply an increasing interval, default 0 to 1.
  Closed contours such as circles allow intervals across laps, for
  example `start=0.75, end=1.25`. The interval changes spacing at the
  original size. Check for overlap after bending or shortening the host.
- The positions are a snapshot. Measure again after changing the copy,
  style, binding or font file. Even when the total advance stays the
  same, individual word positions can change.

## Follow a contour (experimental)

Draw a stripe over a wider line. Make the tip face the direction of travel
and leave a dot on the bend.

```python
import nothing as n

scene = n.Scene(160, 120, fps=24, background="#112233FF")
route = scene.polyline([(30, 30), (90, 30), (90, 70)])
route.stroke("#557085FF", width=12, join="round")
stripe = route.stroke("white", width=5, join="round", end=0)
route.at_vertex(1).circle(at=(0, 0), r=5, fill="white")
tip = route.attach(orient="auto")
tip.path("M -6,-7 L 9,0 L -6,7 Z", fill="red")

keys = [(0, 0), (24, 1)]
stripe.end.linear(keys, fill="freeze")
tip.along.linear(keys, fill="freeze")
stripe.width.linear([(24, 5), (28, 9), (32, 5)])
stripe.color.hold([(0, "white"), (24, "#FFCE62FF")], fill="freeze")
first = scene.freeze()
route.set_points([(30, 30), (90, 30), (90, 90)])
second = scene.freeze()
```

At frame 18 the stripe and the tip's origin have traveled 75% of the
route. Extending the last leg moves both from (90, 45) to (90, 60).
The bend stays at (90, 30). On arrival at frame 24 the stripe turns
gold and briefly widens. The wider line underneath stays the same.
NCF stores the route once. Editing its geometry moves both followers.
To retime the tip with the stripe, edit both progress tracks.

- A `line(start, end)` connects two points. Key `x1`, `y1`, `x2` and `y2`
  to move its ends independently. Add a stroke for a visible line.
- A `polyline(points)` stays open even if its endpoints coincide.
  A `polygon(points)` closes automatically. Supply a list or tuple of
  point pairs. An empty list has no travel. An `along` follower then
  sits at the local origin. `set_points` edits the
  base without changing its vertex count. `points.linear` interpolates
  lists of equal length. `points.hold` can change the length at a key.
- For curves, try `scene.path("M 20,70 C 40,10 100,10 120,70")`.
  [Path data](#morph-a-wave-behind-glass-experimental) can contain
  multiple subpaths. Fill closes open contours for the interior alone.
  Use `fill_rule.hold` to switch between `"nonzero"` and `"evenodd"`.
- For `attach` and measured `follow`, use a line, polyline, polygon,
  rectangle, circle, ellipse or single-contour path. No paint is needed.
  Empty and compound paths and Boolean operands cannot host these
  groups. A second move or a command after `Z` starts another contour.
- Each `stroke(color, width=...)` adds a layer above earlier strokes.
  Its uniform `width` and solid `color` each take `linear`, `hold` and
  `set_key`. Width is nonnegative. Choose `cap` from `"butt"` (default),
  `"round"` or `"square"` and `join` from `"miter"` (default), `"round"`
  or `"bevel"`.
- Stroke `start` and `end` default to 0 and 1. `attach(along=0)` returns
  a group above the strokes. Its `along` and both trim properties take
  `linear`, `hold` and `set_key`. All three measure local arc length
  from 0 to 1. A single closed contour accepts negative and multi-lap
  values. Compound paths take a trim across their combined length.
  An end at or before the start leaves the stripe empty.
- On lines, point lists or single paths, `at_vertex(index)` starts a
  group at a zero-based vertex. Key `group.vertex` to visit other indices.
  Count segment endpoints after the initial point, skipping curve
  controls and `Z`. Both group constructors accept `orient="none"`
  (default) or `"auto"`. At a bend, `"auto"` follows the outgoing
  direction for `along` and bisects the turn for a vertex.

## Reach a bend on cue (experimental)

Reach the corner at frame 8, wait there until frame 12 and finish at
frame 24. The two middle observations share a position. Keep both.

```python
import nothing as n
from nothing.recipes import vertex_progress

scene = n.Scene(160, 120, fps=24, background="#112233FF")
points = [(30, 30), (90, 30), (90, 30), (90, 70)]
frames = [0, 8, 12, 24]
progress = vertex_progress(points)
keys = list(zip(frames, progress, strict=True))

route = scene.polyline(points)
stripe = route.stroke("red", width=4, end=0)
tip = route.attach()
tip.circle(at=(0, 0), r=5, fill="white")
stripe.end.linear(keys, fill="freeze")
tip.along.linear(keys, fill="freeze")
drawing = scene.freeze()
```

The bend is 60 of 100 units along the line. Both middle values are
`0.6`. Change the last point to `(90, 90)` and rerun. Both become `0.5`.
Editing only the geometry would leave the tip 12 units past the corner
at frame 8. Recompute the fractions and update both tracks after a reroute.
Only the points and ordinary tracks survive in the drawing.

Pass a list or tuple of local `(x, y)` pairs as for `scene.polyline`.
Use finite `int` or `float` coordinates in single-precision range.
The result is a tuple of Python floats from 0 to 1, one per vertex.
Returning to the start counts as travel. With fewer than two distinct
positions there is no distance to divide by, so the recipe raises
`ValueError`. Use a stationary mark for that case. Compute new fractions
before calling `set_points`. Equal consecutive fractions with different
times create a wait. A later return to the dock has a larger fraction.

The recipe measures straight segments in the supplied snapshot. It
doesn't evaluate SVG curves, animated geometry or renderer rounding.
For a sampled curve, measure all the points and pick just the waypoints
you need, such as `progress[5]`. Use the same keys and easing on both
tracks with [`animate`](#land-on-an-exact-cue-experimental).

## Light a ring, then draw it on (experimental)

Move a warm highlight around a dial. The center and the rim start with
the same colors. Only the rim's highlight moves.

```python
import nothing as n
from nothing import paint

scene = n.Scene(240, 240, fps=24, background="#100D28FF")
stops = [(0, "#804DFBFF"), (0.25, "#FFDF87FF"), (1, "#804DFBFF")]
glow = paint.sweep((0, 0), stops)
dial = scene.circle(at=(120, 120), r=86, fill=[glow, "#100D28E0"])
rim = dial.stroke(glow, width=10, cap="round", end=0)
rim.end.linear([(0, 0), (24, 1)], fill="freeze")
rim.paints[0].stops[1].offset.linear([(0, 0.25), (24, 0.9)], fill="freeze")
drawing = scene.freeze()
```

- A shape's or span's `fill=` and a stroke's `color=` accept a color, a
  paint or a list of layers from bottom to top. For example, try
  `dial.stroke(color=[glow, "#FFFFFF40"], width=4)`. Use `add_paint`
  for one more layer.
  Access each application through `paints[i]`. On a solid, key `color`.
  `stroke.color` and `span.fill` both mean `paints[0].color`. If the
  bottom layer is a gradient, use `paints[1].color` for a solid above
  it. An opaque top layer can hide a successful edit underneath.
  Try `paint.solid("white", blend_mode="screen")` or set `blend_mode` on
  any paint. Use `hold` on that property to switch between `"normal"`,
  `"multiply"` and `"screen"`.
- Try `paint.linear(start, end, stops)`, `radial(center, r, stops)`,
  `sweep(center, stops)` or `diamond(center, radii, stops)` in local
  coordinates. For a diamond the color reaches the last stop at either
  axis radius when the last offset is one. Key the ramp's
  coordinates or a stop's `offset` and `color`. To switch `type` with
  held keys, supply the coordinates for all types up front, for example
  `paint.gradient("sweep", stops, center=(0, 0), r=86)` for a switch to radial.
- Each stroke has a `width` and `miter_limit` (at least 1), plus held
  `cap`, `join` and `align` settings. For portable work use `"inside"` or
  `"outside"` on one simple closed contour. The Nothing trial also aligns
  closed compound paths against their whole filled region, including
  holes. Use `"center"` for mixed open and closed paths, brushes, text
  and Boolean outlines. Text and Boolean outlines take plain strokes
  without trims or brushes.

**Change the ink.** Fit a tapered mark to the rim as it grows. Save this
filled path as `taper.svg` beside the drawing's `.nothing` file.

```svg
<svg xmlns="http://www.w3.org/2000/svg" width="100" height="20">
  <path fill="#000000" d="M0 0 L100 10 L0 20 Z"/>
</svg>
```

```python
import nothing as n

scene = n.Scene(240, 240, fps=24)
rim = scene.circle(at=(120, 120), r=86).stroke("red", width=10, end=0)
rim.end.linear([(0, 0), (24, 1)], fill="freeze")
nib = rim.brush("taper.svg", slice=(2, 3), widths=(0.3, 1, 0.6))
nib.type.hold([(0, "stretch"), (12, "stretch-progressive")], fill="freeze")
drawing = scene.freeze()
```

Stretch refits the artwork into the visible arc. Progressive reveal keeps
it fixed to the whole path. Protect the ends with `slice` in artwork units.
The stroke's width multipliers are evenly spaced unless you supply matching
`positions` from 0 to 1. All three settings take held keys.

For a dotted rim, scatter copies instead.

```python
import nothing as n

scene = n.Scene(240, 240, fps=24)
rim = scene.circle(at=(120, 120), r=86).stroke("red", width=10, end=0)
rim.end.linear([(0, 0), (24, 1)], fill="freeze")
marks = rim.brush("dot.png", type="scatter", spacing=20, orient="auto",
                  seed=42, size_variation=0.3, angle_variation=12)
marks.phase.linear([(0, 0), (24, 20)], fill="freeze")
drawing = scene.freeze()
```

Scatter reveals whole copies. Positive `spacing` measures the distance
between centers along the contour in local units. To switch into scatter
with a held type key, supply `spacing` at creation and omit static
`widths`. A taper can use `widths.hold(..., fill="remove")` ending
at the switch. If the switch comes one frame early, the width profile
and scatter conflict on that frame. `nothing check` can pass. Render both
sides of the switch and the switch itself. Choose `overlap="max"`
to keep the strongest alpha where copies meet. The default accumulates it.

**Change the spacing.** For a fixed distance, edit `spacing=` in the
original call and rerun the drawing. The brush handle is read-only.
To change the distance over time, create at least two keys with `hold`
or `linear`. Only then can `set_key` revise a key on the same brush.

```python
import nothing as n

scene = n.Scene(280, 80, fps=24)
stroke = scene.line((20, 40), (260, 40)).stroke("red", width=8)
brush = stroke.brush("star.svg", type="scatter", spacing=60)
brush.spacing.hold([(0, 60), (12, 30)], fill="freeze")
first = scene.freeze()
brush.spacing.set_key(frame=12, value=40)
second = scene.freeze()
```

Brushes use filled SVG paths or PNG alpha. For the picture's own colors
use `paint.image("dot.png")` as a layer. Both write a relative reference.
Save the artwork beside the declaring file and check the project with
`nothing check`. The SDK leaves asset loading and sampled combinations to Nothing.

## Morph a wave behind glass (experimental)

Flip a wave over half a second. Bring the glass into focus by editing
the blur on the panel. The rest of the wave stays sharp.

```python
import nothing as n

scene = n.Scene(320, 180, fps=24, background="#151738FF")
low = "M0 90 Q80 160 160 90 T320 90 V180 H0 Z"
high = "M0 90 Q80 20 160 90 T320 90 V180 H0 Z"
wave = scene.path(low, fill="#37D9C1FF")
wave.d.linear([(0, low), (12, high), (24, low)], fill="freeze")

card = scene.rect(at=(160, 90), width=148, height=96, radius=18, fill="#FFFFFF30")
card.box_shadow("#07143155", dy=5, sigma=6, spread=-1)
card.box_shadow("#FFFFFFA0", dy=1, inset=True)
glass = card.backdrop_blur(8)
glass.sigma.linear([(0, 8), (12, 0), (24, 8)], fill="freeze")
drawing = scene.freeze()
```

- `path(d)` accepts SVG path data, including relative commands, repeated
  arguments, smooth curves, arcs and multiple subpaths. It preserves your
  spelling. For `d.linear` match commands and coordinate modes after
  expanding repeated arguments. `Z` and `z` match. Use `d.hold` to switch
  outlines freely. `fill_rule="evenodd"` cuts holes through nested contours.
- On a shape, group or shot placement, `blur(sigma)`, `drop_shadow(color,
  dx=0, dy=0, sigma=0)` and `inner_shadow(...)` process the assembled image
  in call order. Repeating an operation adds another editable step.
  Each handle exposes its own `sigma`. The shadows also expose `dx`, `dy`
  and `color`. Use `linear`, `hold` or `set_key` on these properties.
- `backdrop_blur(sigma)` softens earlier painting beneath a shape. Add
  it once. Groups and placements require a
  [mask on that same owner](#move-a-highlight-behind-a-word-experimental).
  A rectangle's `box_shadow` follows its outline even with no fill.
  Animate its signed `spread`, or switch `inset` with `hold`. All blur
  values are nonnegative Gaussian standard deviations in local units.

## Repaint a picture with your own shader (provisional)

A shader is a function of yours in a WGSL file. It gets a point and the
color there and returns the color you want instead. Here a boat turns
into a pencil drawing, then night falls over the whole picture. Save this
as `looks/pencil.wgsl` beside the drawing.

```wgsl
fn effect(p: vec2f, color: vec4f, amount: f32, paper: vec4f) -> vec4f {
    let stripe = smoothstep(0.35, 0.65, abs(2.0 * fract((p.x + p.y) / 6.0) - 1.0));
    return mix(color, mix(color, paper * color.a, stripe), amount);
}
```

And this as `looks/dusk.wgsl`.

```wgsl
fn effect(p: vec2f, color: vec4f, amount: f32) -> vec4f {
    return mix(color, color * vec4f(0.05, 0.08, 0.2, 1.0), amount);
}
```

The drawing links both and gives their controls a value.

```python
import nothing as n

scene = n.Scene(320, 180, fps=24, background="#BFDCEBFF")
boat = scene.group(at=(160, 110))
boat.path("M-70 0H70L48 28H-48Z", fill="#B9552FFF")
boat.path("M0 -84V-8H46Z", fill="#F7F1DCFF")
pencil = boat.shader("looks/pencil.wgsl", amount=0, paper="#F6EFE0FF")
pencil.amount.linear([(12, 0), (36, 1)], fill="freeze")

view = scene.camera("view")
dusk = view.shader("looks/dusk.wgsl", amount=0)
dusk.amount.linear([(48, 0), (72, 1)], fill="freeze")
drawing = scene.freeze()
```

Save `drawing.ncf()` as `boat.nothing` next to `looks` and render it. A
shader is a program, so the engine runs those of a file only if you say so.
`nothing check` runs none and needs no consent.

```sh
nothing check boat.nothing
nothing render --allow-shaders boat.nothing --frames 0,36,72 --out boat
```

- Every input after the first two is a control. Give each one a value by
  name, a number for an `f32` and a color for a `vec4f`. The returned
  handle has a property for each, with the same `linear`, `hold` and
  `set_key` as width. Keys keep the kind of the first value.
- For a name that Python keeps for itself, pass `**{"lambda": 3}` and
  read the control in brackets, `pencil["lambda"]`. Brackets reach every
  control, and a loop over the handle goes through their names. The call
  refuses the names that WGSL reserves and those that the engine uses. The
  engine has `p`, `color`, `source`, `bounds` and all names that begin with
  `nothing_`.
- `shader(...)` works on a shape, group or shot placement, in call order
  with `blur` and the shadows. There `p` is a point in the drawable's own
  units. On a camera it works on the finished picture while the scene
  shows that camera, and `p` counts from the top left corner of the frame.
- `at` moves the points of a circle or a rectangle, but not those of a text.
  Write the word at `(0, 0)` in a group with a place of its own, and its
  shader moves along.
- One file fits a picture of any size. In it `bounds()` gives the left edge,
  the top edge, the width and the height of what the shader repaints. So
  `(p - bounds().xy) / bounds().zw` goes from 0 to 1 across it.
  [What counts](../../ncf/spec/filters.md#where-it-paints)
- The path is relative to the `.nothing` file. Neither the call nor
  `freeze()` opens it. A mistake in the WGSL file, or a control that is
  missing or misspelled there, shows when the drawing is checked or painted.

The [format](../../ncf/spec/filters.md#shaders) says what else a file may
do, such as reading the picture nearby with `source` or painting past the
edge with `reach`. The rules and these two calls may still change.

## Ask for source frames in any order

```python
from fractions import Fraction
import nothing as n


def stamp(seconds):
    return str(seconds).encode("ascii")


source = n.Source(duration=Fraction(2), fps=24, sample=stamp)
assert source.request(frames=[18, 0, 1, 18]) == (b"3/4", b"0", b"1/24", b"3/4")
```

Use positive `int` or `Fraction` values for duration in seconds and
frames per second. Pass a nonempty ordered sequence of zero-based
integer indices such as a list, tuple, `UserList` or range. A frame exists exactly
when `0 <= frame / fps < duration`. The whole batch is checked before
the first callback. Floats and booleans are invalid clock inputs.

Each request runs the trusted function once per entry, including repeats,
with exact local seconds as a `Fraction`. Results come back unchanged in
a tuple. If the function returns a still drawing for a source instant,
render frame zero of that drawing. A callback can also return arbitrary
Python values. An exception stops the request. Earlier side effects remain.
The producer owns any state, replay and reproducibility across seeks.

## Follow the last action to finish

The bread rises and the toaster shakes together. Fade in the title
once both stop. Leave four frames to read it before a fixed exit at 60.

```python
import nothing as n
from nothing.timing import beat, parallel, sequence, wait

jump = parallel(beat("rise", 12), beat("shake", 6))
times = sequence(jump, beat("title", 8), wait(4)).at(12, by=60)
start, full = times["title"]  # 24, 32

scene = n.Scene(640, 360, fps=24, background="#391923FF")
exit_group = scene.group()
exit_group.opacity.linear([(60, 1), (68, 0)], fill="freeze")
title = exit_group.group(opacity=0)
title.text("Perfect.", at=(320, 190), anchor="middle", font="Georgia",
           size=84, weight=700, fill="white")
title.opacity.linear([(start, 0), (full, 1)], fill="freeze")
```

Change the shake from 6 to 18 frames and the title runs from 30 to
38. Each beat needs a unique name and a positive duration. A `wait`
can be zero. `beat`, `wait`, `sequence` and `parallel` each return a plan.
Its `duration` includes waits. Calling `.at()` returns a fresh dictionary
of beat names to frame pairs with `.start` and `.end`. The end is the finish key
and the next action can start there. All times are integer scene frames.
Use `wait` to reserve time in a plan and `hold` for stepped interpolation
on a property. The fixed fade belongs to the parent group.

Use `by=` to check the entire plan, including the last wait, before
drawing. Finishing exactly on the deadline works. A late finish raises
`ValueError` with the shortfall. Only the keys you apply reach the
drawing. The experimental module runs entirely in Python. Start with
`examples/twist.py` for a loop, `examples/toast.py` for a two-shot joke
or `examples/postcard.py` for staggered entrances in the source archive.

## Try the experimental recipes

These optional helpers may change independently of the four core names.
For distance along a polyline, see [`vertex_progress`](#reach-a-bend-on-cue-experimental).
The layer and word helpers below write ordinary group and span tracks.
All times here are scene frames.
The caller decides whether a page stays visible through a pause.

```python
import nothing as n
from nothing.recipes import Word, cue, during, pages

words = (Word("a", "Wait", 4, 12), Word("b", " for", 12, 18),
         Word("c", "me!", 24, 34))
first, second = pages(words, break_before=("c",))
scene = n.Scene(640, 360, fps=24, background="#182139FF")
for runs, start, end in [(first, 0, 24), (second, 24, 48)]:
    layer = during(scene, start=start, end=end)
    line = layer.text("", at=(320, 200), font="Arial", size=48,
                      anchor="middle", fill="white")
    for word in runs:
        cue(line, word.text, start=word.start, end=word.end,
            active="#FFCE62FF", idle="white")
caption = scene.freeze()
```

`during` returns a new group visible from `start` up to, excluding, `end`.
Its children keep running on the scene clock. `cue` appends and returns
a span with an active fill over the same interval. Include literal spaces
in the text. Omit `end` to keep either change. The first page stays visible
for six quiet frames after “for” returns to white.

`pages` returns a tuple of pages, each a tuple of the original `Word`
objects. Give each occurrence its own stable ID, even for repeated words.
Place breaks before words after the first, in transcript order.

- For breaks arriving as a finite ordered stream, capture
  `breaks = tuple(incoming)` once **before** the first attempt. Use
  `pages(words, break_before=breaks)` again when the corrected words
  arrive. A list or `UserList` also works.
- The break list is checked before reading the words. An iterator is
  refused unread. Checking membership and order needs the transcript.
  `pages` reads the entire word stream before checking its contents, so
  keep a copy for retries. Both inputs reject sets and mappings.
- Check page membership after a revision. A valid old ID can put a
  word on the wrong page even when the text and times are correct.

### Share a highlight and a fade

The station sign opens at frame 4. One author controls the sign, fade
and highlight. A second author adds a flash to the same word and briefly
hides the sign. Keep the track from each call before sharing the child.

```python
import nothing as n

scene = n.Scene(384, 144, fps=24, background="#102038FF")
sign = scene.group(opacity=0)
opening = sign.opacity.hold([(4, 1), (28, 0)], fill="freeze")
line = sign.text("Last", at=(192, 90), anchor="middle",
                 font="Arial", size=56, weight=700, fill="white")
fade = line.opacity.linear([(4, 0), (8, 1), (26, 1), (30, 0)], fill="freeze")
word = line.span(" train", fill="white")
ink = word.fill.hold([(8, "#FFB741FF"), (18, "white")], fill="freeze")

flash = word.fill.hold([(8, "red"), (16, "red")], overlap=True)
hide = sign.opacity.hold([(19, 0), (22, 0)], overlap=True)
first = scene.freeze()

ink.set_key(frame=8, value="#70F7CFFF")
opening.set_key(frame=4, value=0.8)
flash.set_key(frame=8, value="#FF66B9FF")
hide.set_key(frame=19, value=0.5)
fade.set_key(frame=8, value=0.75)
revision = scene.freeze()
```

The flash wins the tie at 8. Mint shows at 16 and white returns at 18.
The interruption ends at 22, revealing the fade at its current value.
For several planned openings, put all edges on one parent opacity
`hold` and leave the fade on the child.

`word.fill.set_key` works with one ordinary track. After the flash,
it raises `ValueError`. Saving `word.fill` alone cannot select the
original contribution. Adding a third hold at 8 would hide the flash.
If you lost the track, rebuild from the script in the original order
and share the new handles. Older handles still edit the earlier draft.

## Limits

`nothing` builds new drawings and can layer them in a parent drawing.
`nothing.edit.controls` reads declarations from existing files. It cannot
reconstruct an editable scene or sample a pose. The package has no raw
XML interface, built-in font engine, animation evaluator, background
worker or sample cache. `nothing.edit` assembles drawings with checked shot windows.
Direct sequence references and gain tracks keep their NCF meaning.
The reader owns loading, validation and playback of media. The caller
owns file writes. Use a separate application to produce outside footage.
Opening the saved artwork executes no Python.

## Test locally

From `sdk/python/`, run `PYTHONPATH=src python -m unittest discover -s tests`
with Python 3.11 or later. The tests need neither Nothing nor a GPU.

From an unpacked source archive with its wheel installed, use
`python -IB -m unittest discover -s tests`. The separate native examples
need the Nothing CLI, macOS fonts and Metal. Run them with
`NOTHING_BIN=/path/to/nothing python -IB -m unittest discover -s examples -p test_native.py`.
Keep each example beside its artwork modules. The example scripts draw
the artwork and generate their effects locally. Original assets marked
[CC0](https://creativecommons.org/publicdomain/zero/1.0/) in these
modules include the rabbit cels in `_hop_art.py` and the surf in
`_keyhole_sound.py`. The software license covers the code. Fonts are
supplied by the host.
