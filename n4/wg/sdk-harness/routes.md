# Can the proposed design finish each job?

[Stage 4 recommendation](boundary.md) · [Experiments](evidence.md) ·
[Frozen briefs](README.md) · [Review terms](doctrine.md#compare-fairly)

**Met** means a complete route under the stated assumptions. A sketch
is a prediction. An observation covers only the step identified.
**Partial** leaves a handoff unresolved. **Blocked** names a required
capability that the proposed consumer cannot access today. A safe refusal
counts as protection of the existing work, never as a completed delivery.

## Make a drawing

| Job | Route through the second edit | Verdict and evidence |
| --- | --- | --- |
| [J01 · Still](jobs.md#j01-supply-a-chart-for-tomorrows-cut) | Use a plotting library or Pillow. Supply a transparent PNG with light lettering. Check over the dark background. No film or SDK needed. | **Met · sketch.** [Observed bar heights](round-01/review.md#what-ran-besides-the-two-reserved-jobs) were 120, 80 and 160. Legibility with recipients is untested. |
| [J02 · Editable chart](jobs.md#j02-hand-the-same-chart-to-a-designer) | Use a function for each column. Give its bar, name and count separate geometry and text. Deliver NCF and the declared assets. Rename East, recolor that bar and move the count independently. | **Met · sketch.** The XML control passed native validation. Visual parity and an independent edit remain untested. |
| [J03 · Wave](jobs.md#j03-draw-one-instant-of-a-moving-wave) | Ask the [function](boundary.md#start-with-a-function) for one instant, then encode frames 0–47. Replacing the function changes the next cover. | **Met · arithmetic.** Check the first dot in scrambled order, the fifth at zero and the wrap without a duplicated endpoint. |
| [J04 · Title](jobs.md#j04-delay-one-beat-of-an-editable-title) | Write two text items with independent linear keys. Change only the second string and its entrance from 6–14 to 8–16. Leave the exit at 40–46. | **Met · sketch.** At 10 the second opacity moves from ½ to ¼. Both stay at ½ at 43. The [XML control](round-01/review.md#what-ran-besides-the-two-reserved-jobs) passed validation. |
| [J05 · Pointer](jobs.md#j05-keep-a-pointer-moving-and-a-pin-still) | Attach the pointer to the box. Copy the pin position. Change only the final width key. Seek backward without writing to the drawing. | **Met · observed** in [strict renders](evidence.md#same-pictures-different-edit). An ordinary recipe recomputing both positions also suffices for the viewer. |

## Change work that someone else owns

| Job | Route through the second edit | Verdict and evidence |
| --- | --- | --- |
| [J06 · Both arrows](jobs.md#j06-recolor-both-appearances-of-one-arrow) | Locate the upper paint structurally. Propose the single token change to the shared definition. Recheck even a no-op. After a conflict, reopen and review the new location. | **Partial.** [Source patching](sources.md#s05) works. Applying the proposal safely requires a cooperating writer as described below. |
| [J07 · Return only](jobs.md#j07-recolor-only-the-return-trip) | Create an independent, tinted sibling under a fresh path. Validate a copy of the index with only the second reference changed. Preserve the intervals and offsets. Move point three on the original. Only frame 30 should inherit it. | **Met · sketch** with an exclusive owner of the test project. If the index changes before acceptance, leave the new unreferenced file for inspection. |
| [J08 · Deliveries](jobs.md#j08-deliver-a-hundred-personalized-videos) | Materialize the rows once. Check every ID and report both duplicate rows before rendering. Start each variant from the approved template. Check the requested text and compare frames outside the line before compression. Stage and replace only the requested ID. | **Met · sketch.** The [iterator fix](round-01/revisions.md#three-corrections-shared-across-attempts) was exercised with two rows. No 100-movie run. |
| [J09 · Badge](jobs.md#j09-keep-a-local-adjustment-through-a-rebuild) | Keep the editor's relative offset keyed by station ID. Apply after layout, before visibility. Check against all declared IDs. Hide keeps B's −6, reset removes it and deletion reports the unmatched entry for review. | **Met · sketch.** The template owner must retain stable IDs and the offset table. Rebuilding arbitrary edits to generated art is outside this job. |

**What a writer must do.** A receiver can use
[read-detail, patch-detail and check](../../cli/README.md) on pending
source. In the original Route Card the path is `0,4,1,1,0`. Check that
it still addresses the arrow's second solid paint. Produce a reviewable
diff with the expected revision, location and old value. A path by itself
is valid only in that revision. The writer controls concurrent changes,
checks the base and validates and installs the result under that same
authority. An atomic rename alone cannot prevent a lost edit. The
[editor session](../../spec/editor-session.md) offers revision-checked
attribute edits and a manual-save conflict path. An unrelated writer can
still race a file check. No universal filesystem transaction is assumed.

## Rig, repair and inspect

| Job | Route through the second edit | Verdict and evidence |
| --- | --- | --- |
| [J10 · Turn and fold](jobs.md#j10-add-a-view-to-a-turning-head) | A rigger's library checks the declared parts, axes, targets, point counts and outside consumers. Interpolate only the new column. Later move its remap stop on the received drawing. Preserve the edited ear, fringe and note. Repeat on the map. | **Partial.** The [earlier handoff](sources.md#s09) preserved corrections. [Removing all targets for one part](evidence.md#what-disappears-with-the-last-target) defeated membership recovery. A trustworthy list of expected parts and accessible authored connections are needed. |
| [J11 · Token](jobs.md#j11-repair-a-dangling-token-after-a-redraw) | Identify the original triangle and a separate correction. With that correction disabled, measure both contacts in one space. Replace the correction using weights ¼, ¼, ½. Leave other offsets, swing and shadow alone. Repeat with no diff. | **Partial.** [The calculation](sources.md#s10) yields (−0.75, −1) at half lean and (−1.5, −2) at full lean. An ambiguous contact or unidentified prior correction requires artist input before writing. |
| [J12 · Swing](jobs.md#j12-inspect-the-swing-inside-a-trimmed-shot) | Resolve cut zero to source 24 through the chosen use. Ask for the final angle and picture on one revision. Replay from rest or a valid earlier checkpoint. Repeat on the full source and invalidate the history when the support changes. | **Met · private trial.** The [placed read](runtime.md#the-cold-cut) gave +2.290° at 24 and zero with no impulse. |

**A useful division for J10.** The rigger can own the bilinear weights.
At (½, ½) the upper-right cheek correction (+8, −8) contributes (+2, −2)
once. Blink remains an independent input. Inserting the column at ¼
creates one interpolated pose for each part and row. Moving it to ⅓
changes where those drawings apply. The [recovery sketch](round-01/revisions.md#objects--preserve-the-identity-of-an-authored-choice)
needs source access to preserve edits from the second artist. Test the
same library against both subjects before promoting a public grid class.

**What unblocked J12.** The [motion draft](sources.md#s11) at `b82a0af3`
computed rotation internally. The [M3 probe](runtime.md#what-ran) reads
the one allowed placement from the captured edit. The published surface
remains open. Require the selected path, source time, unit and value as in the
[measurement sketch](round-01/revisions.md#session--ask-the-host-for-a-measurement-with-context).
Inspect source 4, 1 and 24 after the cold cut read. The expected answers
are −4.346°, +28.648° and +2.290° within 0.002°. A matching image
cannot establish those values.

## Work across tools

| Job | Route through the second edit | Verdict and evidence |
| --- | --- | --- |
| [J13 · Mist Cuts](jobs.md#j13-find-every-cut-that-shows-a-drawing) | Walk nested written intervals, accumulate each in-point and return each path at the root clock. Repeat after the slip. No decoder, display or edit required. | **Met · [timing check](sources.md#s12).** 72, 126, 186, 234 becomes 72, 126, 144, 198, 234. |
| [J14 · Blender](jobs.md#j14-replace-a-slate-with-two-cuts-of-a-blender-render) | Validate all ten numbered pictures and their timing, including unselected 1010. Encode and validate the movie, check both trims, then accept. Missing 1006 rejects the replacement. Repeat the mixed seeks offline. | **Met · observed** with [numbered test images](evidence.md#can-a-prepared-movie-answer-the-film). A separate [Blender trial](sources.md#s13) established playback with Blender closed. |
| [J15 · Refresh](jobs.md#j15-finish-a-film-while-a-replacement-is-in-flight) | Retain A plus EAST. Recompose only the WEST overlay. Pin B and C before launch. Approve C for both uses. Refuse late B. Export A independently and cancel D. | **Met · observed** in the [single-operator experiment](../../../sdk/python/experiments/replacement/README.md). External work counts, offline reopening and the repeat export passed. Multiple operators and crash recovery remain untested. |
| [H01 · Reading pause](reserve.md#h01) | Decode the source. Ignore the clock only during detection. Preserve the original media, intervals and two decisions. Restore the second interval and rebuild the cut. | **Met · [observed](round-01/review.md#h01--a-mask-for-analysis-can-disappear-at-delivery).** The 75-frame cut became 120 frames. Output 60 showed source 120 with the clock. |
| [H02 · Light field](reserve.md#h02) | Group by moment and view. Validate 66 unique inputs each. Paste the full-size RGB views from the bottom row up and name each sheet separately. | **Met · [observed](round-01/review.md#h02--an-index-is-meaningful-in-its-own-dimension).** All 132 crops matched. Missing (24, 11) preserved the first sheet. No display hardware was tested. |

For the outside shot, check the expected **source numbers** directly.
They are 1001, 1002, 1003, 1004, 1006, 1007 for the first use and
1003, 1004, 1006, 1007, 1008, 1009 for the second. A repeatable seek
can consistently return the wrong picture. For the film, count producer
starts separately from compositing. Reopen without the producer at
47/48, 53/54 and 59/60. An explicit request for cancelled D must report
it unavailable while the accepted cut continues to play C.
