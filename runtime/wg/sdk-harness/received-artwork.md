# What survives an edit to received artwork?

**M10E · 17 December 2026 · Private libnothing 0.9.9.dev20**
· [Brief](comparison-briefs.md#keep-the-next-edit-possible)
· [Development harness](../../../sdk/python/harness/README.md)
· [Which cut is the script editing?](../rfcs/0017-scripted-edits.md)

**The most useful missing guarantee is knowing which uses will change
when a reviewed edit is accepted.** An unchanged drawing acquired a
second reader between preview and save. The scene writer accepted the
color edit and both trips changed. A valid drawing and a valid timeline
can still give the director the wrong film.

These were local experiments on copies. One coding agent used the installed
guide, public calls and CLI on Route Card. Separate comparisons used the
PIP! studio and the checkout rig tools. Artist edits were simulated.
No live editor session, artist sign-off or release decision follows.

## Keep the cursor on the button

At frame 96 in the [original walkthrough](five-edits.md#relative-positioning),
the saved button moved 80 units left while the cursor stayed over white.
Regeneration gave a purple button under the tip. We reproduced both
pictures, then reduced the scene to its button and pointer. The same
cursor keys approach, pause at 96 and leave after 100. Each saved edit
changes only one attribute through the installed `nothing.editor.Project` writer.

| Relationship saved before handoff | Tip x after moving center 916 → 836 | After widening 210 → 290 at the same center |
| --- | ---: | ---: |
| Two absolute positions | 972 | 972 |
| Child at a local offset | 892 | 892 |
| Sibling following the button pivot with offset art | 892 | 892 |
| Child on the right edge with a 49 unit inset | 892 | 932 |

The tip stays at y = 587 at the click. The
[picture check](../../../sdk/python/harness/received_pictures.py) compares
each result with absolute positions at frames 96, 88, 95, 97, 100,
104 and 96 again. A separate horizontal press to 95.3% scales the
grouped pointer. The pivot follower retains the independent pointer's
full size. Use the first relationship that preserves the intended edit.

```python
# Choose one parent for the same animated pointer.
origin = button.group(at=(56, 11))                       # share the press
origin = box.attached(u=1, v=0.5).group(at=(-49, 11))    # keep the inset

# For a separate overlay, button is a named group and box is its rectangle.
overlay = window.group()
overlay.follow(button)
origin = overlay.group(at=(56, 11))                      # follow the pivot
```

An author has to choose this relationship. Nothing in two matching
positions tells a recipient whether the intended target is the center
or the edge. A saved relationship survives the relevant edit without
running Python again.

## Isolate the return

The [J07](jobs.md#j07-recolor-only-the-return-trip) samples at 30 and
60 are both 22/24 seconds into the same 30 fps route. The return starts
at 52 with an in-point of 14. [Inspection](../../../sdk/python/src/nothing/delivery.py)
identifies that use. The two rows initially have one drawing.

```python
from nothing.delivery import inspect

outbound, back = inspect("examples/route-card").uses("route.nothing")
assert back.path == "V2:route.nothing@52"
assert back.source_time(60) == outbound.source_time(30)
```

A fresh recipient predicted they could select a placement and edit its
paint. They stopped the pending shared edit. Opening a new sibling by
scene ID raised `KeyError` until the index actually referenced it. They
changed one literal row, reopened the film and edited the lower orange
paint. On the withheld revision they predicted that moving the third
vertex to (308, 164) would reach the outbound and thumbnail only. They
changed the return from pink to blue. The first recolor changed just
the arrow at 60. The next two edits changed the outbound geometry at
30 and the arrow at 60 respectively.

The [maintained control](../../../sdk/python/harness/test_received.py)
compares a fresh timeline, replacing all direct uses, and an exact row
change on a copy. Only the row change preserves the received comments
and CRLF while isolating the return. The native test starts
with J07's upper paint change from `#F9DE6680` to `#F5B8FF80`. After
the bend it changes the lower paint, then checks both drawings, the
index, map and separate thumbnail. The thumbnail still follows the bend.

**A second writer matters.** After preview, another writer pointed the
outbound at the new return file too. `Scene.write()` preserved that
new index and recolored both uses. A concurrent change to the scene
itself raised `ConcurrentEditError`. Both outcomes fit the existing
[single-scene contract](../../../sdk/python/README.md). The recovery discarded
the pending edit, reopened the changed project, kept the other writer's
row and made a new sibling for the return. The comparison rejects a
changed input or occupied destination before building a detached delivery.
A manual check followed by a save still allows a race. The maintained
test checks the proposal on detached snapshots. It does not require
the writer to keep accepting that stale edit.

**One row can have two readers.** Repeat the entire 96-frame child
twice. The return row now appears at 52 and 148. Replacing its drawing
changed both returns at 60 and 156. Giving only the second parent use
an alternate index changed 156 alone. Both outbound samples at 30 and
126 stayed gold. The test builds both alternatives explicitly. A
direct-row tool should refuse the shared case until the caller chooses
which parent references to separate.

## Protect the booked spot

The [first PIP! handoff](pip.md#change-the-label-again) rebuilt all 34
files exactly. Pinning the booked bumper to a sibling of Cherry produced
the same 35 files by three routes. We rebuilt the bumper with
`replace_source`, edited the exact row, and proposed a path change
after inspecting that use. Its one direct use made replacement sufficient.

Then a recipient changed the can to **355 ml**, split the original
master at 384, added review cues, quoted paths and comments, and kept
CRLF in the bumper. The old row also appeared in a comment. A fresh
rebuild reproduced placement timing while losing the volume correction
and two cues. The proposal matched the hand edit by changing only the
selected path token and supplying a sibling beside the original.

| Revision | Master result | Booked bumper |
| --- | --- | --- |
| Shrink the disc on the original shared shot | 94 of 96 Cherry frames changed | 84 of 144 changed |
| Protect the bumper first, then repeat | Same master pictures as the shared change | All 144 unchanged |
| On the edited delivery, separate the tail and change its can label to Ruby | Only [384, 432) changed | All 144 unchanged |
| Reopen and shrink the original disc from 127 to 98 | Only [338, 384) changed | All 144 unchanged |

The edited delivery kept ten master cues and three bumper cues.
The tail cue at source 64 projects to master 400. The bumper review at
36 projects to 28. Nine pairs of renders covered master 335–432
inclusive, three later checks, every bumper frame and five repeat seeks
per entry, totaling 2,295 strict frame requests. We checked sound rows
and file bytes only. An invalid drawing failed before delivery created
a destination. Reversing the four edits on copies recovered the received
project bytes. [Session undo](received-edits.md#same-file-different-undo)
is a different promise.

## Direct one blink

We repeated the [overlapping blink](film-toolkit.md#one-blink) on
dev20. Delay the right portrait's middle blink from 28 to 34 while
keeping starts 20 and 54. A delay on the scheduled action changed
30 of 72 pictures against the desired edit. Applying it only inside
[28, 54) replayed six pictures of the first recovery. At 48 fps the
two mismatches covered 62 and 12 frames respectively.

Two actions in two placements, or one play scheduled through six
windows, matched every sample at both rates and survived a deeper
nod. The first route duplicates tracks. The second needs a source
with one play. Keep the [small picture comparison](../../../sdk/python/harness/received_pictures.py)
for whole-action delay versus a separate reply. Neither route lets a
recipient select the middle play of an unchanged shared schedule.

## Repair after another edit

Both damaged scenes passed native validation. We compared a selected
owner plus its earlier accepted drawing with retaining only the evidence
required for the particular repair. See the [original refusals](rig-trial.md#a-receiving-author-tried-the-refusals)
and [portable cases](../../../sdk/python/experiments/rig/test_repair.py).

| Damage | What the selection establishes | What the retained evidence adds |
| --- | --- | --- |
| All twelve shadow targets missing from the folding map | The artist's roster names the empty shadow. The paper and route still form a complete grid by themselves. | The accepted contour and 1,450 bytes of drawing rows restore just the missing targets. Reject a changed contour or different surviving corrections. |
| Generated ticket translation changed from −40 to −39 | The named owner and fold target locate the discrepancy. The registration detects a conflict. | The approved value and a decision to undo this particular change restore x alone. A new −38 requires another review. |

The repaired shadow kept the other artist's route correction and note.
Moving the column from ¼ to ⅓ then changed only the remap. The ticket
kept the lift key moved from 10 to 7. Rebinding after a further redraw
gave (−24, 8). Maximum contact error was zero over 21 frames and 25
independent control pairs after each repair. Each reader, Nothing and
`ncf-preview`, matched its own reference at both grid stops and on the
ticket at 0, 7, 10, 15, 20, 10, 0. Restoring the entire older file
gave the wrong picture in each case.

Stale previews failed even on a proposed no-op. A fresh retry wrote
once and an unchanged repeat kept the file identity. The installed-wheel
case uses the hand-authored pin. The [generated correction check](../../../sdk/python/experiments/rig/test_mesh.py)
uses the private checkout solver. A record cannot decide whether an
artist's change should stand. Keep the [grid](../../../ncf/rfcs/parameter-grids/README.md#when-to-resume)
and [mesh](../rfcs/0015-mesh-point-attachment.md#when-to-resume)
conditions intact.

## Six decisions

| Question | Recommendation for M11 |
| --- | --- |
| Without another tool | Author the relationship up front. For received work inspect the uses, copy beside the original, revise the reference, validate all entries and compare pictures. For repair bring a prior copy or reviewed evidence. |
| Ship | Keep existing attachment and action choices. Investigate a reviewable proposal for one direct use. Withdraw it if a host operation preserves received bytes and rejects stale plans in both films. Defer per-play selection and automatic repair. |
| Owner | Ring 1 supplies [placement time](../ring-1.md#p06) and [revision checks](../ring-1.md#p12). A library can propose a change. The host owns acceptance, conflicts and undo. The production identifies the intended rig parts and approves any restoration. |
| Name | Distinguish “edit the drawing”, “make this use independent”, “delay this action” and “move this play”. The recipient expected placement isolation. A source replacement promises all direct uses. |
| Use | Show the selected parent and row, affected uses, copied file, retained dependencies and exact diff. Reopen on conflict. Keep a no-op cheap and subject to the same revision check. |
| Neighbors | Preserve `replace_source`, `delay` and the scene writer. Test the need for revision-bound reference locations and an affected-use check before designing a new editor surface. No new format or companion schema follows. |

## Repeating the checks

Run the [development harness](../../../sdk/python/harness/README.md).
The portable suite ran on CPython 3.11–3.15. Native comparisons used
Apple silicon. Keep the full productions, alternate builds
and review pictures outside the project.

Two picture differences deserve separate attention when comparing
render paths. On the 210-unit rounded button, attachment and absolute
position produced the same cursor bounds with up to one channel level
of difference at the button edge. The maintained geometry check uses
square corners and exact pictures. Route Card's original standalone
thumbnail at 22 and timeline at 30 differed at 280 pixels even before
revision. The test checks each entry against itself through the edits.
The [M10F follow-up](authoring-playback.md#two-picture-differences-from-m10e)
isolates coverage rounding and the difference between blending within a
drawing and between timeline tracks.
