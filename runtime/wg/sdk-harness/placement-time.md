# Which pictures does the edit keep?

**M12B · 18 December 2026 · Internal API decision against private dev21**
· [Milestones](milestones.md) · [Station](editorial-timing.md)
· [Live handles](authoring-handles.md) · [Six decisions](#six-decisions)

**Give each edit one promise.** Crop keeps the retained source samples
at their parent times. Move keeps the source selection. Slip keeps the
parent interval. Replace the window when specifying both anew. All
four change one existing use. Keep its source, owner and other edits.

**[M13B results](#m13b-results) · Private dev25.** The four edits are
available on each [timed use](#which-checks-belong-to-each-owner).
The [dev21 comparison](#station-on-dev21) records why `trim` cannot
mean the same thing on both receivers. File and reader rules are unchanged.

| Disposition | Scope |
| --- | --- |
| Keep | Exact clocks, half-open windows, one live handle per use, owner-specific checks and detached captures. |
| Redesign | Teach `crop`, `move`, `slip` and `replace_window` for rows and scene sequences. Preserve old row trims. Stop ambiguous sequence trims with [migration guidance](#m13-migration-and-checks). |
| Trial | Keep the four calls on checked shots and timed mattes after the [borrowed handle comparison](#m13b-results). |
| Keep local | Select followers, reissue chapters and protect the landing in the film. The editor owns received changes and undo. |

## Station on dev21

Start with the [Station head trim](editorial-timing.md#predict-the-head-trim).
The train plays on parent frames [0,24) from source frame 12 at 24 fps.
Remove the first six frames. Keep the other pictures where they are.

A fresh coding agent predicted `trim(start=6)` on all three handles
before reading the installed guide and signatures. They expected a
replacement row or a chainable handle. The successful edits returned
`None`. The earlier Station author also first expected a crop.

| First attempt | Parent interval | At 6 | At 23 | At 24 | Last included | First excluded |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| Original | [0,24) | 18 | 35 | — | 23 → 35 | 24 |
| Timeline `row.trim(start=6)` | [6,24) | 18 | 35 | — | 23 → 35 | 24 |
| Scene `layer.trim(start=6)` | [6,30) | 12 | 29 | 30 | 29 → 35 | 30 |
| Composition `use.trim(start=6)` | No method. Original remains | 18 | 35 | — | 23 → 35 | 24 |

Here are the working **dev21** routes. Each starts with the same
selection. The example only asks about time and does no file I/O.

```python
from nothing import Scene
from nothing.animation import seconds
from nothing.edit import Composition, Shot
from nothing.timeline import Timeline

source = Scene(320, 180, fps=24)
car = source.rect(at=(20, 100), width=36, height=24, fill="red")
car.x.linear([(0, 20), (47, 302)])
train = Shot("train", source.freeze(), frames=48)

film = Timeline(320, 180, fps=24)
row = film.place("train.nothing", start=0, duration=24, source_start=12)
page = Scene(320, 180, fps=24)
layer = page.sequence("train.nothing", start=0, duration=24, source_start=seconds(1, 2))
cut = Composition(320, 180, fps=24)
old_use = cut.place(train, start=0, duration=24, source_start=12)

row.trim(start=6)
layer.trim(start=6, duration=18, source_start=layer.source_time(6))

new_cut = Composition(320, 180, fps=24)
use = new_cut.place(train, start=6, duration=18, source_start=18)
assert row.source_time(6) == layer.source_time(6) == use.source_time(6) == seconds(3, 4)
assert old_use.source_time(0) == seconds(1, 2)
```

The author also expected `slip(6)` to advance the head by six frames.
That positional call failed safely. On the original, `slip(source_start=6)`
made parent 6 show 12. To show 24 there, set `source_start=18`.

### The return trip

Only after the crop, add another use on [32,40) from source 0. Protect
that return, a row marker at source 26 and an opacity key of 0.5 at
parent 14 on each drawing parent. Request the following changes one
at a time. Entries are frame equivalents. An em dash means outside.

| State | Parent | Source | At 6 | First | Last | First excluded | Parent showing source 26 |
| --- | --- | --- | ---: | --- | --- | ---: | ---: |
| Returned crop | [6,24) | [18,36) | 18 | 6 → 18 | 23 → 35 | 24 | 14 |
| Move | [9,27) | [18,36) | — | 9 → 18 | 26 → 35 | 27 | 17 |
| Slip | [9,27) | [24,42) | — | 9 → 24 | 26 → 41 | 27 | 11 |
| Reject a request for [24,50) of a 48-frame take | [9,27) | [24,42) | — | 9 → 24 | 26 → 41 | 27 | 11 |
| Replace | [2,28) | [6,32) | 10 | 2 → 6 | 27 → 31 | 28 | 22 |
| Move again | [3,29) | [6,32) | 9 | 3 → 6 | 28 → 31 | 29 | 23 |

**Only the checked shot knew the declared limit.** A path row and a
referenced sequence both serialized the rejected request in isolated
drafts and mapped 27 to 49. The author guarded the supplied limit before
changing the working edit. A row's refusal to widen by trimming
had a different cause. It would also refuse the valid wider window.

| Dev21 route after the crop | Parent rebuilds | What the author had to carry |
| --- | ---: | --- |
| Timeline | 1 | Move and slip worked. A crop can only shorten. Rebuild for the longer selection, replay the marker and reacquire both handles. |
| Scene | 0 | Supply `start` alone for a move, `source_start` alone for a slip and all three fields for the replacement through `trim`. |
| Composition | 4 | Place both uses again on every accepted change. Replay the opacity track, reacquire both handles and keep the new parent. A track from an older draft still edits that draft. |

The author checked both uses at every parent frame 0–48 against direct
construction, earlier captures and superseded drafts. The
[maintained case](../../../sdk/python/harness/test_windows.py) keeps the
revision, distinct refusals, protected return and next move. The
[original head comparison](../../../sdk/python/experiments/station_recut/test_cut.py)
keeps the easy case. The counts cover the revisions after the crop. Rebuilding
from a known shot list remains a good way to author the whole film.

## One use at a time

**Dev25** calls on the original cut. Use `row` for the timeline
or `use` for a checked shot. For a scene sequence the source is always
in seconds, even if the source and parent happen to share a rate.

```python
row.crop(start=6)
row.move(start=9)
row.slip(source_start=24)
row.replace_window(start=2, duration=26, source_start=6)

layer.crop(start=6)
layer.move(start=9)
layer.slip(source_start=seconds(1))
layer.replace_window(start=2, duration=26, source_start=seconds(1, 4))
```

Let `[a,b)` be the authored parent interval and `h` its source in-point.
Resolve all arithmetic exactly in seconds on the owning clock. Within
that interval `source_time(t)` gives `h + (t − a)`. Outside it raises
`ValueError`. The [dissolve rule](#both-sides-of-a-cut) extends the
sampling interval for checked placements.

| Call on one live use | New parent | New source head | Refuse |
| --- | --- | --- | --- |
| `crop(start=x, end=y)` | [x,y) | h + (x − a) | Empty, inverted or outside the current interval. Supply at least one edge. An omitted edge stays fixed. |
| `move(start=x)` | [x,x + (b − a)) | h | Invalid destination. Keep the old duration including its unit. |
| `slip(source_start=k)` | [a,b) | k | Delta or positional interpretation. Keep both parent fields. |
| `replace_window(start=x, duration=d, source_start=k)` | [x,x + d) | k | Any omitted field or invalid final selection. Can grow, shrink or relocate. |

Use keyword arguments and absolute coordinates. Validate the whole
candidate against its owner before one write. Return `None`. Retain
the placement object, source identity, track or paint order, handles
to its keys and inline children, mask, effects and performance inputs.
Prior captures and other uses stay intact. Source markers can become
hidden. Parent keys remain at their original addresses even if they
now fall outside the window. A move can therefore change which part
of a parent fade the audience sees.

Reject wrong units, booleans or missing arguments with `TypeError`.
For invalid ranges, collisions, insufficient frames or an attached
dissolve use `ValueError`. Identify the receiver, offending field or
interval and the conflict or repair. Preserve bytes **and** the ability
to retry using the same handles. A later failure cannot roll back a
previous successful call. Keep [M12A recovery](authoring-handles.md#when-a-refusal-protects-the-next-edit).

### Which checks belong to each owner?

| Receiver | Inputs and authority |
| --- | --- |
| [Timeline row](../../../sdk/python/src/nothing/timeline.py) | Integer timeline frames for all three fields, including a sound row. Check both ends for overflow and exclude the edited row itself when checking the track. Touching is legal. Overlap on the same track fails even when disabled. Other tracks may overlap. Keep track switches, source cues and unrelated ruler times. |
| [Scene sequence](../../../sdk/python/src/nothing/_sequences.py) | Inline or referenced, including a nested use. Parent start and duration each accept frames or exact `seconds`. Source head requires `seconds`. Preserve paint order through overlaps. A path supplies no intrinsic bound. Inline keys also supply no declared last frame. |
| [Composition placement](../../../sdk/python/src/nothing/edit.py) | Integer frames at the matching shot rate. Check parent end and `source_start + duration <= shot.frames`. Overlap is legal in paint order. Include shots inside isolated groups and a timed `matte(...).mask`. A path mask and the group itself have no such window. |

Keep [P06](../ring-1.md#p06) in the existing writers. Reuse their
insertion checks without inserting or reordering a layer. Keep
nonnegative coordinates and positive durations. A successful map says
nothing about opacity, mute, a missing movie or audio sample alignment.
At start `2**32 - 1` for one frame, the row and checked placement refuse
the end. Dev21 can freeze a scene sequence there. Nothing refuses the
standalone duration. One frame earlier all three admit the window.
Preserve the distinction between a field, a document and a playable
entry. Use [native checks](authoring-playback.md) on the actual cut.

### The half frame

At 24 fps, begin an inline lamp at 1/48 s for 24 frames, source zero.
Crop to frame 6. Its original end is 49/48 s. Its new head is 11/48 s
and its width is 37/48 s, or **18½ frames**. Rounding up to 19 frames
looks identical at every 24 fps sample. Nest the scene at 48 fps.

| Width | Frame 11 | 12 | 48 | 49 | 50 | Seek back to 12 |
| --- | --- | --- | --- | --- | --- | --- |
| 37/48 s | Off | On | On | Off | Off | On |
| 19 frames | Off | On | On | **On** | Off | On |

The [same comparison](../../../sdk/python/harness/test_windows.py) passed
in strict Nothing and standalone NCF preview. At 24000/1001 fps another crop
from 1/10 s for 21 frames to frame 6 needed exactly 1161/1600 s. Rounding
to 18 frames passed all 18 retained frame checks and failed at the
excluded end, 7807/8000 s.

Follow the [NCF unit rule](../../../ncf/spec/sequences.md#sequence).
Derive a crop from stored bounds. Never sample the excluded end or
round a span to count visible pictures. Leave unchanged fields in their
authored units. Use the supplied unit for a changed start. For a newly
derived duration retain its old unit when exact, otherwise write exact
seconds. A crop to the same instants leaves the units alone. An explicit
replacement can reauthor them. In a separate rate edit, cropping 24f
and 1s to 18f and 3/4s yielded identical pictures at 24 fps. Changing
the authored scene rate to 30 made frames 24–28 differ.

### Both sides of a cut

Keep `source_time` on the effective selection. In an isolated stack a
middle shot declared for 36 frames occupies [12,24) from source 6.
Two eight-frame dissolves extend it to [8,28) from source 2. Source
heads 3 and 21 on the authored selection each leave one side a frame
short. Head 20 fits. Removing just the left dissolve restores the
start but still exposes frame 27.

Dev25 refuses **all four timing edits** while either side borrows
frames. Name the side and direct the author to the owning stack's
`dissolve(..., frames=0)`. Recheck adjacency, spare frames, coverage
and effect restrictions when restoring each dissolve. If the cuts and
both ramps must change together, build a separate candidate. Never
discard a transition to make an edit succeed. Keep the
[existing checks](../../../sdk/python/tests/test_edit.py) on the timed
matte, neighbours and placement effects.

## What stays with the film

**Station.** The full [five-shot recut](editorial-timing.md#preserve-the-arrival)
still needs the shot list. Shorten Sign from 60 to 48 frames, move Window
and Harbor to 258 and 372, follow Window with the caption at 270 and
leave the air vent and review cue at 300. The straight crop still misses
the target by 12.5 px. Recomputing the train's five keys from the master
keeps the landing on 249–257. Repeat from the master for 44 frames.
Picture ends at 492 on the 48-frame cut. The sound bed takes the
project to 504. None of these edit verbs chooses followers, stretches
motion, protects a hold or promises a ripple.

Issue draft chapters last. A move leaves an issued Window marker at
270. Regenerate from the list to issue 258. A full-length excerpt can
lose a ruler cue beyond the project end. A failed last move on V2 also
leaves earlier edits on the candidate. Keep the approved draft separate.
Use the [received marker route](foundation.md#what-is-complete) for
someone else's edit, with the expected revision and separate undo.

**Lucky Cats.** Advance only Miso's middle wave by six frames in the
[45 placements](../../../sdk/python/examples/lucky.py). Compare setting
`cat.delay("wave", frames=10)` instead of 16 with slipping the [40,96)
placement from head 40 to 46. Both change one sequence in `main.nothing`
and preserve all eight sibling files. Both advance the wave. Only
the slip also advances the blink and twitch from 82 to 76.

| Strict Nothing sample | 39 | 40 | 51 | 82 | 95 | 96 |
| --- | --- | --- | --- | --- | --- | --- |
| Wave delay compared with original | Same | Same | Changed | Same | Same | Same |
| Whole source slipped | Same | Changed | Changed | Changed | Changed | Same |

Rebuilding the composition from the recipe reproduced the original
exactly. Trying head 113 exceeded the declared 168 frames. Retry at
46 worked but recreated all 45 cat handles. The wave edit and restore
worked on the original handle and restored all nine files byte for
byte. Keep [performance direction](paired-films.md) separate from
time selection. A new placement API would have been the wrong tool
for the requested wave.

## Six decisions

| Contract | Without it | Ship internally | Owner | Name | Use and repair | Neighbours and reversal |
| --- | --- | --- | --- | --- | --- | --- |
| Trim | Read the old head before editing, carry the end and subtract exactly. A borrowed sequence hides its authored duration. | Preserve retained samples on all three. | Placement writer, P06. | Prefer `crop(start=…, end=…)`. A time edge distinguishes it from spatial framing. | Give just the changed edge. Refuse extension and offer full replacement. | A two-edge `trim` could avoid the old start-only call but forces callers to know the untouched edge. Revisit if authors consistently expect spatial cropping. |
| Move | Replay the original duration and head, including their units. | Keep the row verb and name the existing scene behavior. | Owner of the parent interval. | `move(start=…)` is absolute. | Move to 9, fix a collision and retry. Parent effects stay booked. | No delta or follower flag. Revisit if production needs an explicit group operation after the shot-list alternative fails. |
| Slip | Rebuild one use with another head. An action delay changes only a gesture. | Keep the row verb and give the scene the same intent. | Owner of the source mapping. | `slip(source_start=…)`. Positional 6 was read as a delta. | Set 24 or `seconds(1)`. Preserve the return and parent fade. | Keep action delay, source replacement and retime distinct. Reconsider a relative spelling only with another measured mistake. |
| Complete window | Rebuild the parent, replay annotations and discard existing handles. A row cannot grow by any ordering of the three smaller edits. | Add one checked edit to a row and replace the overloaded scene patch. Trial on checked placements first. | Owner of one live use. | `replace_window` specifies the subject. The author guessed `replace`, which could change the source. | Supply all three fields and validate once. Retry after overrun without a partial move. | Keep `Timeline.replace_source` for all direct uses of a path on a new timeline. Withdraw a new setter if a supported route preserves these live handles and annotations. |
| Checked shot edits | A function can rebuild the stack with known inputs. A borrowed handle lacks them. | Trial complete replacement, then the three intent calls on the same borrowed use. | `nothing.edit` enforces declared capacity, stack order and both transition sides. | Use the same verbs and frame units as the row. | Include a timed matte and an attempt with one dissolve left. Remove it explicitly and retry. | Keep the smaller surface if a documented single-edit route passes the borrowed case. Reopen paired editing if reconstruction loses required work. |

The producer reviewer challenged adding four methods to every checked
shot. The author tested the smaller proposal on paper. With only the
borrowed placement, a move needs the old duration and head. A slip
needs the old start and duration. `source_time` exposes effective time,
so an ordinary [8,28) use can answer exactly like the dissolved middle
shot. Searching for active frames cannot recover authored bounds or
units. Compare three read-only fields plus complete replacement with
the three intent calls in M13. Prefer the calls for these jobs. Defer
a public window type, a generic patch and more inspection until a
separate reading task needs them.

An awkward edit order alone does not justify replacement. A trial
move collided and a slip overflowed, yet shortening first allowed
both. **Lengthening a retained row** is the deciding case. No new
[Ring 1 primitive](../ring-1.md#p06), shared Rust implementation,
editor session, speed control or multi-operation transaction follows.

## M13 migration and checks

Keep dev21 as the comparison. Never silently turn yesterday's move
into today's crop. Introduce the proposed spelling with the producer
tests before migrating the callers. Keep `row.trim` working as a
compatibility spelling with its existing defaults. Teach only
`crop` across owners. Retire `sequence.trim` with a migration error
before mutation, including through inline handles. A warning followed
by a changed picture is unsafe.

| Dev21 call | Dev25 call preserving the result |
| --- | --- |
| `row.trim(start=6)` or `row.trim(end=24)` | `row.crop(start=6)` or `row.crop(end=24)`. Keep the optional other edge. |
| `layer.trim(start=6)` | `layer.move(start=6)`. Only use `crop` if the original edit was a mistake. |
| `layer.trim(source_start=seconds(1))` | `layer.slip(source_start=seconds(1))` |
| `layer.trim(start=6, duration=18, source_start=seconds(3, 4))` | Pass the same fields to `layer.replace_window`. Use `crop` only when the old end and retained samples establish that intent. |
| `layer.trim(start=seconds(7), duration=9)` | `layer.replace_window(start=seconds(7), duration=9, source_start=old_head)`. Retain `old_head` on creation or read `layer.source_time(old_start)` before mutation. |

**Deliberate cost.** Other partial patches require the creator to
keep omitted inputs. A blind duration-only change on a borrowed layer
loses its one-call route. Do not default its head to zero or sample
the new start. Reopen the read-only field alternative if a real
library must do this without the recipe.

Before adding the M12B harness, a Python syntax scan under `../../../sdk/python/`
found seven row calls and ten sequence calls to `trim`. The latter
include four source-only calls, one start-only, two changing start
and duration and three supplying all fields. Two were refusal tests.
Include the new [revision case](../../../sdk/python/harness/test_windows.py),
[printed guide](../../../sdk/python/src/nothing/_example.py),
[installed README](../../../sdk/python/README.md), [Lift](../../../sdk/python/examples/lift.py)
and [example guide](../../../sdk/python/examples/README.md) in migration.
The scan misses outside and dynamic callers.

1. Keep the original, first rejected edit, retry and next move. Check
   captures, retained track edits, sibling identity, marker position
   and unchanged source bytes. Compare with direct construction. Keep
   the old `trim` outcomes as dev21 evidence and change the scene test
   to expect migration guidance and an explicit move on the new build.
2. Check an occupied disabled track, touching rows, allowed paint
   overlap, both overflow ends, the exact last available shot frame
   and one beyond. Include a locked middle placement, independent
   timed mask and a retained gain handle after refusal.
3. Replace the manual crop in the [half-frame comparison](#the-half-frame)
   with the new call. Keep the rounded control independent. Test an
   end-only crop, both edges, mixed units, a rate edit and a second
   crop. Check the declared fields and the first excluded instant.
4. Keep the editor import and existing saved files. Re-run the
   [paired cases](authoring-review.md) on shared behavior. Roll back
   using the pinned dev21 environment and original calls. Preserve
   dev20 separately for the [artist handoff](artist-handoff.md#artist-session).

## Verification

On installed `0.9.9.dev21` the [development harness](../../../sdk/python/harness/README.md)
passed 30 portable cases and the package passed 247 tests on each
CPython 3.11–3.15. The combined CPython 3.13 run passed 57 Python cases
including strict Metal pictures and standalone preview, plus two Rust
tests. All nine [Station checks](../../../sdk/python/experiments/station_recut/README.md#reproduce-the-comparison),
three editor controls and the six-project comparison passed.

For the larger picture control, place the original 60-frame Sign through
each receiver and retain the return from 32 to 40. Use the five valid
states in the return trip plus the original, without the marker or fade.
Compare every frame 0–39, then 24, 6, 27, 0, 32, 14 and 6 against the
standalone source on a timeline and a common empty picture for gaps.
All 846 strict Nothing samples matched on Apple silicon. The first 42 source
frames were distinct. Larger drafts, captures and comparison scripts
stay local. These results test dev21 routes and the requested outcomes.

## M13B results

**18 December 2026 · Python `0.9.9.dev25` and JavaScript `0.9.9-dev.25`.**
Replayed [Station](../../../sdk/python/experiments/station_recut/README.md)
on dev24 first. The six projects matched dev21 byte for byte. At 24 fps
the same `trim(start=6)` kept source frame 18 on a row and moved source
frame 12 to frame 6 on a scene sequence. The checked shot had no timing
edit. On dev25 `crop(start=6)` kept frame 18 in all three. The row keeps
its old spelling and defaults. A sequence now refuses the old patch with
[the migration choices](#m13-migration-and-checks) before changing anything.

**Why four calls on a checked shot?** Tried complete replacement on
content in a matte stack and on the timed matte itself. Give the helper
either [0,24) from source 12 or [4,20) from source 3. Crop to frame 6,
move to 9 and slip to source 24. With the creator's timing records
the helper computed the replacements. A helper receiving only the
placement had no documented way to read the authored bounds. The three
smaller edits needed only that handle. They matched direct construction
in all four trials, including the different final widths of 18 and 14.
Keep them alongside replacement. A wider selection still needs all
three inputs. No new window object or file fields.

**Where the checks live.** [Python](../../../sdk/python/README.md#edit-one-placement)
uses frame edits on rows, shots and timed matte sources. Linked and inline
sequences keep exact source seconds. [JavaScript](../../../sdk/js/README.md#revise-one-use-of-a-source)
adds `sourceStart` on links, `sourceTime(at)` and the same edits, including
`replaceWindow`, on links and checked placements. Passing two options
objects fails before applying either. The JS authoring subset has no
timeline, inline sequence, matte or dissolve. A Python placement locked
on both sides names both dissolves, even for a crop into the borrowed
frames. Remove them on the owning stack and retry.

The [return trip](../../../sdk/python/harness/test_windows.py) keeps both
handles on every parent, compares each revision with direct construction
and revises a saved fade after recovery. The [paired checks](../../../sdk/parity/README.md)
compare both writers against the expected timing attributes. Keep the
rounded control separate. The half-frame crop must still be off at
frame 49 in a 48 fps parent.

**Production checks.** All six dev25 Station projects matched the dev24
files, as did Lift's early take and the printed starter's saved project.
Nine Station tests and three headless editor checks passed. The four
sound cuts rendered on Metal. Cropping alone left the disc 12.5 pixels
short. Both revised animations held the landing on frames 249–257.
The 504-frame export matched the picture digest and the independent
audio alignment check. All 846 Sign requests above matched again
without rebuilding the owners. A [Lucky Cats](#what-stays-with-the-film)
slip on the retained Miso handle matched a fresh assembly, altered
the blink at 82 and reversed cleanly. The action edit left that frame
untouched. Repeating the fractional crop at 24000/1001 kept the
exclusive end at `7807/8000s`. Nothing still rejects the overlong standalone
sequence at the top of its frame grid.

**Installed packages.** On each CPython 3.11–3.15, 264 package tests,
38 portable checks and four paired cases passed. The npm package passed
25 tests and strict TypeScript. On 3.13 the combined harness passed 75
Python cases including portable checks, plus two Rust tests. All 73
parity and 88 example checks passed. The [18 cases](authoring-review.md)
and separate precision regression passed on Metal. Each writer matched
its 61 prior input files. Retain the small cases in Git and keep the
production renders local.

The [review index](../../../sdk/python/harness/surface.md) covers 35
exports and 62 types with public members. Strict mypy passed on the
[installed caller](../../../sdk/python/harness/test_route.py) and on
the four timing modules with imports checked silently. Following all
imports still reports four pre-existing issues in `_skin.py`, `paint.py`
and `_controls.py`, down from nine errors on the same check against dev24.

| Private artifact | SHA-256 |
| --- | --- |
| Python wheel | `9d7cf1463a81e97218137713c13d8a5b864c3fdf91976acefd78532826e4c693` |
| Python source archive | `ea8ec10e9328bd75baa89e0c9d2f7acb61ec2dcb022b44b2ff5d17b5109ce0de` |
| Staged JS authoring package | `5e1099b01f02a386fa18fbe9021c0a7bde51647f7a6c7006f28b0f7d633bd18c` |

**Rollback.** The earlier Station and window tests ran with their original
packages. To reproduce the last sequence patch behavior, use the saved
[dev24 build](authoring-handles.md#m13a-results) and its matching callers,
separate from the [dev21 control](api-review.md#comparison-and-rollback).
Check current edits with the [Station recut](../../../sdk/python/experiments/station_recut/test_cut.py)
and [window tests](../../../sdk/python/harness/test_windows.py).
Leave the dev20 artist kit alone. Independent artist review remains pending.
