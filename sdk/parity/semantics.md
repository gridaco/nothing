# SDK semantic audit

**[Paired film edits](test_films.py) · Internal dev35.** Move a ticket
with its train or pin it to the route. Change one wave across fifteen
seats while preserving the opening, ending and independent blink cues.
Both writers passed these edits and the selected Metal comparisons.

**[Manual and installation checks](../../runtime/wg/sdk-harness/alpha-readiness.md#local-verification) · Internal dev34.**
The [nine guide cases](README.md#verify-a-manual-example) extend this register.
The [bird](test_bird_pair.py) rejects a changed source or a cue on the
wrong use. The [second play](test_two_hops.py) protects the original
capture and landing. The [Python retakes](test_retakes.py) detect changes
to brush spacing, rig targets, label attachments and source windows.
Each guide also checks the delivered programs against its own expected
values and selected native frames.

**[Regression results](#regression-results) · Internal dev31.** The two
writer discrepancies and four defined native cases pass. Compound
alignment has a Nothing trial and still needs a format decision. The audit
below preserves the observations from dev30, including failing cases.

**Initial audit · Internal dev30 · 18 December 2026**

We exercised a revision in each of the [17 capability families](capabilities.md#authoring-and-native-evidence),
including all six approved brush rules and the eight families in the TypeScript profile.
We found two authoring gaps and several [native limits](#initial-gaps).
The structural inventory still counts emitted syntax. This review makes
claims about particular operations on particular inputs.

## How to review one operation

1. **Specify the change before writing it.** Name the caller, file owner,
   receiver, clock, expected value and what must survive. Read the prose
   rule alongside the inventory. Use an omission, explicit zero, second
   occurrence or competing contribution that distinguishes plausible mistakes.
2. **Try it as a typed caller, then at runtime.** Check the installed
   Python declarations and strict TypeScript. Run the same public calls
   independently of type checking. Distinguish an editable choice from a
   fixed value the writer happens to emit.
3. **Preserve approval.** Capture the drawing, attempt a bad edit, check
   the reason and unchanged state, repair on the same owner and freeze
   again. Check the saved addresses, units, ordering and protected neighbors
   against an independent expectation. Test release where it is offered.
4. **Reopen the saved entry with its assets.** Test the earliest layer
   with enough information. A raw file link may postpone validation.
   Check the native diagnostic on that link and open the repaired project.
5. **Test the result.** Select a discriminating instant and a control
   that bypasses the operation. Compare strict native pictures and repeat a
   request. At a [final key](../../ncf/spec/animation.md), the default
   release can hide the edit. The rim and glass cases explicitly freeze
   the last value. Check numerical evaluation, PCM or live transport
   separately when that is the claim.
6. **Record the first divergence.** Pass means the stated expectation
   held. Fail includes a reproducible missing capability even when its
   diagnostic is tested successfully. Missing means no suitable comparison.
   Skipped means a named check exists but was withheld for a stated
   reason. A dash marks an inapplicable or unreachable stage. Name an
   owner and a next check before promoting a claim.

## First case · performance.inputs

One field carries a delay, a held value and a timed curve. The
[format](../../ncf/spec/performances.md#saved-performances) distinguishes
a parameter from an action and defines time on the source. Use the
[received bird](../../ncf/docs/media/bird-pair/bird-hop.nothing) and
[the six expectations](../../runtime/wg/sdk-harness/behavioral-parity.md#the-two-birds).
The [Python comparison](test_direction.py) runs the [typed TS consumer](../js/test/direction.ts)
and checks both outputs against explicit expected edits. Equality
between writers alone could hide the same mistake twice.

| Case | Pass in both writers | Nothing result |
| --- | --- | --- |
| Discover controls | Read 24 fps, hop, unkeyed blink, range 0–1 and base 0. Changing the input leaves the previous lookup intact. The parent advertises neither child control. | — |
| Delay one copy | Place the same 48 frames twice. Delay only the right hop by 6f. Keep the left link untouched. | Pass. Move both play starts in a separate right drawing to 6f and 30f for comparison. |
| Restore a curve | Reject coincident keys before and after installing the good blink. Release just the curve, then remove the last override. | Pass. Direct weight keys at 0, 8 and 12 match. Only frames 1–11 change. |
| Misspell a control | A checked shot refuses wink. A link preserves the spelling. Clearing it restores the delayed take. | Pass. The unresolved typo fails by name on open. The repaired link opens. |
| Resolve mixed units | Compare 20f then ½ s immediately for a known clock. A file link saves both units unchanged under a 24 fps parent. | Pass. At 48 fps it draws like keys 20 and 24. At 40 the instants coincide. At 24 they reverse. Both bad orders are refused. |
| Release by kind | Give a keyed parameter and the action the same name. Keep the delay through a hold and release. Clear the delay without clearing zero. | Pass. Holding zero opens the eye. Releasing restores its keys. Duplicate holds and duplicate delays fail separately. |
| Precision | Follow 12f with ½ s − 10⁻³⁰ s, exactly ½ s or ½ s + 10⁻³⁰ s. | Pass. Only the later value opens. The eye is open at 12 and closed at 13. [Motion](../../ncf/shared/motion/tests/evaluation.rs) also checks saved and supplied inputs below frame resolution. |

The checked Python shot uses a frozen child with the same parameter and
rate. TypeScript can also construct a shot from the received bytes. Both
raw-link paths use the received artwork. The eight valid takes per writer
use separate left and right drawings with no performance as their controls.
Compare every frame 0–47 plus 8, 0, 8. A half-frame or sub-frame claim
requires additional evidence beyond these PNGs.

## Family results

Read each row as **pass** for the public call, saved edit, refusal and
retry, Nothing admission and selected picture comparison. Typing passed
except for the Python cross-unit play. The TS lettering row covers
spaces. The [exceptions](#initial-gaps) give the failed typing and tab
results by stage. A frame match covers the selected picture only.

Case names identify `test_<module>.py` and `test_<method>` in
[scenes](test_scenes.py), [ink](test_ink.py), [rigs](test_rigs.py) and
[direction](test_direction.py). [Station and Lucky Cats](test_films.py)
run both writers against [the same film revisions](../js/test/films.ts).
The [board](../js/test/board.ts) covers
the narrower TS operations described below. Outside follows the [writer profiles](capabilities.md).
[The registry check](test_matrix.py) requires every family and case to
remain accounted for when either list changes.

| Family | Python cases | TypeScript case | Selected edit and picture control |
| --- | --- | --- | --- |
| Scene | scenes.scene films.ticket | scenes.board films.ticket | Move a nested lamp in an unsized child at 30000/1001. Direct open needs dimensions. The sized parent matches a lamp at (18, 24). TS retries invalid nested opacity. After shortening the train trip, the ticket follows it to x = 970 or moves with the map from x = 840 to 860. |
| Geometry | scenes.geometry | scenes.board | Refuse a point list that would strand a vertex. The attached dot follows the detour to (80, 60). TS rejects a negative corner radius and draws the rounded sign. |
| Paint | ink.paint | scenes.board | Move only the rim's second stop to .75 at 8. Compare a literal stop with the face still moving. TS refuses short hex and retains the paper RGBA. |
| Ink | ink.tonal ink.width_profile ink.protected_ends ink.extra_lap ink.progressive ink.scatter retakes.brush_spacing | Outside | Check all six rules below. |
| Lettering | scenes.lettering retakes.sent_edges | scenes.board | Revise only the 6f color key. Python literal tabs match four spaces per tab. The repaired TS sign uses spaces. |
| View | scenes.view | shaders.same_files | Refuse a camera from another drawing with the same ID. Frame 12 matches the opening wide shot. The TS camera holds still and saves what Python saves. |
| Effects | ink.effects shaders.same_files shaders.same_refusals | shaders.same_files shaders.same_refusals | Hold backdrop sigma at zero at 8. Compare literal zero with the source blur and shadow intact. Revise the last key of a [shader's control](test_shaders.py) after both writers refuse a color there. Both save the same steps for a group, a link, a shot and a camera, and refuse the same files and names. |
| Coverage | ink.coverage | Outside | Reject a duplicate clip. Hold luminance at 8 against a literal luminance mask while retaining the inverted mesh clip. |
| Tracks | scenes.tracks first_cut.midpoint first_cut.protected_capture first_cut.another_revision first_cut.incomplete_evidence | scenes.board | Preserve explicit repeat one and omitted repeat. Reject ambiguous and wrong-unit edits. Revise the retained ¼ s key. The train reaches x = 60 and the TS sign x = 156 at 6. Check both [moving-light takes](first_cut.py) against the [guide observations](../docs/examples/first-cut/expected.json). The [shared verifier](verify_example.py) requires both writers and the right frame addresses for each revision. |
| Actions | scenes.actions scenes.actions_cross_unit_start two_hops.timing two_hops.protected_take | scenes.board | Repair a frozen second play with explicit zero fade. Frame 36 matches the first pulse at 6. Retime a separate departure to 5/4 s then ½ s and compare both midpoints. See the type failure below. |
| Placement | scenes.placement station.return_trip station.cut_points retakes.handoff_source_windows | scenes.board | Refuse an empty crop. Parent 6 maps to child 7 at 48 fps. Exclude 18 and preserve the return. In the TS cut frame 8 matches board 6 at 24 fps. Both [Station cuts](station.py) preserve the return at frame 32 after a rejected replacement and retry. |
| Direction | direction.discovery direction.known_clock direction.saved_inputs bird_pair.independent_uses bird_pair.source_preserved films.wave | direction.saved_inputs films.wave | Local controls, independent overrides and precise time ordering. Remove 14 nonzero delays across 15 middle placements. All paws rise at frame 54. Preserve frames 6, 39, 40, 95, 96 and 110. |
| Morphs | rigs.morphs peach.each_eye_pose_matters peach.same_mistimed_blink_in_both_projects peach.eyes_match_but_smile_lost_its_target | Outside | Change only the halfway horizontal radius. At 6 the eye matches a plain ellipse with radii 7 and 11. [Peach](peach.py) preserves the blink at 14 and recovery at 66. Compare both eyes against static controls at 55. |
| Deformation | rigs.deformation | Outside | Reject a foreign bone and bad final weights. At 6 the handle moves up two and the tip four. A morph can collapse the rest map after freezing. Nothing names the bone. Restoring .5 scale recovers the same curve. |
| Constraints | rigs.constraints retakes.gentle_target | Outside | Edit the catch's local mix at 8. Compare scene frame 20 with constant .75 IK and the same angle correction. |
| Response | rigs.response | Outside | Reject duplicate reset times across units. Only the spring output leaves discovery. At reset 12 the dot returns to its resting position. |
| Poses | rigs.poses | Outside | Keep an ordered highlight in the composite after a failed relink. With zero fade, frame 12 matches the lid plus the highlight drawn directly. |

The TS sign at 6 also matches an independently drawn static Python sign
at x = 156 with opacity .7 and a gold number. Its output uses four spaces
where the control uses a tab. This exercises group, geometry, paint, copy,
overlapping tracks and the bound pulse together. The placement comparison
uses its own source. Neither comparison claims TS support for the wider
Python edits.

### Six Level 2 brush rules

Each [rule](../../ncf/spec/README.md#level-2) passed the stages above.
The first compares the [tonal fixture](../../ncf/conformance/brush-strokes/tonal/01-tone.nothing)
with the chosen ink. The others compare the edited frame 8 with a
literal field, retaining any other active animation. These comparisons
isolate the edit. The [format picture tests](../python/parity/test_pictures.py)
also exercise interactions between the rules.

| Rule | Refuse, then repair | Protect |
| --- | --- | --- |
| Tonal artwork | Absolute path, then relative PNG | Red paint with alpha supplied by the tip |
| Width profile | Negative width, then .5 and 1 | Stroke owner and PNG artwork |
| Protected ends | Negative end, then 0 and 20 | Asymmetry and the same bristles |
| Extra lap | Infinite end, then 1.25 | Closed path and continuation past the seam |
| Progressive reveal | Incompatible scatter, then stretch-progressive | Moving trim and protected tip |
| Scatter | 2³², then 2³² − 1 | Independent phase motion and size variation |

## Initial gaps

**SDK exceptions at dev30.** The passing suite included these documented
limitations. The dev31 tests below require the corrected behavior.

| Reproducer | Types | Call | Save | Recovery | Open | Picture | Owner and next check |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Python · scenes.actions_cross_unit_start | Fail | Pass | Pass | Pass | Pass | Pass | Python typing, medium. From `play(start=24)`, both `retime(start=seconds(5, 4))` and assigning `start = seconds(1, 2)` are rejected by strict mypy. Remove the two narrow ignores and require both spellings to type-check while retaining bad-time refusals. |
| TS · scenes.board · literal tab | Pass | Fail | — | Pass with spaces | — | — | JS text validation, medium. Both `text` and `span` reject a tab. Accept the [NCF character](../../ncf/spec/text.md), preserve it through serialization and test four-space layout without relaxing line-break rejection. |

Strict mypy reports `arg-type` and `assignment` without the two ignores.
Its unused-ignore check detects a newly accepted write. The JS consumer
expects the current refusal. Its space substitution recovers layout
but cannot preserve the original character. Separately, [collection
tests](../python/harness/test_route.py) still check the documented
list-or-tuple boundary at runtime. A broad sequence annotation alone
cannot establish acceptance of a particular container.

**Native and format exceptions.** The [native limits](capabilities.md#native-limits-and-obligations)
retain the original cases. Priority follows crash risk, incorrect output,
then explicit refusal. Keep legal NCF expressible in the writers.

| Operation | Open | Evaluation, picture or mix | Owner, severity and next comparison |
| --- | --- | --- | --- |
| [Nine-stop ramp](../../runtime/wg/sdk-harness/authoring-playback.md#the-nine-stop-ramp) | Pass on record | Fail on record. Skipped in this run because the isolated Metal process previously crashed. | Nothing GPU painter, critical. Reproduce in a separate process with a bounded failure and compare the plateau against eight stops and CPU. Only safe controls run in the suite. |
| [Diamond key](../python/harness/graphics_limits.py) | Pass | Fail at frame 2 | Nothing paint, high. Match a defined diamond while retaining the moving left tile. Replacing the key restores rendering. |
| [Clipped backdrop](../python/harness/graphics_limits.py) | Fail | — | Nothing compositing, high. Compare the intended glass with a local mask. Adding isolation can erase the blur. |
| [Animated gain with active sound](../python/parity/test_audio.py) | Fail | — | Nothing audio, high. Compare affected PCM with a sample-aligned ramp and retain the other voice. Static gain is a separate pass. |
| [Compound alignment](../python/harness/graphics_limits.py) | Pass | Fail to draw. Missing agreed interior for the compound case. | NCF graphics then Nothing, medium. Settle the hole rule before choosing expected pixels. Simple inside and outside pass in Nothing. |

An absent sampled vertex at 11, an unsized root and a singular rest map
are **passing diagnostics**. Each has a repaired or neighboring valid
result. The [host overwrite case](../../runtime/wg/sdk-harness/delivery-review.md#which-replacement-wins)
was **skipped** here because it changes external files and exercises
host reload outside the selected NCF operations. The recorded cold seek
failure remains with Nothing media replacement. Keep distinct staged paths.

### Evidence boundaries

- **Numerical evaluation.** Pass for [exact parameter order](../../ncf/shared/motion/tests/evaluation.rs)
  and the [two spring histories](../python/experiments/swing_pair/tests.rs).
  The placement time calculation also passes in the writer. Direct
  intermediate values for the other new files are **missing**. For an
  evaluator claim, NCF motion should first compare the revised IK mix
  and the solved tip before painting. Medium priority for such a claim.
- **PCM and transport.** Pass for the [nested PCM windows and backdrop
  playback versus direct seek](../../runtime/engine/tests/ncf_cutover.rs).
  These are separate native fixtures. Live transport of the new edits
  is **missing**. Nothing playback should compare an advancing cut with a
  cold seek on the same revised child before making that claim. Medium
  priority. A strict frame batch exercises neither real-time scheduling
  nor audio playback.
- **Scope.** Unselected combinations, other painters and platform
  equivalence remain unmeasured. A new grammar, default, operation or
  evidence source needs review even when structural counts stay fixed.

## Reproduction record

[Run the checks](README.md#check-semantic-edits) against the current
checkout. The original private run used NCF 0.9.0, CPython 3.13.11 with the
0.9.9.dev30 wheel (SHA-256 prefix `4b93bdec5554`), mypy 1.18.2,
Node 24.14.0, TypeScript 7.0.2, libnothing 0.9.9-dev.30 and release
Nothing (`ed1675bc03c3`) on Apple silicon.

The 31 shared tests passed portably on CPython 3.11–3.15 and with
admission and strict pictures on 3.13 using both release and debug
(`b4df41d2a8ca`) Nothing. That count includes five matrix checks. The
73 Python parity tests, 79 [development harness](../python/harness/README.md)
cases with pictures and preview, two swing tests, 25 Nothing cutover tests
and the exact parameter timing test passed separately.

The local [18-case comparison](../../runtime/wg/sdk-harness/behavioral-parity.md)
was also repeated with the installed dev30 packages. Birds and exact
retiming used 331 strict requests, Station and Lucky Cats 1,136, and the
same-name override case 800. The separate early, equal and later checks agreed in both writers.
Those private production runs supplement the portable checks. They are
not required inputs to CI. Keep [production regression and independent
validation](../../runtime/wg/sdk-harness/milestones.md#next-decisions) separate.

## Regression results

**18 December 2026 · Private dev31.** Keep the [writer profiles](capabilities.md).
These changes use existing NCF 0.9.0 syntax. A successful frame covers
the tested painter, operations and inputs. The standalone previewer
retains its own limits.

### Start with the crash

We reran the [original input](../../runtime/wg/sdk-harness/authoring-playback.md#the-nine-stop-ramp)
in a separate release process on Apple silicon. CPU nine and GPU eight
passed. Metal nine logged a shader validation error and exited on SIGSEGV
without a receipt. Skia counts implicit end stops before choosing its
Graphite storage-buffer path above eight stops. The pinned validator
rejects that path's storage pointer argument.

The [earlier painter](../../archive/cutover.md#retrieve-the-original-records)
(`7db5728a1b7f57d76cdf1247d59822c109eb2928:runtime/engine/src/render/ncf/paint/ramp.rs`)
searched an ordered table for long GPU ramps. It stored the actual offsets
and straight colors, interpolated between neighbors and premultiplied once.
The CPU and short ramps kept Skia interpolation. The SDK adds no stop cap.
[Nothing's own painter](../../runtime/engine/paint/README.md) has replaced
both. It searches such a table for every ramp.

The same nine-stop drawing produced a strict Metal receipt. Both halves
matched all 128 calculated samples, CPU nine and GPU eight. Four
antialiased edge pixels differed from GPU eight by one channel level.
Keep this [plateau](../python/harness/graphics_limits.py) and the
[isolated native test](../../runtime/engine/tests/ncf_cutover.rs) together.
The latter checks visible stops, padding, transparency, coincident
offsets and sweep direction. A 1,026-stop ramp places two stops just
1/4096 apart across a table row boundary. Both painters produced
purple at the midpoint. The receipt must identify the requested painter.

### Repeat the edits

| Operation | Result and regression |
| --- | --- |
| [Diamond key](../python/harness/graphics_limits.py) | Pass. Frame 2 matches the static diamond. Recover from an invalid edit, replace just that key, seek backward and preserve the left tile. Native samples check both radii in local coordinates. |
| [Glass](../../runtime/engine/src/render/ncf/filter.rs) | Pass. A moving stripe beyond the clip affects the blur. Gate the combined result once by coverage, mask and opacity. Test the clipped owner and a pass-through parent against a local mask. |
| [Sequence gain](../../runtime/engine/src/project/ncf_audio.rs) | Pass. At each of 24,000 sample frames in each of two mixes, compare both channels against the nested parent clocks, second use, release and unaffected voice. Compare waveform peaks as well. The [track tests](../../runtime/format/src/ncf/sample/gain.rs) cover repeats, overlays and sub-float timing. Keep the [WAV, sample grid and rig limits](../../runtime/format/spec/project-format.md). Movies with sound still require a static mute. |
| [Revised IK](../../runtime/engine/tests/ncf_cutover.rs) | Pass for this child. At source frame 20, check the selected mix (.5 then .75) and solved tip against the angle calculation. Compare the advancing cut with an independent cold seek for each edit. Other sampled pictures alone carry no numerical or transport claim. |
| [Python play](test_scenes.py) | Pass. Both `retime(start=seconds(5, 4))` and assignment of `seconds(1, 2)` after frame 24 type-check. Invalid edits leave the drawing intact. A read now exposes either unit. Narrow to `int` before frame arithmetic. |
| [TypeScript board](../js/test/board.ts) | Pass. Text and span preserve literal tabs. At 6 the revised sign matches the Python control with four spaces per tab. Line breaks and tabs in a font attribute still fail before insertion. |

**Compound strokes · Nothing trial.** For all-closed subpaths use the
[sampled interior](../../runtime/docs/tests.md) and the trimmed stroke band.
An even-odd hole and a same-winding nonzero interior give different
results. Wholly open paths stay centered. Mixed paths require center.
[NCF](../../ncf/spec/graphics.md#paint) explicitly leaves multi-contour
alignment open. Keep this outside a cross-reader support claim until
the format owner settles the rule and conformance cases.

### Verification

We used the [shared checks](README.md#check-semantic-edits), the
[development harness](../python/harness/README.md) with motion, pictures
and preview, and [native checks](../../runtime/docs/tests.md). SHA-256 prefixes
were `44f1e97b7177` for the wheel, `fee5d4f3c3fb` for the npm archive and
`04e01d6de62f` for release Nothing. The matrix still counted 747 Python L1,
26 L2 and 104 TS L1 observations.

- CPython 3.11–3.15 each passed 301 package, 39 portable harness,
  31 shared and four paired tests. The packed JS consumer passed 28
  tests. Strict Python and TS checks passed.
- CPython 3.13 on Metal passed 31 shared and 73 Python parity tests,
  45 native examples from the unpacked source distribution, 79 harness
  cases and two swing tests. All six graphics cases also
  passed with the CPU painter. Native runs passed 79 format, 211
  selected engine and 27 cutover tests. The isolated Metal allocation
  probe passed separately.
- The installed writers repeated all [18 paired cases](../../runtime/wg/sdk-harness/behavioral-parity.md)
  with 331, 1,136 and 800 strict frame requests. The additional precision
  probe rejected early and equal keys in both files. The later key
  opened, closed the right eye at 13 and left the other copy untouched.
  Seeking back to 12 reopened the eye. See the separate [production
  regressions](../../runtime/wg/sdk-harness/production-regression.md).
