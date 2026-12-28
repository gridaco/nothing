# Which edit does the helper leave possible?

**M12F · 18 December 2026 · Internal API decisions on libnothing 0.9.9.dev21**
· [Milestones](milestones.md) · [Six decisions](#six-decisions)
· [Consumer checks](../../../sdk/python/harness/test_composition.py)
· [M13F results on dev30](#m13f-results)

**Keep the short calls for one interval.** When two authors need
independent control of the same property, keep the track returned by
each `hold`. Adding a third hold to repair a lost edit erased eight
frames of the other author's work.

Keep plans, sheets and caption partitions as optional Python tools.
The plan tells us when the sign finishes. The sheet tells us which
drawing to show. A wrong cut met the deadline and showed four wrong
pictures. No new Ring 0 law, Ring 1 primitive, file feature or
distribution is needed. [M13F](#m13f-results) applies these decisions
to the private Python package.

## Last train

A fresh coding agent saw the installed guide and public calls. We kept
the revision back until the sign was saved. The author first expected
two styled runs and an independent visibility interval on the label.
They found [`during` and `cue`](../../../sdk/python/README.md#try-the-experimental-recipes),
put the space in the second run and kept the window, line, both spans
and the fade track. The sign opens at 4 with zero opacity, reaches full
opacity at 8 and disappears at 28 even though the fade ends at 30.

Here is a smaller version of the same handoff. Run the two blocks in
order against dev21. The first builds both versions up to the edit.

```python
from nothing import Scene
from nothing.recipes import cue, during

gold, mint = "#FFB741FF", "#70F7CFFF"

def sign(*, explicit):
    scene = Scene(272, 80, fps=24, background="#102038FF")
    if explicit:
        window = scene.group(opacity=0)
        opening = window.opacity.hold([(4, 1), (28, 0)], fill="freeze")
    else:
        window = during(scene, start=4, end=28)
        opening = window.opacity

    line = window.text("Last", at=(12, 53), font="Avenir Next",
                       size=44, weight=700, fill="white")
    fade = line.opacity.linear([(4, 0), (8, 1), (26, 1), (30, 0)], fill="freeze")
    if explicit:
        word = line.span(" train", fill="white")
        ink = word.fill.hold([(8, gold), (18, "white")], fill="freeze")
    else:
        word = cue(line, " train", start=8, end=18, idle="white", active=gold)
        ink = word.fill
    return scene, window, word, opening, ink, fade

simple = sign(explicit=False)
shared = sign(explicit=True)
assert simple[0].freeze() == shared[0].freeze()
```

**Revision.** A colleague adds a red flash on the word and interrupts
the sign. Change gold to mint. Let the colleague revise their effects
once more and keep the independent fade. A stored property still
refers to the whole channel. The direct construction above captures
the original contribution before the handoff.

```python
def interrupt(window, word, start):
    flash = word.fill.hold([(start, "red"), (16, "red")], overlap=True)
    hide = window.opacity.hold([(19, 0), (22, 0)], overlap=True)
    return flash, hide

scene, window, word, opening, ink, fade = shared
flash, hide = interrupt(window, word, 8)
first = scene.freeze()
ink.set_key(frame=8, value=mint)
flash.set_key(frame=8, value="#FF66B9FF")
hide.set_key(frame=19, value=0.5)
fade.set_key(frame=8, value=0.75)
retake = scene.freeze()
assert gold.encode() in first.ncf() and gold.encode() not in retake.ncf()
```

On the simple route both `ink.set_key` and `opening.set_key` failed
after `interrupt`, without modifying the drawing. The diagnostic
advised using a returned track. Neither recipe returned one. Holding
the property before lending the child made no difference.

### A replacement hold can hide the flash

The author added a third fill hold at 8 with mint, then white at 18.
That kept both of the colleague's live handles. Starting again with
explicit holds produced identical initial files and required new handles.
The old ones still edited only the old draft.

| Flash interval | Third hold compared with revising the first hold |
| --- | --- |
| [13,16) | Same pictures. The flash starts later and wins. Gold remains in the patched file. |
| [8,16) | Different pictures on **8–15 inclusive**. At equal start the later declaration wins and covers the flash. |
| After changing the flash, interruption and fade | The same eight differences on a tie. With a later flash both versions agree again. |

The [strict comparison](../../../sdk/python/harness/pictures.py) exercises
both starts, both releases and backward seeks. On the author's own
later-start sign the two methods matched all 37 requests on each of
two edits. Changing just the colleague's color and interruption
affected 13–15 and 19–21. The [earlier two-opening edit](library-composition.md#last-train)
still uses one parent hold and one continuous child fade. It resumes
at 75% at frame 16. An overlap that releases to an existing track
works for a temporary interruption. A permanent replacement must
preserve the original order.

### What to return

The [M12A reopening test](authoring-handles.md#receiver-contract)
was met. An unexpected overlap made an exact live edit impossible
through the original recipe result. We reviewed three alternatives
with a separate writer maintainer.

| Alternative | What the caller gains or loses |
| --- | --- |
| Always return a pair | A selector would be available if saved. It would break `during(...).text(...)` and [Blink's](../../../sdk/python/examples/blink.py) `span.size`. An always-on group or span has no track. |
| Opt in with `with_track=True` | The maintainer proposed `(child, track_or_none)`. A local function returning this pair worked. It requires a choice before lending the child, just like the explicit calls. The SDK option does not exist. |
| Read the sole track from a property | The caller still needs to capture it in time. After overlap there is no sole track. The rule would affect every property and need separate answers for action and ordinary clocks. |

**Keep the current child returns.** Teach the two explicit holds in
the guide and improve the ambiguous-edit diagnostic. Rebuild and
redistribute handles if the original selector was lost. A caller who
cannot rebuild still has that limitation. Do not silently choose a
track by key, index or visible winner.

Reopen the pair for another author who must both append safely to a
borrowed line of unknown timing and give out a separately editable
track. Compare it with direct construction on a known timed line.
If the need is recovery *after* losing a selector, none of the three
alternatives solves it. Review that job separately.

## The borrowed clock

On the second brief, full opacity falls at exactly `seconds(1, 3)`.
A sibling Boolean still needs its second operand. The whole scene
cannot freeze. Complete the sibling after each attempt and compare
against a clean construction.

| Actual group rate | Direct addition in the original order | Rehearsal on the correct clock before inserting |
| --- | --- | --- |
| 24 or 24000/1001 | Accepted the seconds address | Same result |
| 12 | Frame 4 coincides with ⅓ s. The failed fade left a window, line and colored word. | Refused without inserting any of them |
| Absent | Timed `during` refused without creating a group | Same clean refusal |

Rehearsing at 24 and applying at 12 left the partial sign again.
For this fade the exact check is `4 < fps / 3 < 26`, with a timed
owner. A known successful fade on the same line establishes enough
to add a *frame-only* highlight there. It cannot prove a later
mixed-unit ordering. On a line of unknown timing, the installed
`cue` already refuses a timed addition before appending. A direct
span followed by a hold can leave an idle word behind.

Retain [the group-only rate trial](authoring-handles.md#smallest-clock-read).
An exact read on that receiver would avoid the false rehearsal.
It supplies neither the origin of an inline clock nor permission to
insert arbitrary children. A group inside a warp can still refuse
a shape. Preflight foreseeable failures, including both colors, before
writing. For an all-or-nothing multi-call change, finish a private
candidate first. Keep live text inspection, rollback and owner
traversal outside the trial.

## Two cuts of one announcement

A separate author supplied two timed scripts and expected page
memberships and windows without seeing the recipes. This is an
invented silent announcement with editorial word timings. It supplies
no evidence about recognition, a human captioner's work or identity
across independent transcription services.

| Cut | First page | Station | Final page |
| --- | --- | --- | --- |
| A | Next, next [0,17) | stop, Bay Street. [17,50) | Exit left. [56,72) |
| B | Next, next stop, [0,26) | East Bay Street. [26,50) | Exit left. [56,72) |

The repeated word moved from 11 to 10. The supplier kept its ID.
East entered at 26. The first break moved from `stop` to `east`.
Keeping the old numeric positions put Street on the final page.
Keeping the old **valid** ID kept stop on the station page. Both
mistakes preserve the flattened transcript. The
[consumer check](../../../sdk/python/harness/test_composition.py)
asserts each group separately.

```python
from nothing.recipes import Word, pages

words = (
    Word("first", "Next,", 0, 7), Word("again", "next", 10, 17),
    Word("stop", "stop,", 17, 24), Word("east", "East", 26, 34),
    Word("bay", "Bay", 34, 42), Word("street", "Street.", 42, 50),
    Word("exit", "Exit", 56, 64), Word("left", "left.", 64, 72),
)
breaks = ("east", "exit")
first_page, station, last_page = pages(words, break_before=breaks)
assert [w.text for w in station] == ["East", "Bay", "Street."]
```

A checked ID-to-position dictionary and slices matched both page
sets. Direct opacity and span holds matched both drawings byte for
byte. Nothing sampled each frame and eight repeated requests. A and B
differed on 0–49 and matched through 71. Ending each page on its last
word dropped only frames 24 and 25 of B. The editor wanted the idle
line there and a blank at 50–55. Keep visibility, separators, shaping
and emphasis outside `pages`.

**What validates what.** `Word` is a four-field tuple. `pages` checks
unique nonblank IDs, literal nonblank copy, ordered nonoverlapping
integer intervals and increasing interior breaks. It returns tuples
of the supplied objects. The text writer still checks XML character
data. A word containing a NUL passed partitioning, then `cue` refused
it without changing the line.

### Save the break list

The new breaks arrived before the corrected script. Applying
`iter(("east", "exit"))` to A failed on the missing East. Applying
**the same iterator** to B succeeded with just the Exit break.
A tuple captured before the first attempt preserved both breaks.

A second probe passed a set of words or breaks for `a`, `b` and `c`
at [0,2), [2,4) and [4,7). With CPython 3.13.11 hash seeds 1–24,
the unordered word set passed **4** times. The unordered break set
`{"b", "c"}` passed **9** times. Dev21 also accepted mapping keys as
input. Refuse these representations consistently. Sorting would change
the author's instructions.

For M13, narrow `break_before` to a reusable ordered sequence of IDs,
as for [extra delivery entries](delivery-review.md#two-repairs-and-a-lost-check).
Keep the primary `words` stream and `Sheet` rows as deliberate ordered
iterables, including generators. This refines [M12C](discovery-inputs.md#three-collection-contracts).
One call can consume them even on failure. An invalid second exposure
left a third row unread. Reusing that iterator built a one-row sheet
from the tail. Retain the original data before retrying either job.

## The departure board

Two departures start at 6 and 48. The lamp sweeps for 18 frames.
The route bar takes three frames to open after both lamp and board
finish. Reserve three more frames to read it. On the return, interrupt
only the board with a five-frame alert. Then replace the fourth hold
with green and extend it from two frames to four. Finish by 75.

| Second departure | Board finishes | Reveal | Finish including reading time |
| --- | ---: | --- | --- |
| Original | 64 | 66–69 | 72 |
| Alert [52,57) | 69 | 69–72 | 75 |
| Change the fourth hold | 71 | 71–74 | 77, refused |
| Crop one frame at each end | 69 | 69–72 | 75 |

### What the deadline checks

For the reveal alone use `48 + max(length + pause, 18)`, then check
six frames remain. To pass the interrupted branch between authors,
keep the named endpoints and the final wait together.

```python
from nothing.timing import beat, parallel, sequence, wait

board = sequence(beat("lead", 4), wait(5), beat("resume", 12))
lamp = beat("lamp", 18)
motion = parallel(board, lamp)
plan = sequence(motion, beat("reveal", 3), wait(3))
times = plan.at(48, by=75)
assert times["resume"] == (57, 69)
assert times["reveal"].end == 72 and plan.duration == 27
```

Replacing `lamp` with `sequence(wait(3), lamp)` made it tie the
board. A fourth frame of delay missed the deadline by one. The plan
checks that last unnamed wait, reports the shortfall and rejects
reused beat names. Resolve the same plan separately for two starts.
Each `at` returns a fresh mapping of names to start and end pairs.
The finish key can start another action. Showing it requires an
actual sample in the cut.

A named Python calculation retained each endpoint, took a maximum
and checked the final deadline. It matched all **1,764** nested
comparisons and refused each deadline shortened by one. Keep
`timing` optional for assembled branches. It avoids carrying the
unnamed time and checking for duplicate keys in each composition.
Prefer direct contacts for [an already timed edit](film-toolkit.md#pear-lands-last).
Keep `wait` for time reserved by a plan and `hold` for stepped keys.
Neither starts a renderer or creates a placement.

### Which drawing resumes

The original sheet includes adjacent READY holds at [6,9) and [9,11).
Merging equal neighbors loses the boundary the director wanted to
change. A running cursor over the original rows can keep it. A
[sheet](../../../sdk/python/README.md#hold-drawings-through-a-cut-experimental)
also clips partial holds and selects a cel on a backward seek.

```python
from nothing.exposure import Sheet

holds = (("ready", 2), ("turn", 4), ("ready", 3), ("ready", 2),
         ("turn", 2), ("open", 3))
second = Sheet((*holds[:3], ("green", 4), *holds[4:]))
head, end = 1, second.duration - 1
left = head + times["lead"].end - times["lead"].start
resume = times["resume"].start
rows = [(resume + start - left, count, cel)
        for start, count, cel in second.spans(start=left, end=end)]
assert rows[0] == (57, 1, "turn") and rows[-1] == (67, 2, "open")
```

`left` is sheet frame **5**. Four elapsed frames plus the cropped
head give the right address. Starting at 4 and shortening the tail
to fit kept the same plan, coverage, alert, first and last resumed
cel. Strict renders differed exactly at **58, 61, 65 and 67**,
including checks after backward seeks. The corrected return kept
every picture before 48 and the five alert pictures intact.

The independent author's cursor intersected each run with the
requested window. All four combinations of cursor or sheet and
arithmetic or timing plan produced the same files for all three
accepted edits. Another 2,268 schedule comparisons matched. The
[maintained check](../../../sdk/python/harness/test_composition.py)
keeps all five resumed runs, both READY boundaries and the deadline.

**Three different limits.** Sheet counts can exceed 32 bits. A
timeline row admitted a duration of `2**32 - 1` at zero. A timing
plan reserves room for the final key and ends by `2**32 - 2`.
Each placed source has its own availability. A five-frame plan
passed for two holds of one two-frame shot. The first placement
succeeded and the three-frame placement failed. Replacing the shot
under the same name in that draft conflicted with the first use.
Sizing the static shot for the longest hold and rebuilding the
composition worked. A sheet copies the schedule and retains cel
references. A moving shot still plays.

## Six decisions

| Contract | Without it | Internal decision | Owner | Vocabulary | Revision and repair | Adjacent changes and reversal |
| --- | --- | --- | --- | --- | --- | --- |
| D26 visibility | One parent opacity hold, with edge handling for a delayed open end. | Move one interval to Trial. Keep the group return. | Python recipe over [P01](../ring-1.md#p01) and [P02](../ring-1.md#p02). | `during` creates a group. `sequence` places content on another clock. | Keep a child fade, reopen with a parent hold or release a temporary interruption. | Keep multiple windows local. Reconsider the helper if the direct call protects unfamiliar parents as reliably. |
| D22 highlight | Append the literal span and hold its fill. | Keep `cue` and the span return. | Recipe and writer. | Describe “highlight a word” in discovery. `cue` appends literal copy. | Use a retained track for a planned shared edit. Refuse bad color before appending. | Defer the opt-in pair until another handoff needs both protected insertion and a retained track on an unknown line. |
| Borrowed clock | Retain the creating rate, decline an unknown group or rebuild. | Keep the M13 group trial. | Live writer. | `group.fps` answers rate only. | Rehearse before the first write. Use exact seconds at 12 and 24000/1001. | Withdraw if an existing documented read on the same unfinished group protects every case. |
| D22 pages | Validate words, index IDs and slice. | Keep ID partitioning. Tighten input order. | Python values. Producer assigns IDs. | `Word` carries text and times. `pages` takes `break_before` IDs. | Save the breaks, repair the transcript and check each page and pause. | Keep automatic wrapping and transcription outside. Revisit after real corrections with unstable IDs. |
| D31 timing | Named endpoints, maximum and explicit slack. | Keep the checked tools optional for nested branches. | Python values. | `beat` names time, `wait` reserves it, `parallel` joins and `sequence` orders. | Resolve with `at(start, by=...)` before writing. Retry after a shorter hold. | Avoid a live scheduler. Reconsider if independent callers carry the same checks alongside the plan anyway. |
| D35 exposures | A cursor, intersections and manual lookup. | Keep one `Sheet` per layer. | Python schedule. Caller owns source and destination clocks. | `at` selects one cel. `spans` gives sheet start, duration and cel. | Preserve repeated holds. Subtract the cut once and verify transitions. | Keep slips and playback separate. Reopen for repeated independent source changes that require reconstructing every layer. |

## M13 migration and checks

1. **Keep ordinary results.** Document the group, span, plan, pairs
   and sheet rows. Show explicit track retention before a handoff.
   Test the [narrow track rules](authoring-handles.md#receiver-contract)
   and a refusal naming the property, how to keep a track and when
   to rebuild. Keep the single-property shortcut with one ordinary
   track. Run the same-start flash and the later flash. Repeat the
   unfinished group check before widening the proposed rate read.
2. **Check collection roles.** Keep list, tuple and ordered stream
   inputs for words and exposures. Use list or tuple pairs for sheet
   rows. Validate `break_before` as a reusable sequence of strings
   before consuming words. Refuse a string, binary data, mappings,
   sets and iterator hybrids there. Reject direct sets and mappings
   for words too. Use `TypeError` for unsupported containers and
   `ValueError` for missing, repeated or out-of-order IDs. Test two
   breaks, a missing first ID, an untouched iterator and a corrected
   retry. Do not silently reorder.
3. **Migrate only affected calls.** Take `breaks = tuple(incoming)`
   once before retries on a trusted ordered stream. Supply explicit
   source order for a set or mapping. [Blink](../../../sdk/python/examples/blink.py)
   already uses tuples. Keep [Hop's zip](../../../sdk/python/examples/hop.py)
   and [Night train's generator](../../../sdk/python/examples/sleeper.py)
   working. Document that validation of primary streams can consume
   them. Preserve existing numeric refusals for this comparison.
   Dev21 timing rejected a Boolean frame with `ValueError` and a sheet
   with `TypeError`. [M13C](api-review.md#failure-and-recovery) resolved
   the mismatch in dev27. Check the current refusal in both modules.
4. **Keep the current wheel as control.** Compare unmodified scripts,
   saved bytes, strict pictures and corrected retries. Reinstall
   dev21 to reproduce the earlier behavior. Keep the separate editor
   import working. Continue with the [closing API review](api-review.md)
   before changing the private build.

## Repeat the checks

Use the [installed harness](../../../sdk/python/harness/README.md) from
`runtime/`. On CPython 3.11–3.15 each dev21 environment passed 35 portable
cases, 247 package tests and the survey of 130 callable signatures.
On 3.13 the combined run with `--pictures --motion --preview` passed
70 Python cases including the portable set and two Rust motion tests.
The strict route and a consumer using all nine reviewed exports passed
mypy 1.18.2. [Vertex progress](measurement.md#back-to-the-dock) was
reviewed in M12D. Three earlier Station caption cases and seven writer
comparisons also passed. The larger schedules, supplied transcripts
and disposable edits remain local.

Native checks used release Nothing on Apple silicon with Avenir Next
and Arial. The combined run also used the standalone NCF previewer.
The independent authors were coding agents on this Mac. The
[M8 artist handoff](artist-handoff.md#artist-session) remains open.

## M13F results

**18 December 2026 · Python `0.9.9.dev30` and JS `0.9.9-dev.30`.**
Keep the [six decisions](#six-decisions) in the private library trial.
The only changed signature from dev29 is `pages`, whose `break_before`
now takes `Sequence[str]`. The JS authoring subset, saved formats and
native readers are unchanged.

**Last Train.** An independent coding agent used only the installed
dev29 guide and public calls. The author knew a colleague would share
the sign. We withheld the timing, colors and second revision. The author
kept the opening, fade and highlight tracks. After the handoff the
author could edit those three and the colleague's flash and interruption
separately. Dev30 reproduced all eight captures byte for byte.

On both starts, all **304** Nothing picture requests matched the author's
separately calculated stills, including backward seeks. The
[installed example](../../../sdk/python/README.md#share-a-highlight-and-a-fade)
shows why order matters. Adding another mint hold hid the simultaneous
flash on frames 8–15. Starting the flash at 13 instead gave identical
pictures despite different files. The writer now explains how to keep
the track and when to rebuild. A lost track still requires rebuilding
and sharing the new handles.

The [visibility comparison](../../../sdk/python/harness/pictures.py)
matched one `during` interval with a temporary interruption against two
explicit openings and a frame-by-frame reference. The child fade continued
while hidden. The [unfinished scene](../../../sdk/python/harness/test_composition.py)
used `group.fps` to catch the frame 4 collision at 12 fps before adding
the sign. A corrected fade reached full opacity at ⅔ s before a further
edit. At 24 and 24000/1001 fps the original ⅓ s worked. A later failed
call still cannot undo an earlier insertion.

**Announcement.** On dev29 the same break iterator lost East after a
refusal. On dev30 the iterator is refused with both inputs unread.
Saving it once preserved both East and Exit through a missing word and
a corrected transcript. [The writer](../../../sdk/python/tests/test_timing_recipes.py)
captures the break list before the word stream can change it. Blank,
repeated and non-string IDs fail before reading words. Locating a
missing, first or out-of-order break consumes the transcript. Save the
source words too if they need to be replayed.

Across hash seeds 1–24 on CPython 3.13, dev29 accepted the word set
four times and the break set nine times. Dev30 refused both every time.
Keep word order explicit. The two cuts still differed on 0–49 only.
Ending the revised page at its last word lost the idle hold on 24–25.
Page duration belongs to the film.

**Departure board.** `Sheet` accepts ordered streams of list or tuple
pairs and stops at the first bad row. Recreate the stream after repairs.
Both `Sheet` and `pages` now reject direct sets and mappings, including
wrappers. Blink's tuple, Hop's zip and Night Train's generators reproduced
all 172 dev29 outputs across seven variations. The 1,764 nested plans
and 2,268 schedule comparisons matched the independent calculations.
The wrong resume still passed the deadline and changed only frames 58,
61, 65 and 67. Keep the [sheet offset](#which-drawing-resumes) explicit.

**Verification and rollback.** The sign, board and announcement
reproduced all 50 saved drawings and indexes from dev29, including
47 from dev21. All seven writer comparisons and three Station caption
checks passed after accounting for the dev27 numeric errors. Boolean
frames still raise `TypeError`. A rollback requires [private dev29](delivery-review.md#m13e-results),
its callers and its review index. Keep the reusable breaks even on that build.
For migration, materialize a finite ordered break stream once before
retrying. Choose explicit order for sets or mappings. No file migration
is needed. See the [consolidated checks](api-review.md#m13-results).

| Private artifact | SHA-256 |
| --- | --- |
| Python wheel | `4b93bdec5554a3677a354e37fa05ec0bcb60d2c671c7c470a17ee7df8ced4d79` |
| Python source archive | `46d1a4569ed8b080101e4c652f81050b9fe77fd185753af24d2cdf89bb2af08f` |
| Staged JS authoring package | `08dad583a17b6745408bd9427d11b945a5e73e99c725eeaf221b1ee7bdea572d` |
