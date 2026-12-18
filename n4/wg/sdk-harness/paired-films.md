# Station and Lucky Cats in TypeScript and Python

**17 December 2026 · Private spike · libnothing 0.9.9.dev19**
· [Paired scripts](paired-authoring.md) · [Acceptance cases](behavioral-parity.md#station-and-lucky-cats)
· [Bird and slide trial](paired-spike.md)

**Keep a handle to what the director can change.** Two tracks can
share a property, frame and starting value. Two placements can share
a drawing, a pose and even a whole camera move. Both writers could
still revise one use and reproduce the earlier take. This supports
the [language-native baseline](authoring-core.md#decision-and-reversal)
for these edits. The cost of maintaining a shared Rust builder and
two bindings remains unmeasured.

## Shorten the trip and leave 07 behind

TypeScript authored the full [Station drawing](../../../sdk/python/experiments/station/station.py#L40)
including timed title spans, captions, zoom, train and ticket. Python
rebuilt it with the installed wheel. Each author kept the track returned
by `train.x.linear`. The first capture stayed available throughout.

| Case | Wrong turn | Accepted revision and observed result |
| --- | --- | --- |
| S1 · Shorter trip | Frame 95 had no key. Four seconds picked the right instant in the wrong unit. Both writers pointed to frame 96 and preserved the draft. | Change 400 to 300 on that track. At frame 96 the train and ticket both moved from screen x 1080 to 970. Restoring 400 recovered every byte. |
| S2 · Leave the ticket | A screen-fixed label would lose the zoom. | Draw both parts of 07 under the map at local x 200. From frames 24 to 96 the ticket moved 840 → 860 while the train moved 240 → 970. The title and captions stayed put. |
| S3 · Same address twice | On one x property, a hold and a linear track both ended at frame 6 with value 2. Both writers refused an ambiguous property edit. | Edit the returned handles in turn. The values went (2, 2) → (3, 2) → (3, 4). The explicit repeat of one stayed on the hold. The linear track still omitted it. |

A second test used a key at 1/2s. The retained handle accepted 2/4s,
refused frame 12 at 24 fps and refused a time 10⁻³⁰ seconds later.
This separates equality of exact times from equality of authored addresses.

## Direct one wave

The TypeScript consumer received eight individual drawings from
[Lucky Cats](../../../sdk/python/examples/lucky.py). Python regenerated
the six cats, shop and foreground rail. TypeScript built the composition
without a prior `main.nothing`, then supplied the timeline, markers
and thumbnail. Both writers placed each of fifteen cats three times.
The windows were [0, 40), [40, 96) and [96, 168), with source in-points
of 0s, 5/3s and 4s. The shop and rail brought the layer count to 47.

**C1 · Check the owner before checking the picture.** In each language
we made two temporary changes separately on each of the 45 placements.

1. Set that copy's wave delay to 37 frames. Restore its previous delay.
2. Set its horizontal camera key at frame 39 to −1234.5. Restore it.

The checks compared every placement, including those outside the current
viewing window. Each change reached only its intended target. All 90
restores per language reproduced the whole file map. Another composition
using the same cat sources stayed unchanged. Clearing a returned file map
and overwriting returned JS buffers left the draft and prior capture intact.

**The creative edit used only fifteen handles.** Zeroing the middle
delays removed fourteen assignments. The first cat was already on time.
Blinks, twitches, transform keys, paint order, in-points, source bytes
and project metadata survived. On another take we deliberately added
one frame of delay to the opening and three to the finale. Both survived
the same revision. Clearing every placement would otherwise have produced
the right picture by accident.

To challenge the checks we broke four disposable copies of the JS build.
The tests caught a second track aliasing the first, swapped placement
handles, swapped identical camera tracks and clearing all three windows.

## Evidence and limits

- **Delivered files.** Six projects and two track probes produced 41 files
  per language. All 28 Python files from the five earlier
  [control projects](ergonomics.md) matched their original hashes.
  Across languages 38 files matched byte for byte. The three cat
  `main.nothing` files differed only by a trailing `.0` on 128 integer
  camera key values each. No tolerance, reordering or whitespace removal
  was needed.
- **Native checks.** N4 checked all 16 deliveries and inspected the 12
  project copies with input checking enabled. The guarded take and
  overlapping track probes were checked structurally.
- **Pictures.** The extended run made 1,136 strict frame requests.
  All **568 pairs** matched as PNGs and decoded RGBA, including cold
  and repeated seeks. We checked all 144 frames of each Station take.
  For each ordinary cat take we checked all 56 middle frames and seven
  outside that window. Switching from ripple to unison changed precisely
  frames 41 through 91 in both languages. The sampled opening and finale
  matched across revisions.
- **Known shots.** Both writers rejected an unknown `wink` and settled the
  order of 20f followed by 1/2s locally. A 48 fps source passed, 40 gave
  equality and 24 reversed the order. This covers the known-shot side
  of [B4 and B5](behavioral-parity.md#the-two-birds). A duplicate name
  on a different shot, mismatched rate and overlong source window all
  failed without registering a new layer.
- **Clean install.** An unpacked kit reproduced the earlier nine bird
  and slide files and the new 41 files per language. Twelve plain JS
  tests and a consumer of the compiled declarations with thirteen
  expected errors passed. The private kit uses Node 24.14.0, TypeScript
  7.0.2, saxes 6.0.0, Python 3.13.11 and the dev19 wheel. The N4 debug
  CLI ran on an Apple M4 Pro with Metal and Arial. Pillow 13.0.0
  measured the decoded pictures.

The JS shot accepts supplied drawing bytes. Python uses a frozen
`Drawing`. This compares directing known artwork after capture. Building
the cat rigs in JS, loading an arbitrary saved document as a draft,
browser support and the [M8 handoff](milestones.md#next-decisions)
remain outside these results. The [later B6 trial](authoring-review.md#one-name-two-controls)
exercised a keyed override and release.
