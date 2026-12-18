# Reach a mark on cue

**M7D · Internal trial · 17 December 2026 · `0.9.9.dev18`**
· [Installed example](../../../sdk/python/README.md#reach-a-bend-on-cue-experimental)
· [By Air](../../../sdk/python/examples/README.md#fly-a-paper-plane)
· [Ledger](domain-ledger.md#d49) · [Milestones](milestones.md)

**Keep event timing with the director. Trial one distance calculation.**
A plane can follow the end of a painted line perfectly and still reach a
corner too late. Trim and the traveller agree on the fraction of the line
covered. The author decides which corner matters and when to get there.

## Move one landing

The first acceptance test used the 4,080-frame [Stellar Parallax edit](project-time.md).
A fresh author received the [dev17 project](delivery.md), the installed
guide and two changes. Move only the fourth ruler landing seven frames
later. Reduce Vega's illustrated drift and hit each measured position.

| Cue in the film | First cut | Revision |
| --- | ---: | ---: |
| First three landings | 1743, 1757, 1771 | Unchanged |
| Both eyes begin to turn | 1783 | 1790 |
| Bracket lands, spark reaches full opacity and the number rises | 1785 | 1792 |
| Last landing | 1799 | 1799 |
| Answer fades in | 1803–1816 | 1803–1816 |

The [first retake](stellar-parallax.md#the-retake) had already moved
the flight, spark and gaze onto a common list of absolute film frames.
That prior refactor matters. This time the new direction needed a single
number. Each arrival rests for two frames. The last flight therefore
shrinks from 12 to five frames. The eyes anticipate landing by two
frames, using the ruler placement's source clock. A request at 1794
would leave only five frames between landings. The film rejected it,
also rejected 1776, then rebuilt the approved edit in a fresh folder.

Compare the two ways of writing the direction.

```python
landings = (1743, 1757, 1771, fourth, 1799)

from nothing.timing import beat, sequence
flights = sequence(
    beat("two", 14), beat("three", 14),
    beat("four", fourth - 1771), beat("five", 1799 - fourth),
).at(1743, by=1799)
```

Both produce the same arrivals. Increasing only the fourth interval
pushes the ending to 1806. The plan catches the seven-frame overrun,
but an author still has to shorten the following interval. Use absolute
times for this count. In By Air a longer glide should move the seal and
its sparks. A sequence already gives that behavior.

## Put the light on the trace

The first assumption to fail was that changing the drift parameter
would suffice. The existing telescope keyed every second observation.
On the revised trace, 96 of 102 intermediate vertices were missed,
by at most 0.08135 local units along the line. This is a precision
requirement. The small discrepancy alone establishes no visible defect.

The author switched to every observation and found another dependency.
A pin time read from every 34th key would move the three annual marks
from 62, 130 and 198 to 62, 96 and 130. Instead derive the pin times
from the 68-frame year. The independent Python solution took four line
replacements across the two drawings' authors, including the new cues.

```python
# Ordinary Python, with travel guaranteed by this particular film.
from itertools import pairwise
from math import dist

lengths = [0.0]
for a, b in pairwise(trace):
    lengths.append(lengths[-1] + dist(a, b))
keys = [(first + i, d / lengths[-1]) for i, d in enumerate(lengths)]
```

```python
# The same 205 observations using the experimental recipe.
from nothing.recipes import vertex_progress

keys = list(enumerate(vertex_progress(trace), start=first))
trail.end.linear([(0, 0)] + keys, fill="freeze")
comet.along.linear(keys, fill="freeze")
```

The [recipe](../../../sdk/python/src/nothing/recipes.py) returns one fraction
per supplied vertex of an open polyline. Adjacent duplicates keep the same
value and can carry different times. Nonadjacent visits accumulate all
intervening travel. Invalid coordinates and zero total travel fail before
a property is changed. These are local distances on a supplied snapshot.
Recompute after a geometry edit. The writer stores ordinary
[trim keys](../../../ncf/spec/contour-trim.md#directed-contour-and-distance)
and attachment keys. Neither time nor the new geometry is inferred
from a later user edit to one of those tracks.

The old drift was 164 scene units per year. The new drift is 88. Replaying
the old fractions on the revised line misses by up to 22.941 units along
it. Uniform elapsed fractions miss by up to 29.471. The new saved keys
agree with independently summed lengths to within 6 × 10⁻¹³ units.
This checks authored numbers. Rendering has its own precision.

The telescope enters at film frame 2352. Its observations run from
2414 through 2618. The later morph to the annual ellipse finishes at
2719, after the entire line has been revealed. The final ellipse stayed
unchanged. Dynamic measurement during a morph remains outside the trial.

## Visit the star twice

In [By Air](../../../sdk/python/examples/by_air.py), a folded plane leaves
a line of ink. It meets a gold star, draws a heart, returns to the same
star and lands on a letter. The author keeps both vertex indices while
sampling the curves. A coordinate lookup would lose the second visit.

| Film frame | Original index and fraction | Detour index and fraction | Miss using old fraction on the detour |
| --- | --- | --- | ---: |
| 36 | 80 at 0.260376 | 240 at 0.463975 | 255.29 px |
| 63 | 400 at 0.725556 | 560 at 0.801103 | 135.63 px |

The last column measures straight-line distance to the star in the
authored geometry. The plane and ink receive the same four keys and
three easing curves. One timing edit extends only the final glide.
On each route, all frames through 63 match, including the nib glint
at 55. Only frames 64–103 change. The 20 frames from 78–97 match
88–107 in the late version, including the wax seal and sparks.

The [artwork](../../../sdk/python/examples/_by_air_art.py) is original vector
work. The 87-line script uses 155 lines of art, no fonts or external
assets. Its independent Python control needed two lines of accumulated
lengths and normalization. It assumed a route with some travel. The
SDK version removes that assumption. All four delivered projects matched
the control byte for byte.

## Six decisions

| Question | Decision |
| --- | --- |
| Without a helper | A short cumulative sum works in each film. It leaves input checks, stationarity and the treatment of repeated points to every author. Preserve the simple two-endpoint reveal for uniform speed. |
| Ship | Trial `vertex_progress` in the private wheel. Drop it if the useful cases collapse to endpoints or need a native measurement of animated curves. |
| Owner | A recipe measures supplied points. Python owns event relationships and sampling density. NCF owns the two tracks. N4 samples the saved geometry. No new primitive or runtime scheduler. |
| Name | Choose `vertex_progress` for values indexed by visit. A point lookup is ambiguous at a crossing. A path sampler would imply access to animated curves. A fresh coding agent searched for distance, route, along and hold and found the example through installed help. |
| Ergonomics | Enumerate every value for observations. Select two interior indices for a delivery route. A third reader held the same corner from 10 through 16 after changing the last leg. A stationary path produced a useful error. |
| Neighboring tools | Keep `timing.sequence`, explicit offsets, `at_vertex`, trim and `along`. A paired writer would still leave two editable tracks after handoff. Revisit persistent linkage if editing one saved key must update the other automatically. |

## Evidence and limits

- Rebuilt the first cut byte for byte. The revised edit matched the
  independent dev17 author in all 57 files. Relative to the first cut,
  55 files stayed identical, including both indexes, captions, cover,
  sound and credit. The telescope grew from 107,719 to 122,775 bytes
  with the revised geometry and 204 additional keys across two tracks.
- N4 reopened 34 placements and 36 marker occurrences unchanged.
  Compared 76 strict picture requests, including repeats out of order.
  Each 23-second, 1920 × 1080 export contains [1704, 1848) and
  [2352, 2760) at 24 fps. Both decoded to identical train audio.
  The full film was sampled. Only the selected passages were exported.
- Checked all 432 frames of the four By Air variants and exported
  both principal versions. The [native tests](../../../sdk/python/examples/test_native.py)
  also compare a traveller paused at a corner against a static drawing.
  The [author tests](../../../sdk/python/tests/test_vertex_progress.py)
  cover stationary, malformed, repeated and returning points.
- On Apple Silicon with Metal, the installed wheel passed 403 checks
  per CPython 3.11–3.15, including 241 producer tests, 64 parity tests
  and 43 native film tests. Six additional editor tests passed per
  interpreter and five operator tests on 3.13. The 36 guide programs
  ran. Pyright checked the SDK, guide and both films. An offline source
  rebuild reproduced the wheel. The editor tests also passed at each
  step of dev17 → dev18 → dev17 on 3.13.
- A fresh offline installation of the extracted kit reproduced both
  Stellar Parallax edits and all four By Air projects byte for byte.
- By Air is a second small job. It does not settle the unrelated full
  production in [M7E](pip.md). The independent
  readers were coding agents. Artist usability, creative approval and
  performance benefits remain unmeasured.
