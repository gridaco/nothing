# SDK comparison briefs

Use these six edits to test a change against an ordinary authoring workflow.
The [review history](#review-history) records the results on the builds
then available. See the [SDK backlog](../../../sdk/TODO.md) for current
decisions and the [audit](completeness.md#what-would-reopen-the-other-discussions)
for the original reasons to defer work.

The [110 comparisons](../archetype-index.md) connect [Ring 0](../ring-0.md)
and [Ring 1](../ring-1.md) to the edits below. Keep the original control for each comparison.

Each experiment can end with the existing route. For a replay, record the
ordinary implementation, a fresh author's prediction, the withheld change,
the first failure, recovery and the next edit. Use the
[six questions](design.md#six-decisions-for-every-proposal)
to recommend a disposition. The [foundation review](foundation.md)
and [API review](api-review.md) record the original decisions.

Keep the smallest useful repeatable edit in the
[development harness](../../../sdk/python/harness/README.md#what-earns-a-place).
Reuse an existing control when it catches the same failure. Record
observations from larger productions separately.

## One shorter shot

**M10A · Compared · D01, D09, D12–14 and D51.** [Results](editorial-timing.md)
· [Runnable controls](../../../sdk/python/experiments/station_recut/README.md).
See [report completeness and issued chapters](foundation.md#what-is-complete).
[M12B](placement-time.md#one-use-at-a-time) compared
the four edits on all three handles. Leave the scheduler, hold policy
and follower selection with the author.

Bring the train in half a second earlier. The
[original Station comparison](station.md#timeline)
ran the controls with stand-ins. Use the five-shot schedule at 24 fps.
The [two-take Station example](../../../sdk/python/experiments/station/README.md)
has a different clock layout. Keep the briefs distinct.

1. Compare a plain shot list accumulated into a new `Timeline` with
   revising existing placement handles. First ask the author to predict
   [what a head trim preserves](completeness.md#what-does-trim-keep)
   on a project row and on a sequence. Check the last retained sample too.
2. Cut the sign from [210,270) to [210,258). Move Window and Harbor to
   258 and 372. Keep the pointer at full width for frames 249–257 and
   leave the lettering on its own clock. Compare a straight trim and
   the [five explicit keys](station.md#1-bring-the-arrival-forward)
   before proposing a protected hold.
3. Recompute a chapter at Window. Keep an unrelated ruler cue and sound
   fixed. Add an A1 bed ending at 504 to the original silent control.
   Expect picture end 492 and project end 504. Include a downstream
   effect that stays put while a caption follows Window. Compare the
   [editor's ripple rule](../../spec/editor-session.md#history-and-writeback).
   A collision must leave the approved version recoverable.
4. Reopen both edits. The sign's local frame 48 used to appear at 258.
   The recut excludes it. Compare exact inverse lookup on the fresh
   placements against forward enumeration. Repeat the [Mist Cuts slip](jobs.md#j13-find-every-cut-that-shows-a-drawing)
   and preserve simultaneous paths. Try missing media and an unknown
   definition. Distinguish a supplied complete report, an unavailable
   report and an empty answer.

**Stop** if the ordinary routes preserve all four decisions and a fresh
author can predict their effects. Record a discovery problem separately
from missing information. A failure to distinguish move from crop can
justify reviewing existing verbs without adding a scheduler.

## A replacement from outside the film

**M10B · Compared · D07–10, D17 and D48.** [Results](producer-handoff.md)
· [Runnable controls](../../../sdk/python/experiments/producer_handoff/README.md).
Compare an exact instant, a picture interval and the
[promised supply](foundation.md#what-is-complete).
Keep producer reuse separate from the [failed host
seek](../todos/editor.md#live-project-reload-and-damage-tracking).
[M12E](delivery-review.md#retry-a-producer) compared
the iterator with direct staging after both interruptions. Keep
recovery with the producer.

Take the same
[24 fps edit and 30 fps take](jobs.md#j14-replace-a-slate-with-two-cuts-of-a-blender-render)
through an unrelated producer. Compare a staged movie and a numbered
delivery using an ordinary manifest. Log calls for two uses, a slip,
a repeated seek, an editorial-only change and changed bytes at the
same input path. Check the 12 original pictures before editing. Moving
the return should preserve its six pictures at the new positions.
Slipping its in-point from 2 to 1 film frame should instead select
1002, 1003, 1004, 1006, 1007 and 1008. An in-point of 3 overruns the
take. Omit an unused final input, then a used one. Preserve the prior take
and reopen it offline. Keep the [late success and cancellation](../../../sdk/python/experiments/replacement/README.md)
as controls. Test the [cold seek after replacement](../todos/editor.md#live-project-reload-and-damage-tracking)
separately from producer reuse.

Stop at a recipe if producers can stage, invalidate and retain results
explicitly. Require a second need for pause or retry before comparing
an iterator to the [direct failure at 37](reconciliation-01.md#what-was-checked).
A host still decides which result to accept. Never deduplicate an
arbitrary callback merely because the times match.

## Two readings from one drawing

**M10C · Compared · D30 and P08.** [Results](native-evaluation.md)
· [Runnable controls](../../../sdk/python/experiments/swing_pair/README.md).
The [paired performances](foundation.md#which-answer-can-be-reused)
have equal authored rotations at the same source instant and opposite
turns after simulation. Preserve the input histories.

Place the
[swing](runtime.md#the-cold-cut) twice with different
source heads. Ask for the two angles in one film frame, then seek
backward, repeat and change only the pre-trim impulse. Compare with
untrimmed playback, the independent recurrence and a fresh evaluation.
Use one captured revision. Record occurrence, source instant, units,
stage, history, invalidation and any unavailable result.

Keep the narrow native operation if it suffices. Transport, general
time queries, simulation checkpoints and persistent caching each need
their own justification. Distinguish measured work saved from matching
pictures.

## Can an outside author build the same tool?

**M10D · Compared · D22, D26, D31 and D35.** [Results](library-composition.md)
· [Runnable controls](../../../sdk/python/harness/README.md).
The [meter](foundation.md#what-a-borrowed-handle-knows)
adds a failure on a timed target when the helper assumes the wrong rate.

Rebuild a timed word and an interruption using documented calls only.
Try both a fresh scene whose rate the author controls and an existing
untimed parent.
Compare a missing rate and a bad late color with the [installed helpers](../../../sdk/python/tests/test_timing_recipes.py).
Require the previous drawing to survive a rejected addition. Test a
second disjoint interval on a child with an independent fade. Compare
against a single parent hold and the value-only timing and exposure tools.

If a caller-supplied clock or a fresh draft suffices, teach that route.
Identify what an outside library cannot check before proposing shared
validation, transactions or more draft access.

## Keep the next edit possible

**M10E · Compared · D04, D19, D21, D28 and D45.** [Results](received-artwork.md)
· [Runnable controls](../../../sdk/python/harness/README.md).
Keep the [written reference and all affected uses](foundation.md#what-is-complete)
separate. Recheck the reviewed revisions before accepting an edit.

Start with the
[button revision](five-edits.md#relative-positioning).
Move only the saved button 80 units left and check the cursor at 96.
Then resize the button without moving its pivot. Compare a grouped
offset, a bounds attachment and [following a named pivot](../../../ncf/spec/performances.md#following).
Keep the cursor's timing independent. Stop at the first sufficient
relationship for each job.

Use [Route Card](jobs.md#j07-recolor-only-the-return-trip)
and the [booked spot](pip.md#change-the-label-again)
to test a suggestion for one received use against a fresh rebuild and a
sibling copy. Change the original again. Keep the [one blink](film-toolkit.md#one-blink)
case separate. A single placement, an action on that placement and a
single play are three different targets.

For [rig repair](rig-trial.md), compare artist selection
and a companion record on a missing whole part and a hand-edited
generated correction. Require a stale preview refusal and an unchanged
second repair. These are experiments on copies. Keep the [grid](../../../ncf/rfcs/parameter-grids/README.md#when-to-resume)
and [mesh](../rfcs/0015-mesh-point-attachment.md#when-to-resume)
implementation conditions intact.

## Where should a bad combination fail?

**M10F · Compared · D46 and D48.** [Results](authoring-playback.md)
· [Runnable comparisons](../../../sdk/python/harness/README.md).
Review which facts belong to a draft, a saved file, a resolved project
or a specific sample. [M14C](../../../sdk/parity/semantics.md#start-with-the-crash)
repairs the original Metal failure. Dev21 retained the collection annotation question
for M12.

Compare public authoring, freeze,
reader acceptance and strict sampling separately for [clipping and
backdrop blur](completeness.md#where-the-author-gets-an-answer),
the changing contour, static versus animated audio gain and the
[known graphics limits](release-profile.md#where-the-promises-stop).
Verify whether the author can identify the offending owner and recover
without damaging a valid sibling. An isolated group can change the
image. Use an independent picture to check any proposed repair.

For the [two M10E picture differences](received-artwork.md#repeating-the-checks),
compare the same clock and geometry within each path first. Keep
rounded-edge coverage and standalone versus timeline compositing
separate from evidence that an edit reached the right use.

Check the advertised sequence types against actual inputs and make
the diagnostic distinguish an unsupported container from missing keys.
Verify the corrected project-duration wording against an earlier,
longer disabled row. Escalate a contradiction to its owning format,
evaluator or guide before
tightening a general writer to one reader's limits.

## Review history

**M14F · [Promotion review](promotion-review.md).**
The [six decisions](design.md#six-decisions-for-every-proposal)
cover the semantic audit, Stellar Parallax, PIP! and Afterglow.
Keep the existing writer profiles. Advance 14 internal guarantees
including checked route progress. No package or public support change.

**If revisiting loop assembly**, test [a received cut](promotion-review.md#one-frame-changes-the-meaning)
with a split range, a hidden fractional cue, a disabled track and
colliding parent and child IDs. Slip and crop again. Check the native
occurrences and the pictures. Keep known-point remapping local.

**M14E · [Independent production](afterglow.md).**
The withheld lobby revision preserved two films and a cover. Another
recipient changed the notice using the delivered script. Keep the
[restart comparison](../../../sdk/python/harness/delivery_pictures.py)
and the per-entry font example. The film used dev31. The revised
guide shipped in private builds only.

**M14D · [Production regression](production-regression.md).**
Both films rebuilt on dev31. Stellar Parallax retained its ending after
the insertion. PIP! added a portrait cut while the booked bumper stayed
byte-identical. Keep the [shared-artwork case](../../../sdk/python/harness/delivery_pictures.py)
and compare protected cuts independently of fresh delivery receipts.

**M14C · [Gap closure](../../../sdk/parity/semantics.md#regression-results).**
The [dev30 audit](../../../sdk/parity/semantics.md#initial-gaps) and
[matrix](../../../sdk/parity/capabilities.md) remain the baseline.
The Metal ramp, diamond key, clipped glass and ordinary WAV gain checks
pass. Keep the compound stroke rule with the [format owner](../todos/ncf.md).
Both Python play edits type-check and TS retains literal tabs. All 18
paired cases and the precision check passed on dev31.

**M13F · [Library helpers](library-helpers.md#m13f-results).**
Last Train kept the original highlight and the second author's flash.
Capture the page breaks once before retrying. The word and exposure
inputs still accept ordered streams. Keep the deadline and the actual
resumed drawing as separate checks.

**M13E · [Delivery, inspection and external sources](delivery-review.md#m13e-results).**
PIP! retained all four checks. The recipient can reopen a moved delivery
from the two trusted fields. Keep the definition catalog with the same
inspection as the placements. Retain the producer coverage controls and
the [host recovery case](../todos/editor.md#live-project-reload-and-damage-tracking).

**M13D · [Measurement, text and geometry](measurement.md#m13d-results).**
Two rejected draws in a warp now leave the editable scene intact.
Keep the [bound lettering](../../../sdk/python/harness/measurement_pictures.py)
and [route controls](../../../sdk/python/harness/pictures.py) in the
development harness. Check each entry after a font replacement.

**M13C · [Discovery, signatures and collection inputs](discovery-inputs.md#m13c-results).**
Two independent SDK callers tried the installed guide and method help.
Keep the broad read-only hints, explicit finite conversions and checked
snapshots. The [typed route](../../../sdk/python/harness/test_route.py)
and the writer now have separate strict checks.

**M13B · [Placement and editorial time](placement-time.md#m13b-results).**
Station kept its live handles across four edits and a refused replacement.
The same edits worked on a borrowed shot and a timed matte. Protect both
sides of dissolves. Preserve dev24 with its sequence patches for rollback.

**M13A · [Live edits and recovery](authoring-handles.md#m13a-results).**
Both writers now require an explicit track for action edits. Displaced
Python mask handles refuse writes. Keep the read-only group rate on
trial. [Shared cases](../../../sdk/parity/README.md) cover the two hops
and the earlier placement and timing controls.

**Dev22 · [Python and JavaScript authoring](../../../sdk/README.md).**
Both private packages moved under `sdk/`. Replaying the earlier dev21
control requires its original package and callers. See
[comparison and rollback](api-review.md#comparison-and-rollback).

**M12G · [Closing review](api-review.md).**
Keep the brush change in both readers. Follow the [migration order](api-review.md#m13-order)
and [failure conventions](api-review.md#failure-and-recovery).
Leave the [open contour question](../todos/ncf.md#work-after-the-authoring-cutover)
with the format and reader owners.

**M12F · [Library helpers](library-helpers.md).**
Keep the [shared highlight](../../../sdk/python/harness/pictures.py),
[announcement and board](../../../sdk/python/harness/test_composition.py).
See the [dev30 trial](library-helpers.md#m13f-results)
for the borrowed clock and revised input rules.

**M12E · [Delivery, inspection and external sources](delivery-review.md).**
Keep the [handoff checks](../../../sdk/python/harness/delivery_pictures.py)
and [outside production](../../../sdk/python/experiments/producer_handoff/README.md).
See [M13E](delivery-review.md#m13e-results) for retry,
definition discovery and recipient checks.

**M12D · [Measurement, text and geometry](measurement.md).**
Keep the [font replacement](../../../sdk/python/harness/measurement_pictures.py)
and [dock visits](../../../sdk/python/harness/pictures.py). See the
[M13D retry](measurement.md#m13d-results).
Preserve the distinction between advance, placed bounds and ink.

**M12C · [Discovery and collection inputs](discovery-inputs.md).**
Keep the [typed route](../../../sdk/python/harness/test_route.py) and
[signature survey](../../../sdk/python/experiments/inspect_surface.py).
See the [M13C results](discovery-inputs.md#m13c-results)
for the guide and method trials, iterator refusal and retry.

**M12B · [Placement and editorial time](placement-time.md).**
Keep the [Station comparison](placement-time.md#station-on-dev21)
and the [half-frame boundary](placement-time.md#the-half-frame).
See the [migration and refusal checks](placement-time.md#m13b-results).
Keep issued chapters separate from editing a received cut.

**M12A · [Authoring handles](authoring-handles.md).**
[M13A](authoring-handles.md#m13a-results) addressed
the accidental changes of clock and stale mode edits observed on dev21.
Keep `group.fps` in the private trial.

The [M12 scope](foundation.md#handoff-to-m12) came from
the [exposed families](completeness.md#what-the-wheel-exposes).
Keep implementation, independent validation and release decisions separate.
