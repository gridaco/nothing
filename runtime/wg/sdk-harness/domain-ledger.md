# Domain ledger for libnothing

[Full inventory](inventory.md) · [Growth doctrine](domains.md) · [First promotion review](promotion-01.md) · [Experiments](domain-trial-01.md) · [Job index](README.md)

Start with the words people use in production. The register groups them
by the operation that must hold through a change. An owner is a first
guess about responsibility. A term can be here without any proposed API.
The [decisions](#decisions-by-id) distinguish proposed scope from
provisional approval for internal trials. See the [contract review](reconciliation-01.md)
for the first five and the [M9 audit](completeness.md) for the route an
author can actually use. No public API is ratified here.

The [M14F review](promotion-review.md#decisions-by-job) applies the
six questions to every decision through D64, including the unchanged
trials. D01 covers two terms. D52–D64 give existing terms their first
disposition. The evidence column still records the original demonstration.

## Register

**Shown** means the linked experiment demonstrated the stated promise
under its conditions. **Partial** covers a narrower observation.
**None** means there is no demonstration here. These marks say nothing
about support in a released SDK. A dash in Decision means no review yet.

| Term | Promise | Operation | Owner | Evidence | Decision |
| --- | --- | --- | --- | --- | --- |
| Hard cut / straight cut | Adjacent shots meet at one exclusive end after a duration change | Placement | Library | [Shown](editorial-timing.md#rebuild-the-chapters) | [D01 Local](#d01) |
| Chapter marker | Recompute the chapter start from shot lengths after a trim | Placement | Library | [Shown](editorial-timing.md#rebuild-the-chapters) | [D01 Local](#d01) |
| Slip edit | Move the source in-point while keeping the placement interval fixed | Placement | SDK | [Shown](placement-time.md#the-return-trip) | [D12 Adopt](#d12) |
| Animate on twos / shoot on twos | Hold a subject in pairs while the pan continues on every frame | Sampling | Library | [Shown](film-animation.md#who-starts-a-new-pair) | [D02 Local](#d02) |
| Cover frame | Request a late still from an independent source without running the lead-in | Sampling | SDK | [Shown](trial-01.md#what-ran-on-a-seek) | [D52 Adopt](#d52) |
| Progress meter | A width edit moves the right-edge pointer and leaves the starting pin still | Attachment | Project | [Shown](trial-01.md#what-a-recipient-could-change) | [D03 Local](#d03) |
| Mesh pin | Keep a token touching a repainted surface without losing swing | Attachment | Library | [Partial](received-artwork.md#repair-after-another-edit) | [D21 Investigate](#d21) |
| Pose grid | Move a column in a received rig without losing corrections or parts | Revision | Library | [Shown](received-artwork.md#repair-after-another-edit) | [D04 Investigate](#d04) |
| Kinetic typography | Change a word and delay its entrance while keeping its exit | Timing | Library | [Shown](film-animation.md#delay-an-entrance) | [D05 Local](#d05) |
| Editable bar chart | Deliver each bar, name and count as independently editable elements | Construction | Project | [Partial](round-01/review.md#what-ran-besides-the-two-reserved-jobs) | [D06 Local](#d06) |
| Plate replacement | An incomplete numbered take leaves both previous trims usable | Revision | Producer | [Shown](producer-handoff.md#losing-a-file) | [D07 Local](#d07) |
| Project delivery | Move all supplied files, reopen every intended entry point and detect an incomplete or altered handoff | Construction | Library | [Shown](delivery-review.md#m13e-results) | [D48 Adopt](#d48) |
| Take approval | A late result cannot replace a newer approved take | Acceptance | Host | [Shown](../../../sdk/python/experiments/replacement/README.md#watch-the-change) | [D08 Redirect](#d08) |
| Motion inspection | Read a placed angle with its pre-cut history on a cold seek | Measurement | Evaluator | [Shown](native-evaluation.md#which-angle) | [D30 Redirect](#d30) |
| Reading pause | Restore a removed pause while keeping the source overlay | Revision | Library | [Shown](round-01/review.md#h01--a-mask-for-analysis-can-disappear-at-delivery) | [D53 Local](#d53) |
| View quilt | Pack each moment separately with the required view order | Construction | Producer | [Shown](round-01/review.md#h02--an-index-is-meaningful-in-its-own-dimension) | [D54 Local](#d54) |
| Match cut | Decide whether two silhouettes still read as a match after reframing | Unclassified | Project | None | [D55 Retire](#d55) |
| Find uses / source usage | Report every occurrence of an exact source time, including nested paths after a slip | Placement | Library | [Shown](editorial-timing.md#find-the-affected-pictures) | [D09 Local](#d09) |
| Bake a drawing sequence | Deliver one drawing per sampled frame and retain a cover from the same revision | Construction | Producer | [Shown](delivery-review.md#retry-a-producer) | [D10 Retire](#d10) |
| Stagger | Offset a series of starts while keeping the specified exit fixed | Timing | Library | [Partial](promotion-01.md#stagger) | [D11 Local](#d11) |
| Loop | Return from the last sample to the first without a duplicate endpoint | Sampling | Library | [Shown](trial-01.md#what-ran-on-a-seek) | [D16 Local](#d16) |
| Still export | Supply a single transparent image without setting up a film | Construction | Producer | [Shown](round-01/review.md#what-ran-besides-the-two-reserved-jobs) | [D56 Local](#d56) |
| Shared definition edit | Recolor every use while preserving other changes and rejecting a stale write | Revision | Host | [Shown](sources.md#s05) | [D57 Adopt](#d57) |
| Make independent | Separate the return appearance so later geometry edits stay local | Revision | Library | [Shown](received-artwork.md#isolate-the-return) | [D19 Investigate](#d19) |
| Instance override | Keep a local label adjustment through reorder and flag it on permanent removal | Revision | Library | [Partial](station.md#what-ran) | [D18 Local](#d18) |
| Batch delivery | Correct one recipient by ID without replacing any other movie | Construction | Producer | [Partial](station.md#what-ran) | [D24 Local](#d24) |
| Sequence preflight | Detect a missing numbered input even when no cut would display it | Acceptance | Producer | [Shown](producer-handoff.md#losing-a-file) | [D17 Local](#d17) |
| Frame rate conversion | Resolve the intended source picture at each instant on a different film grid | Sampling | Evaluator | [Shown](producer-handoff.md#which-picture-plays) | [D58 Retire](#d58) |
| Ripple trim | Change a shot's length and move only the selected downstream placements | Placement | Project | [Shown](editorial-timing.md#move-only-the-followers) | [D51 Local](#d51) |
| Retime | Shorten an approach while keeping its final hold and unrelated tracks intact | Timing | Library | [Shown](editorial-timing.md#preserve-the-arrival) | [D14 Local](#d14) |
| Freeze frame | Keep one selected source instant on screen for an explicit interval | Sampling | Library | [Partial](film-animation.md#what-stays-still) | [D15 Local](#d15) |
| Clip marker | Project a source annotation onto the parent ruler and hide it outside the trim | Placement | Library | [Shown](station.md#what-ran) | [D13 Local](#d13) |
| Follow a path | Keep a tip on the edited contour at its chosen distance and tangent | Attachment | Format | [Shown](film-animation.md#distance-or-progress) | [D59 Adopt](#d59) |
| Draw-on / write-on | Reveal an editable path and keep the advancing tip registered after a reroute | Timing | Library | [Shown](film-animation.md#what-survived-the-edit) | [D20 Retire](#d20) |
| Vertex progress | Keep two visits to the same waypoint on their own cues after a reroute | Measurement | Library | [Shown](measurement.md#back-to-the-dock) | [D49 Adopt](#d49) |
| Editable text | Reopen the copy as text and change it without rebuilding the surrounding drawing | Construction | SDK | [Shown](../../../sdk/python/experiments/station/README.md#change-the-sign-without-moving-letters-by-hand) | [D60 Adopt](#d60) |
| Source text | Switch the copy of a line or a single span on an exact frame | Timing | Format | [Shown](film-animation.md#change-copy-in-place) | [D40 Adopt](#d40) |
| Animated type size | Grow one word and release it to the current size of its line | Timing | Format | [Shown](film-animation.md#give-one-word-room) | [D41 Adopt](#d41) |
| Text selectors | Give each cluster or word a movable group at its measured position | Construction | Library | [Shown](film-animation.md#select-the-pieces) | [D42 Trial](#d42) |
| Text on a path | Refit a name to the same moving arc and keep each piece facing the tangent | Attachment | Library | [Shown](film-animation.md#rename-the-record) | [D43 Trial](#d43) |
| Caption cue | Change a page break while retaining the word times and original copy | Timing | Library | [Shown](library-helpers.md#two-cuts-of-one-announcement) | [D22 Trial](#d22) |
| Camera cut | Change active view while keeping the subject's animation continuous | Timing | Format | [Shown](film-animation.md#camera-and-framing) | [D37 Adopt](#d37) |
| Push-in | Reframe a second subject using only camera center and zoom keys | Revision | Project | [Shown](film-animation.md#what-the-edits-changed) | [D38 Local](#d38) |
| Backdrop refraction | Bend the background through a foreground edge while leaving the title sharp | Construction | Evaluator | None | [D61 Redirect](#d61) |
| Coalescence | Join the rims when two glass shapes touch without doubling their common edge | Construction | Evaluator | [Shown](foundation.md#when-two-windows-touch) | [D62 Local](#d62) |
| Range render | Request a subrange of an identified revision and account for each delivered sample | Sampling | Evaluator | [Partial](evidence.md#six-requests-four-paths) | [D63 Redirect](#d63) |
| Cancel a replacement | Stop new work without invalidating the previously approved export | Acceptance | Host | [Shown](../../../sdk/python/experiments/replacement/README.md#watch-the-change) | [D64 Redirect](#d64) |
| Track matte / alpha matte / luma matte | Follow the time and transform of one arbitrary placed layer across separate owners | Attachment | Evaluator | [Partial](film-animation.md#where-a-placed-layer-still-differs) | [D23 Redirect](#d23) |
| Group mask | Apply one moving opening to an assembled stack, including overlaps | Construction | Evaluator | [Shown](film-animation.md#cover-the-stack-once) | [D46 Trial](#d46) |
| Shared matte source | Revise one alpha or luminance source for two groups with independent in-points | Placement | Format | [Shown](film-animation.md#share-the-matte-artwork) | [D47 Trial](#d47) |
| Text measurement | Read a line’s advance and cluster starts in the chosen entry’s fonts, including trailing spaces | Measurement | Evaluator | [Shown](inspection.md#will-the-label-fit) | [D25 Adopt](#d25) |
| Visibility interval | Show a fading child on an exact interval without moving its clock | Timing | Library | [Shown](library-helpers.md#last-train) | [D26 Trial](#d26) |
| Relative timing | Move a click, approach and pullback together by one second | Timing | Library | [Shown](five-edits.md#relative-timing-and-easing) | [D27 Local](#d27) |
| Following a target | Keep a cursor on a button moved independently in a saved drawing | Attachment | Format | [Shown](received-artwork.md#keep-the-cursor-on-the-button) | [D28 Local](#d28) |
| Easing | Preserve pose endpoints in an editable approximation of smoothstep | Construction | Library | [Shown](five-edits.md#relative-timing-and-easing) | [D29 Local](#d29) |
| Parallel and sequential animation | Follow the last action to finish when durations change and preserve an unrelated exit | Timing | Library | [Shown](library-helpers.md#what-the-deadline-checks) | [D31 Trial](#d31) |
| Spring animation | Retarget a moving spring without a jump in position or velocity | Sampling | Producer | [Shown](film-toolkit.md#a-moving-card) | [D32 Local](#d32) |
| Cross dissolve | Center the transition on a cut and report missing source handles | Placement | Library | [Shown](film-animation.md#keep-the-cut-fixed) | [D33 Trial](#d33) |
| Picture-in-picture | Switch a moving shot into an inset without restarting either source | Placement | Library | [Shown](film-animation.md#reuse-one-source-in-two-layouts) | [D39 Local](#d39) |
| Character performance | Retime one play in a received drawing and preserve the other play and the march | Revision | Library | [Shown](film-animation.md#select-the-second-wave) | [D34 Local](#d34) |
| Action / Play | Place one set of local gesture tracks twice at different speeds while the character keeps moving | Placement | Format | [Shown](film-animation.md#play-a-shared-gesture) | [D44 Adopt](#d44) |
| Saved performance | Delay every play of one gesture on one copy while both copies keep the same source and in-point | Timing | Format | [Shown](film-animation.md#direct-one-copy) | [D45 Adopt](#d45) |
| Parameter and action discovery | List a drawing’s own controls before directing a copy, excluding computed outputs | Declaration | SDK | [Shown](inspection.md#what-can-this-bird-do) | [D50 Adopt](#d50) |
| Exposure sheet | Vary the hold for one drawing while the background advances on every frame | Sampling | Library | [Shown](library-helpers.md#which-drawing-resumes) | [D35 Trial](#d35) |
| Procedural variation | Insert a particle without disturbing existing trajectories at the same seed and time | Sampling | Producer | [Shown](film-animation.md#stable-procedural-variation) | [D36 Local](#d36) |

### Scope of the expansion

The first pass had 16 rows. The next pass draws from [J01–J15](jobs.md),
the [films](../../examples/README.md), [timeline markers](../../../timeline/spec/README.md#timeline-markers),
[caption segmentation](../research/video-editor/domain-apis.md#what-does-the-library-return)
and the [glass study](../research/video-editor/ledger.md#titles-over-footage-mattes-and-graphic-finishes).
Retime and freeze frame are proposed contrasts to trimming and holding
on twos. A row without evidence describes a desired check, even when
the format already has a related feature.

The original slip row combined an editorial change with finding source
uses. The lookup check and its [original evidence](sources.md#s12)
continue under D09. The slip itself has a separate row. The original
classification review below concerns the initial 16 only.

The [ring review](rings.md#dispositions) compares the original five
trials with sixteen candidates. D04, D05 and D07 retain their existing
questions and refer to narrower calculations in that review. The new
SDK check for track mattes shares a production heading. That review
covered 88 headings. See the [control runs](station.md#what-ran) for the limits
of the added evidence. All Ring 3 decisions concern design only.

The [five edits](five-edits.md) added five headings. A second reader
classified the promises independently against the operation definitions.
They proposed the SDK for visibility. The existing opacity track and a
fresh group suffice, so the register assigns that policy to a library.
Easing constructs keys here. Revising keys in received artwork would put
the preservation requirement under revision.

The [M5 review](film-animation.md#ten-families) adds six distinct
promises. A second reader classified all ten briefs from the operation
definitions alone. The reader classified the arrow as an attachment.
Keep that under “Follow a path” and the separate pairing of trim and
progress keys under [D20](#d20). The original spring brief
assumed a library owned the function. For an existing simulation, only
the evaluator may know the prior state. Dissolve coverage is placement,
while the blend is a separate construction question. Keeping a matte
shared also requires a reference the format can express. The agent review
supplies classification evidence only.

The [M5H review](film-animation.md#compositing-and-mattes) split D23
by what needs to follow an edit. A second reader identified construction
for the stack and attachment for a placed layer. For shared artwork
they saw both attachment to the file and placement of its contents.
D47 uses Placement because two independent clocks must survive the
revision. D23 retains the separate relationship to a placed layer.

The [Stellar Parallax retake](stellar-parallax.md) supplied one production
across several existing decisions. The [six decisions](stellar-parallax.md#six-decisions)
separate SDK access to project rows and spatial cameras from the film's
timing, path and caption recipes. The revisions add evidence without
promoting a tool or establishing independent artist adoption.

The [delivery trial](delivery.md) adds D48. A complete folder can still
contain a stale take, and one approved take can travel in an incomplete
folder. Construction of the delivery and acceptance of a revision can
fail independently. The original film and replacement count as one origin.

The [coordination trial](coordinated-motion.md) separates D49 from D20.
An advancing stroke can stay aligned with a moving mark and arrive at
the wrong waypoint. Measure progress from the supplied polyline. The film
retains the choice of vertex, time and easing.

[PIP!](pip.md) supplies a second production. The independent retail
revision and three cuts count once. The booked spot kept the original
art while the master and display shared a new performance. The
[six decisions](pip.md#six-decisions) keep campaign policy local and
reopen project-bound text measurement under [D25](#d25).

The [M5J reconciliation](film-toolkit.md) reviews the film trials
against both productions. [Regular pairs](#d02), [stagger](#d11) and
[the moving card](#d32) stay with the author. The card uses a known
analytic producer. The [six decisions](film-toolkit.md#six-decisions)
also cover the unchanged dispositions. Retakes from the same scripts
count once. No shared operation is promoted.

## Operations

Use these as working distinctions in this register. Global archetypes and
their implementations have a [separate design record](../archetypes.md).
The last column gives
a counterexample to filing by visual similarity. A missing category can
be useful evidence. Leave the match cut unclassified while the requested
judgment belongs to the director.

| Operation | What goes in and what must come out | Nearby distinction |
| --- | --- | --- |
| Placement | Map intervals between parent and source clocks in either direction | A marker computed from the schedule has no persistent attachment. |
| Sampling | A local instant selects a value under a declared seek policy | A second request need not reuse work. |
| Timing | A change to a cue updates only its intended interval or keys | Scheduling a shape's entrance need not move a cut. |
| Attachment | A relationship carries the follower through a change | Copying a coordinate preserves just one position. |
| Construction | New data becomes usable parts or an assembled result | Producing editable text differs from revising someone else's existing text. |
| Revision | Existing work and an intended change yield a candidate preserving unrelated work | Preparing a candidate confers no right to accept it. |
| Acceptance | An authorized decision selects the active revision | Arrival order cannot infer approval. |
| Declaration | List the named members of a specified kind on one document revision, with their authored properties | A camera can be declared without ever being selected. A reference does not redeclare its source's inputs. |
| Measurement | Derive a quantity in stated units from the supplied subject and context, including occurrence and time when relevant | A line can have an advance before placement. Seeing motion cannot establish its numerical angle. |

The owner names the smallest party that could keep the promise. **Project**
owns a production's choices, **Library** a reusable domain policy, **Producer**
the supplied material, **SDK** a shared public operation, **Format** portable
meaning, **Evaluator** a native answer and **Host** the active film.
Use **Open** when responsibility is unclear.

**Classification review · 15 December 2026.** A second coding agent saw
the promises and operation definitions without the initial filing. Five
of sixteen readings differed. A marker could be a live attachment.
A reverse lookup and a cold seek had no obvious home. Moving a pose
column sounded like interchange. The chart sounded like a patch to an
existing file. We clarified those five cases above. No second pass has
measured whether the changes resolve the disagreement.

**Classification review · 17 December 2026.** A second reader also
left [D50](#d50) unclassified. A declaration belongs to a revision.
It needs neither a timed occurrence nor a proposed edit. Keep this
gap visible until another subject warrants a common operation.

**Classification review · 18 December 2026.** [M11](foundation.md#what-is-declared)
tested drawing controls, dormant cameras and cues hidden by a parent trim.
Listing the owner's declarations can change without changing any
sample. The shown sample can change without changing the list. File
D50 under Declaration and keep the separate layout, progress and solved
motion questions under Measurement. The [foundation](../ring-1.md#p13)
does not require a common API for these different documents.

## How to update this file

1. Start with a term, putting aliases in the same cell separated by ` / `.
   Check the [production ledger](../research/video-editor/ledger.md) for
   the technique's definition. Add a decision only when there is a question
   about responsibility. Reuse an ID when another domain
   needs the same guarantee. Split if one outcome can pass while the other
   fails. Allocate the next unused D number. Keep old IDs as links after
   a split, merge or replacement. A replacement names its predecessor.
2. The person bringing evidence updates the index and appends a dated
   decision under the ID in the same change. Include the source and job
   revision, alternative, result, reason and a concrete reopening test.
   Link attempts instead of copying jobs. Count related origins once.
3. The reviewer records the [six SDK decisions](design.md#six-decisions-for-every-proposal)
   here or in a linked attempt. Check the smallest owner against the [doctrine](domains.md)
   and the [job verdicts](doctrine.md#compare-fairly). Evidence can improve
   while a candidate stays local. Link implementation and support decisions
   to the owner. Keep actionable tasks in the [backlog](../todos/README.md).
4. From `runtime/` with Python 3.11+, run
   [`python3 wg/sdk-harness/check_ledger.py`](check_ledger.py). It checks
   the vocabulary, evidence links, decision records, combined
   [inventory](inventory.md) and [foundation coverage](../ring-0.md#coverage-and-residual-cases).
   After changing either ledger, use
   `python3 wg/sdk-harness/check_ledger.py --write-index` to refresh
   the view. For a changed heading, supply the distinguishing edit in
   the [case index](../archetype-index.md) with the rules, operations,
   route and limit. Review the group totals and rule lists.
   Only the inventory is generated. A reviewer must
   still read the evidence. After adding a new domain, have a second
   reader classify its terms from the operation definitions alone. Record
   disagreements. Add an operation only when a distinct rule can fail
   across subjects and existing operations cannot describe it.

**Investigate** means the guarantee is still in question. **Trial** means
an isolated implementation is being compared. **Local** retains the
recipe or outside tool. **Redirect** names the authority required.
**Adopt** requires an owning contract and tests. **Retire** records a
successor or a reason to stop. A supported API also needs its release,
compatibility and migration record. A better successor alone sets no
removal date.

For evidence use a link to a unique plain heading in a Nothing Markdown
record. For example, `[Shown](trial-01.md#what-ran-on-a-seek)`.
Use `None` for an untested idea and `—` for an unreviewed term.
For a decision use the form `[D01 Trial](#d01)` with the latest disposition.
Copy this entry for a new decision, using a stable ID heading.

```text
### Dnn

**YYYY-MM-DD · disposition · responsible component or author.**
Promise and explicit limit. Linked source, job revision and distinct consumers.
Attempt versus control. Outcome (met / partial / blocked / unknown) and evidence.
Without it / ship / layer / name / ergonomics / adjacent redesign, or link to review.
Decision and cost. Change this decision when a specific check or fact changes.
```

## Evidence common to the first entries

The first pass uses [review set 01](README.md) at r1, the
[installed wheel trial](trial-01.md) and the
[three reductions](domain-trial-01.md#what-ran). References to Night Line
describe one private 504-frame production with that development wheel.
Four shots used 444 one-frame drawings. One 60-frame route display kept
native width animation. The project also had a separate sound bed.
The author wrote the timelines in Python. The film is a source observation,
not a shared fixture or five consumers. The reductions use its lengths
without requiring the artwork.

## Decisions by ID

### D01

**2026-12-15 · Trial · Editorial library.** The [gauge and wave](../../../sdk/python/examples/README.md)
share a trial. [Hinge Study](../../examples/hinge-study/build.py) and
Night Line supply different assembly cases. All already have working
writers. [Placement arithmetic](domain-trial-01.md#d01--place-cuts-without-choosing-how-to-draw-them)
is **met** for these rows. Independent adoption is **unknown**.

Try the same cut list with the chapter and mixed-shot writers. Keep the
calculation separate from sampling, encoding and writes. Reconsider sharing
if authors still repeat the work of keeping markers aligned after shortening
a shot. A useful extraction should preserve editable targets and let the
film owner decide whether the sound bed changes. A shorter loop alone
would earn only a recipe.

**2026-12-15 · Trial · Provisionally ratified for internal comparison.**
[D01](contracts-01.md#d01) includes chapters bound to chosen cuts. Test
the Hinge Study and Night Line edits against a single accumulating loop.
Keep a recipe if the author still maintains separate marker timing.

**2026-12-15 · Trial · Editorial library.** [Station](../../../sdk/python/experiments/station/README.md#cut-the-same-drawing-twice)
reopened a two-take cut and a two-use trim with one set of local keys.
The recipe only writes adjacent V1 drawings. Chapters and independent
adoption remain open.

**2026-12-15 · Trial · Editorial library.** All six [film authors](discovery.md#what-the-authors-found)
wrote adjacent V1 rows and moved a cut. A bundled example supplied the
syntax for four. Try chapters before adding an assembly API.

**2026-12-16 · Trial · Editorial library.** [Stellar Parallax r1](stellar-parallax.md#the-two-edits)
used one handwritten cut list for a full film and an excerpt. A marker
crossed a fixed credit in both. Chapter timing after a shot trim remains
open. Compare the writer with checked placements on two uses of one shot.

**2026-12-17 · Trial · Project rows.** [Stellar Parallax r2](project-time.md#the-telescope-edit)
replaced the local row writer. Placing rows and writing ruler markers
now have public Python trials. Keep chapter policy in the consumer.
Inserting time moves a chapter at the cut. Cropping a single clip leaves
the ruler alone. Recomputing chapters from shot lengths is still open.

**2026-12-17 · Trial · Project rows.** [PIP! retail](pip.md#move-the-solos)
reordered three solos on the installed writer. Contact markers followed
their sources while the midpoint stayed fixed. The author's local
intersection of each effect with its shot window agreed with an excerpt
control on all 120 audio rows. Retain both approaches. Reopen if a
second workflow needs to carry effect tails across selected cuts.

**2026-12-17 · Trial · Project rows.** [Station recut](editorial-timing.md#rebuild-the-chapters)
is **met** for cuts and chapters. Count picture lengths separately from
project duration. Issue chapter times after moving rows or rebuild from
the list. Keep assembly local. Reopen for [issued cues](#d51) that an
author cannot regenerate. [Six decisions](editorial-timing.md#six-decisions).

**2026-12-18 · Trial · Placement windows.** [Station r2](placement-time.md#the-return-trip)
is **met** by rebuilding the row owner for an extension. Retaining its
handles is **partial**. Trial a complete replacement in M13. One
collision can be avoided by shortening first, but no order of edits
grows the row. Keep chapter and follower decisions with the film.
Revisit if the shot-list route preserves unrelated live handles through
the same revision. [Six decisions](placement-time.md#six-decisions).

**2026-12-18 · Trial · Retain the return.** [M13B](placement-time.md#m13b-results)
is **met** on dev25. One `replace_window` grows the live row and keeps
its source cue. The later use and the issued ruler chapters stay put.
The film still decides which other rows to move and when to regenerate
chapters. Reopen for received cues that cannot be regenerated.

**2026-12-18 · Local · Cuts and chapters.** [M14F](promotion-review.md#placement-and-sampling)
All three films chose their own chapter points. Keep the cut list
local and the checked placement operations shared. Reopen automatic
assembly if a second producer needs the same insertion and chapter rules.

### D02

**2026-12-15 · Trial · Animation library.** The
[production check](../research/video-editor/ledger.md#animation-and-motion-graphics)
calls for a held subject over a smooth pan. [J03](jobs.md#j03-draw-one-instant-of-a-moving-wave)
and [J14](jobs.md#j14-replace-a-slate-with-two-cuts-of-a-blender-render)
supply different inputs. Neither requested this effect. The
[clock experiment](domain-trial-01.md#d02--expose-each-pose-for-two-frames)
is **met** for addresses, **partial** for the production check.

Prefer a source transformation over a global frame-rate switch. With a
counter as producer, repeated addresses gave different answers. Revisit
when a production needs the background to keep moving and a new odd-frame
cut to start a fresh pair. Compare direct seeks with export and count
actual producer calls.

**2026-12-15 · Trial · Provisionally ratified for internal comparison.**
[D02](contracts-01.md#d02) covers address selection on one source clock.
Compare J03 and J14 r1 adaptations with direct requests and authored holds.
The odd cut over a moving background remains unproven.

**2026-12-16 · Trial · Animation library.** [Pairing r2](film-animation.md#who-starts-a-new-pair)
is **met** for both a fresh pair at frame 5 and continuing the steam
through 67. Pairing the complete edit delayed the visible cut. A
source expression handles regular pairs. Try [D35](#d35) when they
mix with longer holds. Keep the clock choice with the director.
Reopen a dedicated operation if two authors need the same validated
slip and pair ordering. [Six decisions](film-animation.md#six-decisions-for-exposures).

**2026-12-17 · Local · Source sampling.** The [two-clock check](film-animation.md#who-starts-a-new-pair)
and [M5J](film-toolkit.md#holds-masks-and-variation) favor a recipe.
Choose the clock, validate the original request, then pair the subject
alone. Reopen if independent authors still misplace the mapping after
a cut or a rate change.

### D03

**2026-12-15 · Local · Drawing recipe.** [J05](jobs.md#j05-keep-a-pointer-moving-and-a-pin-still)
and Night Line share an attachment, already represented by NCF. The
[meter](domain-trial-01.md#d03--draw-a-meter-that-stays-editable) is
**met** for a valid revision and **blocked** for an unchanged scene on
invalid keys. The direct rectangle and child circles allow both designs.

Keep the styling local. Reopen a shared construction question if two
different components need to add several shapes to an existing drawing
and recover from a late failure. Compare prevalidation with discarding
a private build before proposing changes to the primitive.

### D04

**2026-12-15 · Investigate · Rigging library.** [J10](jobs.md#j10-add-a-view-to-a-turning-head)
uses a turning head and a folding map as one transfer study.
[Rebuilding lost edits](../scripted-sources-study.md#what-failed-on-the-second-edit).
The handoff through the trial wheel is **blocked**. A generator can
compute weights but cannot read and repair a received drawing.

Compare storing the pose correspondence in delivered artwork with
requiring a companion file. Reopen on a recipient moving the column while
keeping both artists' corrections and the note. Missing parts must be
reported before either subject changes. Keep head-specific defaults with
the rigger. See the [motion draft evidence](sources.md#s09).

**2026-12-17 · Investigate · Received artwork.** The [checkout trial](rig-trial.md#2-the-pose-grid-needs-a-selection-the-document-cannot-supply)
inserted twelve drawings on Arcade and nine on the folding map. Moving
the corrected stop changed one number. A caller supplied expected parts.
[Deleting the last target](evidence.md#what-disappears-with-the-last-target)
defeats discovery from the surviving grid alone. Compare explicit artist
selection with a companion record before asking the format to carry more.
The [RFC](../../../ncf/rfcs/parameter-grids/README.md#when-to-resume) stays deferred.

**2026-12-17 · Investigate · Pose grid repair.** [M10E](received-artwork.md#repair-after-another-edit)
restored the twelve missing shadow drawings from accepted rows. Moving
the column preserved both edits and the note. Selection found the gap.
The companion still needed the actual rows. Prefer an accepted copy if
available. Reopen the record design when an independent recipient must
recover a second rig without that copy and can identify the intended parts.

### D05

**2026-12-15 · Investigate · Typography library.** For
[J04](jobs.md#j04-delay-one-beat-of-an-editable-title), the
[XML control](routes.md#make-a-drawing) establishes a plausible file.
Authoring it through the trial wheel is **blocked** on native text and
opacity tracks. Night Line drew its own letters as shapes. That works for
the spot and loses editable spelling.

A cue calculation can stay in Python. Reopen when a designer can change
the second word, move only its entrance and still measure ¼ opacity at
frame 10 and ½ at 43. Compare explicit keys with a cue helper before
adding a scheduler.

**2026-12-15 · Investigate · Typography library.** The
[installed-wheel film](../../../sdk/python/experiments/station/README.md#verification-results)
clears the earlier authoring block. A fixed group exit and independent
span alpha changes worked on the centered title. The longer spelling
survived a direct source edit. Keep the fade recipe local pending a
second author and a second production.

**2026-12-15 · Investigate · Typography library.** The [title and interview](five-edits.md#text-choreography-and-captions)
use a timed span for a reveal and a highlight. The hold comparison is
met. Two explicit fill keys remain shorter for a fixed word. Keep fades
separate and reopen if independent authors struggle with the first
frame or open end.

**2026-12-16 · Local · Title entrances.** [J04 and Morning r1](film-animation.md#delay-an-entrance)
preserved both the delayed entrance and the shared exit. A separate
author managed a mixed-script name with ordinary fill keys. Existing
timing checks caught a one-frame overrun. Leave the fade schedule local.
Reopen if revising a phrase repeatedly requires hand repairs to the
other entrances. Copy and size tracks have separate trials under
[D40](#d40) and [D41](#d41).

**2026-12-16 · Local · Kinetic typography.** The [market invitation](film-animation.md#kinetic-typography)
uses ordinary group tracks. Keep its spring, flower centers and stagger
in the film. The missing spacing and movable pieces have separate trials
under [D25](#d25), [D42](#d42) and [D43](#d43).

### D06

**2026-12-15 · Local · Editable chart recipe.** [J02](jobs.md#j02-hand-the-same-chart-to-a-designer)
needs editable labels. Handing them over through this wheel is **blocked**.
The flat chart in J01 is a control from the [same source](sources.md#s01).
Its [geometry check](routes.md#make-a-drawing) is **met**. A plotting
library can deliver the flat result.

Try a second data display with independent labels before extracting chart
operations. A text capability could help both D05 and D06. Track that
request separately if it recurs. Two briefs with labels do not establish
a need for a bundled plotting library.

### D07

**2026-12-15 · Local · Media adapter.** [J14](jobs.md#j14-replace-a-slate-with-two-cuts-of-a-blender-render)
has a working [small-take control](../../../sdk/python/examples/plates.py).
The [number and retention checks](trial-01.md#what-ran-on-a-seek) are
**met** for ten files. Reading them into memory buys isolation at the cost
of retaining all bytes. Media validation remains with the producer.

Keep the filename convention and storage choice outside `Source`.
Reopen with a second producer whose delivery must stay available while
bytes change at the same location. Compare retaining a whole take with
pinning specific inputs under its actual memory budget.

**2026-12-17 · Local · Media producer.** [Stellar Parallax r3](delivery.md#keep-both-trims)
is **met** for one silent movie replacing two board placements. Rebuilding
both rows by hand can lose the return trim. Trial the independent edit
in `Timeline.replace_source` and keep duration checks with Nothing. Numbering,
generation and retention stay local. Reopen for a second producer needing
the same take identity across regenerated files.

**2026-12-17 · Local · Outside producer.** [Sail revision](producer-handoff.md#what-ran-again)
is **met** for one independent Blender recipe. Reuse the complete take
across placements and editorial changes. Changing a declared input at
the same path changed all ten pictures. Keep identities outside the
general callback. Reopen if retaining a long take exceeds the producer's
budget. [Six decisions](producer-handoff.md#six-decisions).

**2026-12-18 · Local · Interrupted supplier.** [Sail retry](delivery-review.md#retry-a-producer)
combined seven red pictures with three blue ones after a partial
retry. The mix passed its own receipt. Restarting against one take
restored the requested version. Keep input identity and reuse with
the producer. Reopen if a named producer cannot retain a coherent take.

### D08

**2026-12-15 · Redirect · Film owner.** [J15](jobs.md#j15-finish-a-film-while-a-replacement-is-in-flight)
is a constructed case. Its [route](routes.md#work-across-tools) is
**partial**. A helper can prepare a candidate and retain an old result.
Only the authority over the accepted edit can prevent late B from replacing
approved C. Adding a cache to every source would leave this unresolved.

Reopen on an observed run with late B, cancelled D, both uses of C and a
separate export of A. Measure starts separately from output equality.
No domain library should assume it owns that acceptance decision.

**2026-12-15 · Redirect · Film owner.** The [J15 replay](../../../sdk/python/experiments/replacement/README.md#watch-the-change)
explicitly refused late B and incomplete D. The open editor retained C.
Changing the label launched zero new renders. Re-exporting pinned A
reproduced its original pixels. The operator owns the acceptance check.
Several concurrent writers and crash recovery remain open.

**2026-12-17 · Redirect · Film owner.** The [r3 rehearsal](delivery.md#who-chooses-a-take)
is **met** for one operator. Two different requests used identical edit
bytes. Comparing the request as well as the edit rejected
both that case and a changed return trim. Revisit on a concurrent save.

**2026-12-17 · Redirect · Host retention.** [Rejected reload](producer-handoff.md#after-a-rejected-reload)
is **partial**. Late approval and cancellation controls still pass.
The accepted frame at 371 became unavailable after overwriting the
movie. A retained path survived the same seek. Keep acceptance with
the film owner and track the failed seek with the host.
[Six decisions](producer-handoff.md#six-decisions).

**2026-12-18 · Redirect · Acceptance and retention.** [The operator replay](delivery-review.md#which-replacement-wins)
kept C after late B and stopped D. Keeping the file for A preserved
its export. The separate destructive overwrite still lost an uncached
seek at 371. Keep the cold comparison with the host until it matches
the accepted pixels without relying on the parked frame.

### D09

**2026-12-15 · Investigate · Editorial library.** The [lookup comparison](promotion-01.md#find-uses)
is **met** for exact times on the two example edits. A public reader for
arbitrary projects is out of scope. Compare a prepared placement list with
a hand traversal. Revisit if consumers need rendered visibility or decoded
picture identity as well as structural use.

**2026-12-15 · Trial · Provisionally ratified for internal comparison.**
[D09](contracts-01.md#d09) tests the inverse query on supplied occurrences.
Compare Mist Cuts and Route Card with existing inspection plus arithmetic.
An incorrect match after the slip or a lost simultaneous use disqualifies it.

**2026-12-17 · Trial · Editorial library.** [Stellar Parallax r3](delivery.md#move-the-whole-project)
is **met** for structural uses. The main edit and excerpt both found
the movie twice, with a different definition ID relative to each root.
Use the native projection and exact placement clocks. Keep the inverse
lookup and rendered visibility questions open for a second author.

**2026-12-17 · Trial · Editorial library.** [PIP!](pip.md#change-the-label-again)
found regular Cherry under different relative names across two indexes.
Opening each entry and comparing resolved inputs detected a shared edit
without an index change. Retain structural lookup. Revisit if an author
needs to know which uses are visible after compositing.

**2026-12-17 · Trial · Occurrence lookup.** On dev20, opening
[Mist Cuts](../../examples/mist-cuts/composition.timeline) with Nothing
returned 17 placements. Five referenced `motion.nothing`. The
parent frames for source 36 are 72, 126, 186 and 234. The excluded
window starts at source 48. A misspelled name returned an empty tuple.
The result carries no independent catalog of definitions. Compare the
[earlier supplied report](reconciliation-01.md#what-was-checked)
to the [shortened shot](comparison-briefs.md#one-shorter-shot) before
promoting an inverse query.

**2026-12-17 · Local · Inverse calculation.** [Station, Mist Cuts and Route Card](editorial-timing.md#find-the-affected-pictures)
are **met** on supplied reports. Forward sampling confirmed the inverse
through two slips and simultaneous paths. Keep the installed structural
reader in trial. Reopen catalog access if the caller cannot distinguish
an unknown definition from a known miss. Fresh resolution without media
remains open. [Six decisions](editorial-timing.md#six-decisions).

**2026-12-17 · Local · Picture lookup.** [Two sailboat cuts](producer-handoff.md#which-picture-plays)
are **met** for constant-rate media. An exact search at the start of
picture 1003 misses both frames that display it. Preserve the distinction.
Reopen for an actual variable-rate take needing presentation intervals.
[Six decisions](producer-handoff.md#six-decisions).

**2026-12-18 · Local · Inverse calculation.** [Two cropped children](delivery-review.md#zero-occurrences)
met the catalog reopening condition. Identical Python reports hid one
clipped definition. Trial the native definition IDs with the existing
structural inspection in M13. Keep inverse calculations local. Revisit
if a public same-read alternative distinguishes the two.

**2026-12-18 · Local · Picture search from one inspection.** [M13E](delivery-review.md#m13e-results)
distinguished the cropped child from an artwork dependency even with
identical inputs and placements. Station's [two searches](../../../sdk/python/experiments/station_recut/lookup.py)
now use `report.definition_ids`. Keep this field on trial in inspection. Leave
the time query local and recheck the entry after any change.

### D10

**2026-12-15 · Investigate · Delivery library.** The [offline sequence](promotion-01.md#bake-a-drawing-sequence)
is **met** by two writers. Their retention and file conventions differ.
Revisit sharing if an author can replace only the sampling loop and still
control names, accepted inputs and recovery from a failed frame.

**2026-12-15 · Trial · Provisionally ratified for internal comparison.**
[D10](contracts-01.md#d10) compares ordered still delivery with the J03 r1
wave writer and a second production. Require an identifiable failure at
37. Compare reuse within one pass with simply calling the recipe again.

**2026-12-17 · Trial · Ordered bake.** [Single-picture proof](producer-handoff.md#what-ran-again)
matched the full render despite different file metadata. The outside
producer can request that proof directly. A second need for pause or retry
remains **unknown**. Keep the original drawing trial independent.
[Six decisions](producer-handoff.md#six-decisions).

**2026-12-18 · Local · Ordered bake.** The [wave and sail retry](delivery-review.md#retry-a-producer)
met the [removal test](rings.md#five-internal-trials). A prevalidated
loop stopped after the proof, rejected a bad final address before work
and retained the index and cause through two kinds of failure. Keep
`Source.request` and the producer's staging loop. Reopen a shared
iterator if another recovery needs a guarantee the loop cannot preserve.
[Six decisions](delivery-review.md#six-decisions).

**2026-12-18 · Retire · Bake a sequence.** [M14F](promotion-review.md#placement-and-sampling)
The bounded staging loop keeps the successful prefix and the failed
index. Retire a second iterator until a supplier needs a retry it cannot
express. Keep independent requests under [D52](#d52).

### D11

**2026-12-15 · Investigate · Animation library.** [Offset starts](promotion-01.md#stagger)
are **partial** evidence for independently timed entrances. Keep a list
of explicit starts as the control. Revisit if maintaining spacing through
an insertion repeatedly forces authors to rewrite unrelated keys.

**2026-12-15 · Trial · Provisionally ratified for internal comparison.**
[D11](contracts-01.md#d11) compares constrained starts with explicit cues
for J04 r1. Keep the exit fixed. Retain the smaller alternative if an
isolated correction or insertion is clearer with named times.

**2026-12-17 · Local · Directed starts.** The [PIP! pack retake](film-toolkit.md#pear-lands-last)
reinforces the [title control](contracts-01.md#d11). The regular
spacing that gave Pear 28 cannot give it 39 and preserve both neighbors.
Keep named contacts. Reopen for repeated uniform insertions with a
protected exit. The earlier stagger demonstration remains partial.

### D12

**2026-12-15 · Local · Editorial calculation.** [Slip edit](tools-timing.md#slip-edit) · [Ring review 01](rings.md#dispositions).
The station control moved the source window and preserved the row. A row replacement sufficed. Reopen if callers repeatedly get the available interval wrong.

**2026-12-17 · Trial · Source in-point.** [One use of three](project-time.md#one-use-of-three)
and [the lighthouse](project-time.md#independent-retake) each change the
in-point of one occurrence without touching another. Expose the existing
row field through a checked absolute slip. Keep resource duration and
inspection with the reader. Reconsider the spelling if authors expect
a relative delta.

**2026-12-17 · Trial · Source in-point.** [Route Card](editorial-timing.md#find-the-affected-pictures)
is **met** after changing only the second in-point from 14 to 0. Keep
absolute slip. Compare [head trims](editorial-timing.md#predict-the-head-trim)
separately if callers expect a move to preserve parent samples.
[Six decisions](editorial-timing.md#six-decisions).

**2026-12-18 · Trial · Placement writer.** [Station r2](placement-time.md#station-on-dev21)
is **met** for samples on three owners. The return trip needed four
composition rebuilds. Keep absolute `slip(source_start=…)`. Separate
the scene move from the crop and preserve [fractional widths](placement-time.md#the-half-frame).
Compare checked replacement alone with the borrowed placement edits.
Withdraw the extra calls if the smaller route preserves the unknown
fields and next edit. [Six decisions](placement-time.md#six-decisions).

**2026-12-18 · Trial · Borrowed placement.** [M13B](placement-time.md#m13b-results)
is **met** on the same shot and timed matte handles. Replacement alone
requires the original timing record. Keep `crop`, `move` and `slip` for
a helper that never received that record. Revisit if one documented
call can preserve the same unknown fields without a side record.

**2026-12-18 · Adopt · Slip edit.** [M14F](promotion-review.md#placement-and-sampling)
[Station](placement-time.md#m13b-results) keeps the return through a
rejected edit. Preserve the four explicit window edits and their
[receiver checks](../../../sdk/python/harness/test_windows.py).
Reopen if a correction needs reconstruction to preserve another field.

### D13

**2026-12-15 · Local · Marker projection.** [Clip marker](tools-timing.md#clip-marker-projection) · [Ring review 01](rings.md#dispositions).
The station edit projected the flag and lost the later point from the parent as expected. Prefer the existing inspection. Reopen if callers require exact projections from offline rows.

**2026-12-16 · Local · Marker projection.** Corrected the register to
credit the [native inspection](station.md#what-ran). The slip hid the
later point while retaining it in the source. The proposed offline
Python query remains a sketch.

**2026-12-16 · Local · Marker projection.** [Stellar Parallax r1](stellar-parallax.md#the-two-edits)
rebased a ruler marker by 3360 frames. This leaves the clip marker
question open. Trim one occurrence past an attached cue and check that
the second occurrence still shows it before proposing a shared query.

**2026-12-17 · Local · Marker projection.** [Project markers](project-time.md#two-kinds-of-marker)
can now be authored at their owner. Native inspection confirms the
projected point, clipped range and hidden source cue. Retain the local
disposition for an additional Python projection query.

**2026-12-17 · Local · Marker projection.** [PIP! retail](pip.md#move-the-solos)
reused source contacts at 18 and 99 in two layouts. The recipient
predicted the projected positions before the build and verified them
with Nothing. Reopen an offline projection query if an author needs those
positions before writing a timeline.

**2026-12-17 · Local · Marker projection.** [Station recut](editorial-timing.md#find-the-affected-pictures)
is **met**. The sign point at 48 survived the crop, hidden exactly at
the new cut. Keep the native view. Reopen for projection without a saved
index. [Six decisions](editorial-timing.md#six-decisions).

**2026-12-18 · Local · Clip marker.** [M14F](promotion-review.md#placement-and-sampling)
In the [second slip](promotion-review.md#one-frame-changes-the-meaning),
a source point moved to 11 while its copied ruler point stayed at zero.
Leave projection with Nothing. Check clipped ranges, hidden points and ID
collisions before sharing an operation that rewrites a received edit.

### D14

**2026-12-15 · Investigate · Protected timing.** [Retime](tools-timing.md#protected-hold) · [Ring review 01](rings.md#dispositions).
The sign comparison fits a nine-frame hold with explicit keys. A ten-frame version collapses keys. Require a second independently protected interval before sharing the policy.

**2026-12-16 · Investigate · Protected timing.** [Stellar Parallax r1](stellar-parallax.md#the-retake)
exposed a reversed key when an 11-frame interval met a fixed 12-frame
flight. Deriving each flight after two frames of rest preserved the
answer cue. Revisit if a second author needs the same spacing rule.

**2026-12-17 · Local · Protected timing.** [Station recut](editorial-timing.md#preserve-the-arrival)
is **met** for a single linear approach. Explicit keys and the recipe
held the last nine frames identically. Round once from the master.
Reopen for another production requiring the same collision rule.
[Six decisions](editorial-timing.md#six-decisions).

### D15

**2026-12-15 · Local · Source recipe.** [Freeze frame](tools-timing.md#freeze-frame) · [Ring review 01](rings.md#dispositions).
An address replacement suffices for the monitor. It cannot freeze a changing answer. Reopen if two consumers need the same validated subrange transform.

**2026-12-16 · Local · Source recipe.** [Photo Booth r2](film-animation.md#what-stays-still)
is **partial**. The [station](station.md#what-ran) and print can
repeat the address at the delivery rate. At twice that rate the
printed animation advanced between resets. A stored still held, with
resampling error and a new capture after each edit. Keep that choice
with the producer. Reopen with the format and evaluator owners if an
editable referenced shot must hold through a change of sample rate.
[Six decisions](film-animation.md#six-decisions-for-exposures).

### D16

**2026-12-15 · Local · Source recipe.** [Loop](tools-timing.md#loop) · [Ring review 01](rings.md#dispositions).
The wave repeats with modular arithmetic. Reopen if finite bounds or phase disagreements recur across different sources.

**2026-12-18 · Local · Loop restart.** [Afterglow](afterglow.md#two-ways-to-cut-the-loop)
started halfway through a notice. Two child placements projected the
cues automatically. Two excerpts gave the author editable rows and
required reissuing the cues. The [comparison](../../../sdk/python/harness/delivery_pictures.py)
catches a duplicate picture even when the receipt passes. Reopen for
received ranges or conflicting cue names before promoting concatenation.

**2026-12-18 · Local · Loop.** [M14F](promotion-review.md#placement-and-sampling)
[Afterglow](afterglow.md#two-ways-to-cut-the-loop) reissued known ruler
points. The [second slip](promotion-review.md#one-frame-changes-the-meaning)
defeats that shortcut for a source cue. Keep the restart local. Reopen
a join only when a received cut can preserve or refuse unknown cues.

### D17

**2026-12-15 · Investigate · Producer inventory.** [Sequence preflight](tools-timing.md#sequence-preflight) · [Ring review 01](rings.md#dispositions).
The station control found a duplicate and a missing final number despite correct length. Compare with another producer manifest before trial. Content validation stays separate.

**2026-12-17 · Local · Producer inventory.** [Blender delivery](producer-handoff.md#losing-a-file)
is **met**. The order caught missing 1010, missing 1006 and duplicate
numbers. A manifest caught valid but substituted pixels. Keep checks
with the supplier. Reopen if distinct suppliers need the same number
diagnostics. [Six decisions](producer-handoff.md#six-decisions).

**2026-12-18 · Local · Sequence coverage.** [A gap at tick 5](delivery-review.md#a-valid-take-with-missing-pictures)
survived inventory and duration checks. Removing the final tick instead
passed every sampled frame. Keep the order and required intervals with
the supplier. Reopen for a second producer with the same inventory
and coverage contract.

### D18

**2026-12-15 · Local · Recipe revisions.** [Instance override](tools-authoring.md#instance-overrides) · [Ring review 01](rings.md#dispositions).
A keyed table preserves the badge adjustment when roles survive. Recovery after replacement needs producer identity. Reopen with a second generator and a lost adjustment.

### D19

**2026-12-15 · Investigate · Edit planning.** [Make independent](tools-authoring.md#make-independent) · [Ring review 01](rings.md#dispositions).
The Route Card control prepared unique byte substitutions. Reopening and safe publication remain unproven. Compare a second writer before sharing a copy and retarget operation.

**2026-12-17 · Investigate · Edit planning.** [PIP!](pip.md#change-the-label-again)
separated the same drawing between two editable indexes. A later change
to the original left the copied label alone after reopening. The producer
used a sibling file and `replace_source` on a timeline with one direct
use. With two direct uses that operation changed both. Keep the
[Station](station.md#what-ran) case open for preserving other edits while
isolating a single occurrence in a received index.

**2026-12-17 · Investigate · Naming a derived edit.**
[Midnight Cherry](artist-handoff.md#midnight-cherry-rehearsal) isolated
the new appearance by taking an excerpt and replacing the one direct
use in it. The recipient tried assigning a new timeline name. The
assignment failed, so they named a fresh edit before taking the
excerpt. Keep that workaround with the producer. Revisit naming when
another author has only a derived edit and needs to identify it
independently. This leaves the two-use case open.

**2026-12-17 · Investigate · One received use.** [Route Card](received-artwork.md#isolate-the-return)
and the [booked spot](received-artwork.md#protect-the-booked-spot)
survived a sibling copy and a single reference edit. Rebuilding dropped
received cues. A newly shared drawing passed the scene writer's check.
Compare an affected-use check against host acceptance with a concurrent
index edit and a reused child. Keep publication with the host.

### D20

**2026-12-15 · Local · Drawing recipe.** [Draw-on / write-on](tools-authoring.md#draw-on) · [Ring review 01](rings.md#dispositions).
One progress track description can feed trim and tip. Check reopening after a reroute. Reconsider if preserving alignment requires a new saved relationship.

**2026-12-16 · Local · Paired progress.** [Delivery r1, Hello and Orbit](film-animation.md#paths-and-strokes)
use experimental contour access. The native editor rerouted the saved
stroke and tip together. Sharing progress keys worked across all three
films. Keep pairing local. Reopen if a later edit to one time must move
the other saved keys too.

**2026-12-16 · Local · Paired progress.** [Stellar Parallax r1](stellar-parallax.md#the-retake)
kept the light on the trace through a change in annual drift. Time and
distance diverged on the loops. Compare the local cumulative distances
with a sampler on a different timed contour before sharing that calculation.

**2026-12-17 · Local · Paired progress.** [Stellar Parallax r4 and By Air](coordinated-motion.md#put-the-light-on-the-trace)
are **met**. Two tracks can consume one list of keys, including per-leg
easing. Trial the shared measurement under [D49](#d49). Keep the pairing
in the film. Reopen if a recipient needs a single saved edit to retime
both tracks without regeneration.

**2026-12-18 · Local · Coordinate two tracks.** The [return trip](discovery-inputs.md#return-by-another-route)
is **met** with independent X and Y tracks. Only the bend and Y key
change. Keep timing with the caller. A late invalid point left the
earlier track editable. Review the [partly read input](discovery-inputs.md#when-a-list-is-also-an-iterator)
in the writer. Reopen pairing if a single edit to both is required
on a received cut. [Six decisions](discovery-inputs.md#six-decisions).

**2026-12-18 · Local · Trail and traveler.** At the [dock](measurement.md#back-to-the-dock)
updating just the traveler left the stripe behind. Keep the paired
retake in the film and the measurement in [D49](#d49). Reopen when
an editor must preserve both through one saved change.

**2026-12-18 · Local · Changing contour.** [Two paths](api-review.md#when-the-contour-closes)
met both seam edits with a marker in both readers. Keep the switch
local. Reopen for a single editable path after the format owners
settle trim range checks. [Six decisions](api-review.md#six-decisions).

**2026-12-18 · Retire · Draw-on.** [M14F](promotion-review.md#motion-and-geometry)
PIP! needs a reveal alone. Stellar keeps two editable tracks. Retire
compulsory pairing and keep [D49](#d49) and [D59](#d59) separable.
Reopen for a changing seam that two ordinary tracks cannot preserve.

### D21

**2026-12-15 · Investigate · Rigging calculation.** [Mesh pin](tools-authoring.md#mesh-pin) · [Ring review 01](rings.md#dispositions).
The numerical correction is available from the supplied triangle. A writer still needs a baseline and unambiguous correspondence. Require an unchanged second repair.

**2026-12-17 · Investigate · Received artwork.** Beyond the
[triangle arithmetic](sources.md#s10), the [checkout repair](rig-trial.md#3-mesh-repair-needs-evidence-of-ownership)
restored both contacts, skipped unchanged writes and refused a stale
registration. The installed skin binding can replace known weights.
It cannot establish who owns generated corrections in received art.
Compare the [registration and refusal checks](../rfcs/0015-mesh-point-attachment.md#checks-to-repeat-on-the-supported-sdk)
with a retained original before generalizing repair.

**2026-12-17 · Investigate · Generated correction.** [M10E](received-artwork.md#repair-after-another-edit)
restored one reviewed coordinate and kept the new lift timing. The
private rebind kept contact through another redraw. A stored value
does not grant permission to undo an edit. Test independent swing and
repeat the [handoff conditions](../rfcs/0015-mesh-point-attachment.md#when-to-resume)
before considering support.

### D22

**2026-12-15 · Local · Caption recipe.** [Caption cue](tools-authoring.md#caption-pagination) · [Ring review 01](rings.md#dispositions).
Direct slices handle a fixed transcript. A break by word ID survives insertion only when the producer retains IDs. Reopen after a second transcript revision workflow.

**2026-12-15 · Local · Caption recipe.** [Station](../../../sdk/python/experiments/station/README.md#keep-a-page-visible-during-a-pause)
retained token copy and timing across a changed break. All 288 caption
regions matched the control, including the unhighlighted pause. The
recipe still owns word IDs. Two takes count as one production.

**2026-12-15 · Investigate · Caption partitioning.** The [interview edit](five-edits.md#text-choreography-and-captions)
met the insertion test. Positional slicing moved the wrong word.
Station hides expired pages while this interview holds them. Compare
ID-based partitioning alone in a fresh transcript with repeated copy.

**2026-12-15 · Investigate · Caption partitioning.** The [baker](discovery.md#keep-page-timing-independent-of-word-timing)
kept the break by ID through a new word. Two explicit lines worked
equally well. Repeated copy passed a separate Python check only.

**2026-12-16 · Investigate · Caption partitioning.** The [private alpha](alpha.md#what-an-author-gets)
includes the experiment. The [baker](discovery.md#keep-page-timing-independent-of-word-timing)
rebuilt byte for byte. The [recipe tests](../../../sdk/python/tests/test_timing_recipes.py)
cover repeated words and reject ambiguous breaks. An independently
revised incoming transcript remains the useful next test.

**2026-12-16 · Investigate · Caption partitioning.** In the
[repeated-word revision](compatibility.md#why-the-recipes-stay-experimental),
stable IDs kept the break while timing and word position changed. Direct
slicing by ID and two fill keys matched `pages` and `cue`. The helper also
rejected ambiguous inputs. Try several breaks with real producer IDs.

**2026-12-16 · Trial · Caption partitioning.** [Blink r1](film-animation.md#keep-the-second-wait)
changed two pages of repeated copy to one and left all four highlight
intervals intact. Ordinary slicing can do this for a fixed list.
Retain `pages` as a checked experimental recipe. A valid ID can still
name the wrong occurrence. Test page membership with producer-supplied
IDs and corrections to a real transcript before considering support.
Pause visibility and emphasis remain choices for the production.

**2026-12-16 · Trial · Caption partitioning.** [Stellar Parallax r1](stellar-parallax.md#source-and-output)
used 50 pre-timed lines with editable spans. The film chose emphasis
from the copy and had no word IDs. Keep the repeated-word revision
as the test for pagination. Check cue clipping separately on an excerpt.

**2026-12-17 · Trial · Caption pages.** In [M5J](film-toolkit.md#removing-the-helpers)
slices matched both layouts but an insertion invalidated a positional
break. Keep checked word IDs. [The lake cut](film-toolkit.md#the-lake-cut)
has timed lines alone. Revisit if a new transcript must preserve breaks
across changed word IDs.

**2026-12-17 · Trial · Timed word.** [Last train](library-composition.md#what-survives-a-refusal)
matched `cue` with a literal span and a held fill. Checking both
colors protected the existing line on a late mistake. Keep the clock
question separate from word IDs and page breaks.
[Six decisions](library-composition.md#six-decisions).

**2026-12-18 · Trial · Caption revision.** [East Bay Street](library-helpers.md#two-cuts-of-one-announcement)
kept Exit on its own page after an insertion. Checked ID slices matched
both edits. One reused iterator lost a break after refusal. Require
repeatable break IDs and test membership separately from flat copy.
Keep `cue` returning a span. Retain the explicit fill track for a shared
edit. Reopen the return shape on a second handoff needing both safe
insertion on an unknown line and a selector. [Six decisions](library-helpers.md#six-decisions).

**2026-12-18 · Trial · Reusable caption breaks.** [M13F](library-helpers.md#m13f-results)
refused a one-shot break list before reading either input. Capturing
the IDs once preserved East and Exit through the missing word and retry.
Keep the word stream and the span return. A later valid but stale ID
still needs an editorial check.

### D23

**2026-12-15 · Redirect · Format and evaluator.** [Track matte / alpha matte / luma matte](tools-authoring.md#track-matte) · [Ring review 01](rings.md#dispositions).
The XML control nests one shape. A shared moving track needs independent reference and scope rules. Revisit with two consuming layers and one editable matte.

**2026-12-16 · Redirect · Format and evaluator.** [Two stamps r1](film-animation.md#where-a-placed-layer-still-differs)
separates a shared source from a shared placement. [D46](#d46)
covers a single stack and [D47](#d47) covers two uses of one file.
Neither follows an arbitrary placed layer after its transform changes.
A named mesh clip follows a narrower rule. Reopen for a saved edit
where moving or slipping one visible group must redirect two other
layers across an intervening picture. Specify time, coordinates and
cycles before exposing a reference. [Six decisions](film-animation.md#six-decisions-for-masks).

### D24

**2026-12-15 · Local · Producer selection.** [Batch delivery](tools-timing.md#batch-delivery-selection) · [Ring review 01](rings.md#dispositions).
The manifest control isolated one changed ID after reordering. No publication was tested. Reopen for a second producer with incompatible retry or retention needs.

### D25

**2026-12-15 · Investigate · Native text layout.** The [two copy changes](five-edits.md#text-measurement)
met the isolated advance test through editor geometry. Visible ink lost
two trailing spaces. Compare an optional read with the editor adapter
on a mixed-font line before proposing a new contract.

**2026-12-16 · Trial · Native text layout.** [BLOOM r1](film-animation.md#measure-a-headline)
needed more than isolated width. Editor bounds cannot give safe slices
to paint separately. Keep the [native query](../../cli/README.md#measure-one-line-experimental)
experimental for one installed face and plain Latin text. Preserve the
earlier editor route for layout bounds. Mixed fonts remain open. Reopen
the shape of this query if a supported piece changes positioned outlines
or an author needs a project font binding.

**2026-12-17 · Trial · Native text layout.** [PIP! retail](pip.md#what-broke)
met the reopening condition for project fonts. The isolated installed
query refused the bound family. Editor geometry used the supplied face.
Compare both on a project alias and a conflicting installed face before
extending the query. Retain visual review for collisions with artwork.

**2026-12-17 · Trial · Native text measurement.** [Double Cherry](film-toolkit.md#the-printed-label)
measured 301.938 units in both cuts. An installed-name collision gave
289.386 in isolation. Two alternative bindings survived a move and
a missing face failed input checks. Compare the isolated query with
entry-bound shaping before placement. Use the placed control for
width and the painter for cluster agreement.

**2026-12-17 · Trial · Entry font selection.** [PIP! label r2](inspection.md#will-the-label-fit)
agreed with both delivered cuts and nine placed controls. A temporary
placement answers the width question but lacks the positions needed
to move each cluster. Keep the entry optional and native. Reopen on
a supported glyph mismatch or a need for mixed styles in one line.
[Six decisions](inspection.md#six-decisions).

**2026-12-18 · Trial · Bound line.** [Retail r3](measurement.md#the-pip-label)
recovered from a missing face and a same-path substitution. [Fizz Pop](measurement.md#what-width-misses)
kept its advance while both word pivots changed. Keep the strict
split check and remeasure against each target entry. Defer a second
width-only query until a job needs an intact unsupported line before
placement. [Six decisions](measurement.md#six-decisions).

**2026-12-18 · Adopt · Bound measurement.** [M14F](promotion-review.md#lettering-and-layout)
The [label revision](measurement.md#the-pip-label) and
[installation](afterglow.md#what-the-author-had-to-discover) both need
the font bound to the entry. Keep the [checked read](../../../sdk/python/harness/measurement_pictures.py).
Reopen if measurement and playback select different faces. Leave
fitting and movable pieces outside this decision.

### D26

**2026-12-15 · Investigate · Visibility intervals.** [Four films](five-edits.md#visibility-intervals)
met the boundary checks with direct keys and with a group owning visibility.
The compact helper removed the first trial’s extra nodes. Test whether
a new author can retain an independent fade without taking over its track.

**2026-12-15 · Investigate · Visibility intervals.** Both [recipe authors](discovery.md#remove-the-helpers)
found the group helper independently. Direct holds reproduced all four
projects. The independent fade question remains open.

**2026-12-16 · Investigate · Visibility intervals.** [House Special](alpha.md#independent-use)
kept the original fade across an interruption with a direct parent hold.
A finite interval plus a child fade also passed the native test. Keep
the recipe experimental. Test a second disjoint window before adding
more controls.

**2026-12-16 · Investigate · Visibility intervals.** The
[two-opening sign](compatibility.md#why-the-recipes-stay-experimental)
needed one parent hold to keep both appearances editable together.
Two `during` groups duplicated the child. Editing only one fade left six
stale frames. Keep the single-interval recipe optional.

**2026-12-17 · Investigate · Visibility intervals.** The [outside author](library-composition.md#last-train)
opened a single parent twice. The slower child fade resumed at 75%.
Keep the parent hold for this edit. A supplied clock can belong to
another target. Review that limitation in M11.
[Six decisions](library-composition.md#six-decisions).

**2026-12-18 · Investigate · Borrowed targets.** The [meter](foundation.md#what-a-borrowed-handle-knows)
needs the owner's actual clock even when every scene is timed.
Frame 8 collides with half a second only on the 16 fps target in this
comparison. Rehearse on the correct rate before touching the group.
Compare refusing borrowed handles with a read-only clock in M12.

**2026-12-18 · Investigate · Live group rate.** The [recording lights](authoring-handles.md#borrow-a-group-without-borrowing-the-wrong-clock)
reproduced the partial edit on both collision and reversal. A known
rate protected an ordinary group. Trial a read-only `group.fps` in M13.
A warp can still reject the next operation. Keep the clock separate
from a guarantee about the whole helper. [Six decisions](authoring-handles.md#six-decisions).

**2026-12-18 · Trial · Read before insertion.** [M13A](authoring-handles.md#m13a-results)
matched nine drawings from the supplied-rate control. The borrowed
meter refused the coincident keys and then accepted a later end without
leaving an extra bar. Keep `group.fps` on groups only.

**2026-12-18 · Trial · One visibility interval.** A fresh
[Last train author](library-helpers.md#last-train) retained the child
fade through another author's interruption. `during` protected the
untimed group. A later mixed-unit fade still left the sign on the
12 fps draft. Retain the group return and exact group rate trial.
Use explicit opacity tracks for overlapping edits. Revisit the
helper if direct keys protect unfamiliar parents just as well.
[Six decisions](library-helpers.md#six-decisions).

**2026-12-18 · Trial · Shared visibility.** In [M13F](library-helpers.md#m13f-results)
a temporary interruption released to the existing opening while the
child kept fading. A second author retained both opacity tracks and
the independent highlight. Keep `during` for one interval. Use explicit
holds when an author needs to revise an overlapping contribution.

### D27

**2026-12-15 · Local · Event timing.** The [click revision](five-edits.md#relative-timing-and-easing)
met the shift check. Direct offsets suffice for one shared origin. Reopen
if another production needs to move a subset while preserving an absolute cue.

**2026-12-16 · Local · Event timing.** [Stellar Parallax r1](stellar-parallax.md#the-retake)
moved the train, reflection and marker together while the credit stayed
fixed. One arrival time supplied the keys and both markers. Reopen if
editing the saved train alone must move the other owners without a rebuild.

**2026-12-17 · Local · Event timing.** [Stellar Parallax r4](coordinated-motion.md#move-one-landing)
is **met** with an absolute landing. By Air instead extends an interval
using the existing sequence and deadline. Both preserve independent
cues. Reopen if the next author must propagate a change across separately
edited files without the original script.

### D28

**2026-12-15 · Investigate · Saved attachment.** The [button revision](five-edits.md#relative-positioning)
was partial. Regeneration preserved alignment while editing the button
alone lost it. The attached playhead survived a width change. Test
existing attachment scopes for independently edited targets first.

**2026-12-17 · Local · Cursor recipe.** [M10E](received-artwork.md#keep-the-cursor-on-the-button)
kept the tip on a translated button by grouping. Following its named
pivot also preserved independent pointer size during a press. A bounds
attachment kept the inset through resizing. Reopen if a separate overlay
must track a changing edge without inheriting the button's scale.

### D29

**2026-12-15 · Local · Easing recipe.** The [walkthrough](five-edits.md#relative-timing-and-easing)
met the endpoint test. Sampled keys miss the exact curve between samples.
Compare a native curve with the sampled version when a second author
needs to reshape a segment after handoff.

### D30

**2026-12-16 · Trial · Motion evaluator.** [J12 r1](jobs.md#j12-inspect-the-swing-inside-a-trimmed-shot)
met the [placed reading and picture checks](runtime.md#what-ran) using
one native capture. The [independent calculation](sources.md#s11)
checks the angles but knows the input. A retained worker matched the
binding for batched numbers. The shop signs reuse this same source.
Test two trims of one drawing in the same edit before widening the
reader. Revisit the binding for a production with a pixel deadline.

**2026-12-17 · Trial · Motion evaluator.** [Night Line](native-evaluation.md#which-angle)
read both trims of one joint, including the hidden placement. A change
before both cuts changed both readings. [Shared replay](native-evaluation.md#what-the-evaluator-reused)
saved steps and preserved answers through backward seeks. Keep solved
local rotation separate from written keys and the final picture.
Try unequal effective inputs before sharing across performances.
[Six decisions](native-evaluation.md#six-decisions).

**2026-12-18 · Trial · Motion evaluator.** [Two performances](foundation.md#which-answer-can-be-reused)
produced opposite turns at the same source time and support position.
Keep prepared history separate for different effective inputs. Record
the narrow solved reading under [P15](../ring-1.md#p15).

**2026-12-18 · Redirect · Motion inspection.** [M14F](promotion-review.md#performance-and-repair)
The [two histories](foundation.md#which-answer-can-be-reused) reach
different poses at the same time. Redirect a numeric query to Nothing.
Require a named occurrence and evaluation stage that survive a cold
seek before exposing a read in Python.

### D31

**2026-12-16 · Investigate · Animation timing.** [Perfect toast r1](film-animation.md#perfect-toast)
changes the longest action, beyond the common offset in [D27](#d27).
Compare ordinary arithmetic, named times and grouped actions. Author
results are unknown. Keep an example if both revisions and the deadline
are equally clear without a scheduler.

**2026-12-16 · Trial · Scene frames.** [M5A timing trial](film-animation.md#timing-trial)
matched the r1 arithmetic and named controls. Staggered seeds and
rotating tiles also used the last finish. Keep `nothing.timing` optional
while comparing nested revisions in an independent production. Prefer
plain pairs if naming every action adds more work than it saves.

**2026-12-17 · Trial · Nested timing.** [Pear lands last](film-toolkit.md#pear-lands-last)
matched all 22 schedules with named contacts and a maximum. Both
methods refused 40. Neither guaranteed the final picture. Prefer direct
contacts. Retain a comparison for nested actions whose endpoints depend
on other durations. Withdraw if plain spans handle that revision as well.

**2026-12-17 · Trial · Timing values.** [Last train](library-composition.md#six-decisions)
derived both openings and refused an early deadline before drawing.
Plain pairs gave the same holds. Keep the plan independent of changes
to a live parent.

**2026-12-18 · Trial · Branch timing.** The [board retake](library-helpers.md#what-the-deadline-checks)
made the sign finish last. Named Python endpoints matched the plan.
Keep arithmetic for one join and a checked plan when handing off
nested branches with unnamed waits. Reconsider if callers still
have to duplicate name and deadline checks.
[Six decisions](library-helpers.md#six-decisions).

**2026-12-18 · Trial · Last wait.** [Dev30](library-helpers.md#m13f-results)
matched 1,764 nested plans and one-frame deadline refusals. Keep named
pairs and the final wait together. The plan cannot check which source
sample an author will place there.

### D32

**2026-12-16 · Investigate · Motion library.** [Card r1](film-animation.md#ten-families)
changes the goal mid-flight. Compare a producer function with sampled
keys. Continuity on both sides of the change and agreement after a cold
seek are unknown. [D30](#d30) measures an existing simulation. Revisit
the evaluator only if that simulation must supply state.

**2026-12-17 · Local · Analytic producer.** [Card r1](film-toolkit.md#a-moving-card)
is **met** for the supplied function and cold seeks. Ordinary linear
keys lost velocity. Matching slopes reduced the error between keys for
this one turn. Reopen for another model with the same continuity and
tolerance requirements. Native simulation history stays with its owner.

### D33

**2026-12-16 · Investigate · Editorial library.** [Dissolve r1](film-animation.md#ten-families)
compares direct interval arithmetic with a transition planner. Check a
12-frame overlap requiring six spare frames on each side, then remove
one outgoing frame. Diagnostics and preservation of both cuts are
untested. Keep the blend with the compositor.

**2026-12-16 · Trial · Editorial library.** [Dissolve r1](film-animation.md#keep-the-cut-fixed)
reproduced the hand-calculated source mapping and reported a shortage
on either side without changing the prior edit. Keep the centered
dissolve for opaque pictures in the internal [shot trial](film-animation.md#six-decisions-for-shot-composition).
Reopen when an asymmetric edit must use different amounts on each side
or transparency defeats the [coverage rule](film-animation.md#why-one-picture-stays-opaque).

**2026-12-17 · Trial · Shot placement.** [M5J](film-toolkit.md#removing-the-helpers)
recreated three cuts with direct sequences, handles and opacity.
Retain the checked placement for the shortage and safe retry. Revisit
the blend for transparent subjects before expanding scope.

**2026-12-18 · Trial · Two neighbours.** [Three shots under a matte](api-review.md#the-two-mask-owners)
matched hand-built overlaps. One remaining ramp still protected the
middle shot. Keep both guards for placement edits. Reopen if a revision
must change both transitions at once. [Six decisions](api-review.md#six-decisions).

### D34

**2026-12-16 · Investigate · Performance editing.** [Wren](../../examples/wren/README.md#delay-the-second-wave)
demonstrates the native change. Compare editing the second play directly
with selecting a performance through Python. A safe edit on a received
revision remains untested in this comparison. Redirect to the editor if
the only missing step is accepting a revision.

**2026-12-16 · Local · Select a received play.** [Wren and Miso r1](film-animation.md#select-the-second-wave)
both accepted the same name and schedule check followed by an editor
patch. A fixed child address silently moved a different action in a
reordered source. Keep this narrow check in the example. Reopen if a
play must remain identifiable after an insertion inside the same
action. Creating an action and placing a copy have independent tests
under [D44](#d44) and [D45](#d45).

### D35

**2026-12-16 · Investigate · Exposure timing.** [Held drawings r1](film-animation.md#ten-families)
requires unequal holds. Compare a list of drawing IDs per frame with
durations and a lookup. [D02](#d02) covers regular pairs. Revisit sharing
only if the variable case prevents a wrong drawing on a cut or seek.
The production check is open.

**2026-12-16 · Trial · Animation library.** [Night train r1](film-animation.md#cut-into-a-hold)
is **met**. A running cursor worked for an uninterrupted shot.
Clipping a sheet preserved the rest of the yawn and the steam’s
phase through the same cut. The flag retake checked rebasing and
the [registration control](film-animation.md#separate-the-ink-from-the-registration)
checked independent sampling. Trial one column per layer in Python.
The author still declares how long each drawing is available and
chooses the moving plate’s in-point. Revisit after an unguided author
tries to trim a scene with several moving plates.
[Six decisions](film-animation.md#six-decisions-for-exposures).

**2026-12-17 · Trial · Exposure sheet.** A [running cursor](film-toolkit.md#removing-the-helpers)
rebuilt five projects identically. [The lake cut](film-toolkit.md#the-lake-cut)
also matched all line selections with clipped runs. Keep the sheet
for repeated clipping and lookup. Do not infer a running source's
playhead from its selected cel. Reopen for independent slips across cuts.

**2026-12-17 · Trial · Exposure values.** [Two openings](library-composition.md#six-decisions)
matched the parent hold. A clipped sheet preserved the remainder of
the first opening and the gap. Keep lookup separate from inserting
content on a caller's layer.

**2026-12-18 · Trial · Clipped exposures.** The [second departure](library-helpers.md#which-drawing-resumes)
replaced only the second adjacent READY hold. A cursor matched the
sheet. Resuming at the elapsed frame after a head trim showed four
wrong pictures. Keep sheet starts local and check the requested
transitions. Reopen for repeated slips across independent plates.
[Six decisions](library-helpers.md#six-decisions).

**2026-12-18 · Trial · Exposure streams.** [Dev30](library-helpers.md#m13f-results)
kept generators and zip working. A bad row consumed the prefix through
that row. Retry from saved rows. The cropped departure still needed
the sheet head added to elapsed time to resume on the right cel.

### D36

**2026-12-16 · Investigate · Producer variation.** [Confetti r1](film-animation.md#ten-families)
compares a sequential stream with randomness keyed by particle identity.
Stable insertion and repeated seeks are untested. Keep the algorithm
with the producer unless another workflow needs the same guarantee.

**2026-12-16 · Investigate · Producer variation.** [Stellar Parallax r1](stellar-parallax.md#the-retake)
reproduced the same stars and ripples from seeded streams. Insertion
remains untested. Add a ripple ahead of its neighbors and compare each
existing trajectory with the confetti control after a backward seek.

**2026-12-17 · Local · Producer variation.** [Open Me!](film-animation.md#open-me)
kept 56 flights intact across an insertion, reversal and backward seeks.
A shared stream reassigned all 56. Switching an approved take to new
seeds also changed all 56. Preserve its resolved choices. The
[train](film-animation.md#a-ripple-under-the-train) needed a fixed
association with the original order. [Lights Out](film-animation.md#lights-out)
needed independent keys for tint and timing. Teach these choices in
the example. Reopen if independent producers need to exchange identities
or reproduce a choice after the generator changes.
[Six decisions](film-animation.md#six-decisions-for-variation).

**2026-12-17 · Local · Producer variation.** [PIP! pack retake](film-toolkit.md#pear-lands-last)
changed all 18 paths when the launch frame seeded the spray. Reusing
the approved pattern by fruit preserved them through the time shift.
Keep decisions in the production until two generators must exchange
identities or retained choices.

### D37

**2026-12-16 · Investigate · Camera selection.** [Wide to close r1](film-animation.md#ten-families)
compares a group transform with an authored camera change. Native
[selection tests](../../../ncf/conformance/README.md#camera-cuts) exist.
Check the moving subject and screen-fixed caption before and after
shifting the cut. The combined SDK outcome is unknown. If native selection
already suffices, isolate the missing authoring step.

**2026-12-16 · Trial · Named 2D views.** [Wide to close r1](film-animation.md#camera-and-framing)
moved a held selector with the same effect as a more involved group
construction. Reclassify as Timing. No source clock or placement
changes. A second reader chose SDK for both camera authoring jobs.
Keep Format for the portable selection rule. The Python trial exposes
it. Reopen if a change to the selected view must also retime the actor.

**2026-12-16 · Trial · Named 2D views.** [Stellar Parallax r1](stellar-parallax.md#what-the-reader-could-miss)
kept the projected offsets in Python and lost the shared camera in the
saved drawing. Keep spatial access separate from this selector. A depth
change after reopening should reproject all affected layers.

**2026-12-18 · Adopt · Camera cut.** [M14F](promotion-review.md#compositing)
Keep [camera selection](../../../sdk/python/tests/test_cameras.py) and
the [native switch](../../../sdk/parity/capabilities.md#authoring-and-native-evidence).
Reopen if a switch interrupts the subject's clock. Stellar's spatial
staging supplies no general rule for a lens or projected scene.

### D38

**2026-12-16 · Local · Subject framing.** [Shelf r1](film-animation.md#what-the-edits-changed)
reframed the same artwork with three ordinary tracks. A second reader
also chose Revision. The SDK supplies the keys. The project chose the
subject, margin and approach speed. Revisit a shared framing operation
if a second canvas size forces authors to repair the same margins by hand.

**2026-12-17 · Local · Layout.** [The two Cherry layouts](film-toolkit.md#the-printed-label)
changed the title-to-can displacement at the same instant. Uniform
reframing cannot reproduce the new direction. Keep manual staging and
reopen for repeated bounds or margin corrections across deliveries.

### D39

**2026-12-16 · Local · Picture-in-picture.** [Call r1](film-animation.md#reuse-one-source-in-two-layouts)
used ordinary placements with matching start and source frames.
Both speaker changes matched the two uninterrupted layouts. A second
reader also chose Placement and Library for the clock rule. The project
chooses inset size, entrance and corner. Keep the [speaker recipe](../../../sdk/python/examples/call.py)
local. Reopen if independently trimmed calls need the same mapping to
preserve sync after an in-point change.

### D40

**2026-12-16 · Trial · Source text.** [Night Express r1](film-animation.md#change-copy-in-place)
matched timed groups for two routes. A held string left one editable
label and a single key to change. A ticket used the same operation
inside a line. Keep the [copy track](../../../sdk/python/README.md#change-a-word-in-place-experimental)
experimental. A second reader distinguished the Timing rule from
Revision of a saved key. Reopen if a single switch repeatedly leads
authors to supply one key or to lose the final copy.

**2026-12-18 · Trial · Held copy.** The [second spelling](measurement.md#the-second-spelling)
and shorter retake matched intact labels across backward seeks. The
original live track restored the first capture exactly. Keep `value`
on the changing leaf. Independent motion stays under [D42](#d42).

**2026-12-18 · Adopt · Source text.** [M14F](promotion-review.md#lettering-and-layout)
The [copy revision](measurement.md#the-second-spelling) keeps one
editable run through a backward seek. Preserve the [held value](../../../sdk/python/tests/test_text_tracks.py).
Reopen if restoring copy changes an unrelated run.

### D41

**2026-12-16 · Trial · Animated type size.** [Morning r1 and the inherited size check](film-animation.md#give-one-word-room)
kept a word in the line while changing its advance. Scaling a separate
group would require positioning the neighbors. Keep the size track
experimental. A second reader raised Attachment for returning to the
line size. The existing span already inherits that size when its track
releases. Keep the cue under Timing and the inheritance rule with
the format. Reopen for emphasis that must preserve the original spacing.

**2026-12-18 · Trial · Released size.** The [Cherry span](measurement.md#the-second-spelling)
released to 38 after both peak edits. Keep reflow with the reader
and use transforms for emphasis at fixed spacing.

**2026-12-18 · Adopt · Animated type size.** [M14F](promotion-review.md#lettering-and-layout)
The [released size](measurement.md#the-second-spelling) moves its
neighbour where scaling a group cannot. Keep the [size track](../../../sdk/python/tests/test_text_tracks.py).
Reopen if releasing it loses the inherited size.

### D42

**2026-12-16 · Trial · Text selectors.** [BLOOM r1](film-animation.md#select-the-pieces)
placed a longer headline and moved each word of the subtitle. The
provider of the advance also determines which slices can stand alone.
Use Python to group these pieces, select both O's and set the stagger.
Keep whole-line replacement under [D40](#d40). Reopen if authors must
change the spelling in one saved text node while keeping those transforms.

**2026-12-18 · Trial · Movable words.** Adding punctuation to
[the second word](measurement.md#the-second-spelling) also moved
the first. Regenerate the layout and reuse the lift. Defer a mutable
word selector. The [warp refusal](measurement.md#m13-migration-and-checks)
left an empty group per attempt. Require unchanged bytes in M13.

**2026-12-18 · Trial · Placement recovery.** [M13D](measurement.md#m13d-results)
is **met** for a bound line and two refusals on the same draft.
Keep the eligibility check with the shape writer. Reuse the measured
line outside the warp, retain the original track and rebuild both
word positions for a spelling change. A rendered comparison alone
misses empty groups.

### D43

**2026-12-16 · Trial · Text on a path.** [Vinyl r1](film-animation.md#rename-the-record)
kept the same arc and lap through the rename. BLOOM needed a different
fit on the stamp and the wave. Reuse the existing follower and keep
spacing by measured advance in the library. A plain attached group
still suffices for a rigid label. Revisit if unchanged font size and
fixed physical tracking must survive a change to the path length.

**2026-12-18 · Trial · Rest positions.** [Bending the host](measurement.md#what-width-misses)
preserved the attached fractions. Changing the bound face could
invalidate them even at equal total advance. Keep `follow` on the
measured line. Revisit for fixed spacing on a changing path.

**2026-12-18 · Trial · Contour hosts.** [M13D](measurement.md#m13d-results)
kept the existing attachment rules. A circle can cross the end of a
lap. An empty polyline gives the word an origin but no travel.
Preserve the refusal on an empty or compound path. Checking clearance
and readable spacing stays with the caller.

### D44

**2026-12-16 · Trial · Action and play.** [Photo booth r1](film-animation.md#play-a-shared-gesture)
compared expanded keys with a single local clock and two plays.
Both approaches delivered the retake. Only the action kept the
six tracks together for a later edit to one start in NCF. Trial
group bindings on a scene action and a handle per play. Reopen when
a performance needs two independent gestures on the same property
or an editable channel outside a group.

**2026-12-18 · Trial · Action ownership.** [Two hops](authoring-handles.md#move-the-light-twice)
exposed a bare edit reaching both plays and a returned track adding
motion outside the action. Require an explicit creator for a new
contribution. Keep the returned track for local key replacement.
Check the [M13 migration](authoring-handles.md#m13-migration-and-checks)
before changing the private writer. [Six decisions](authoring-handles.md#six-decisions).

**2026-12-18 · Trial · Action selector.** The [paired check](../../../sdk/parity/README.md)
now refuses the three misdirected edits before changing both peaks
and moving just one return. Keep the property shortcut for one ordinary track.

**2026-12-18 · Trial · Retime one play.** [Nine flag edits](api-review.md#one-rig-nine-revisions)
kept the first play while the second recovered from a rate that left
too little time for both fades. Preserve the live occurrence handle.
Keep received overrides separate. [Six decisions](api-review.md#six-decisions).

**2026-12-18 · Adopt · Action and play.** [M14F](promotion-review.md#performance-and-repair)
Keep two plays on shared tracks and [retime one](../../../sdk/parity/capabilities.md#shared-edits).
Reopen if editing its fades changes the return or requires copying keys.
A received play still needs a safe selector under [D34](#d34).

### D45

**2026-12-16 · Trial · Delay on a copy.** [Twins r1](film-animation.md#direct-one-copy)
kept both paws in sync and shifted two blinks on the right. Slipping
the source also moves the wave. Changing the action moves both cats.
Expose the existing saved delay on the placement. Reopen if one copy
needs to postpone just its second play while sharing the full drawing.

**2026-12-16 · Trial · Per-play direction on a copy.** [Lucky cats r1](film-animation.md#pass-the-wave-through-a-crowd)
exercised that revision. Three placements per seat isolate a ripple
between two common cues. A delayed earlier play crossed the first
cut until the solo was shortened. Keep the saved delay for directing
all plays. Before adding a selector, try an overlapping gesture whose
original timing must survive intact and compare splitting the source
action with selecting one occurrence on the copy.

**2026-12-17 · Trial · Directing one copy.** [One blink](film-toolkit.md#one-blink)
matched at both rates with two placements and two actions, or with
six placements and one saved gesture. Delaying the original schedule
inside a window repeated the earlier blink. Reopen selection if a
recipient needs to move one play through a single placement without
restructuring the source.

**2026-12-17 · Trial · Action delay.** [M10E](received-artwork.md#direct-one-blink)
repeated the overlapping blink at both rates. One action delay still
moved all plays. A second action isolated the reply while a short delay
window replayed the first recovery. Keep the action scope. Revisit a
play selector only when restructuring a received schedule is disallowed.

**2026-12-18 · Trial · Direction on one copy.** [Miso's earlier wave](placement-time.md#what-stays-with-the-film)
is **met** with a shorter action delay on the middle placement. A
six-frame slip also changed the arrival and blink. Keep the action
control separate from [D12](#d12). Reopen for a single play within a
shared window that cannot be isolated without losing another gesture.
[Six decisions](placement-time.md#six-decisions).

**2026-12-18 · Adopt · Saved performance.** [M14F](promotion-review.md#performance-and-repair)
Keep the [paired direction checks](../../../sdk/parity/test_direction.py)
for one linked copy. Preserve explicit zero and independent release.
Reopen if the same name on another kind of input receives the edit.

### D46

**2026-12-16 · Trial · Group mask.** [Star Tide r1](film-animation.md#cover-the-stack-once)
is **met**. The sky swap preserved the opening and the sea. The
hand-authored wrapper matched. Duplicating half coverage on each
shot raised overlap alpha from 128 to 192. Trial one masked stack in
`nothing.edit` using existing evaluator coverage. Reopen if a cut
needs to take a dissolve across the boundary of the group.
[Six decisions](film-animation.md#six-decisions-for-masks).

**2026-12-17 · Trial · Stack construction.** [M5J](film-toolkit.md#removing-the-helpers)
reproduced the moving and stationary outlines with direct parent masks.
Keep stack placement checks. Prefer a direct group for one drawing.
Reconsider the helper if independent revisions need no shared checks.

**2026-12-17 · Trial · Glass coverage.** [M10F](authoring-playback.md#keep-the-stripe-frosted)
matched a fixed rectangle with a local mask. Group isolation passed
open but removed the visible frost. Keep the mesh dependency explicit
when the source can change. A local copy cannot follow it.

**2026-12-18 · Trial · Mask ownership.** A [pending mask](authoring-handles.md#when-a-refusal-protects-the-next-edit)
can prepare mode keys and retry its source. Once a different builder
installs, the losing mode track still accepts ineffective writes on
dev21. [M13A](authoring-handles.md#m13a-results) refuses both writes
and permits another correction on the installed mask. This leaves the
stack trial unchanged. [Six decisions](authoring-handles.md#six-decisions).

### D47

**2026-12-16 · Trial · Shared matte source.** [Airmail r1](film-animation.md#share-the-matte-artwork)
is **met**. Two copied drawings would require two edits after handoff.
One referenced shot allowed both groups to retain independent in-points
while the punch changed. The independent brush example preserved an
intervening layer. Trial the existing NCF sequence as an attachment
in a mask. Revisit if slipping one placement must update the other
without changing the drawing. That stronger question stays under
[D23](#d23). [Six decisions](film-animation.md#six-decisions-for-masks).

**2026-12-17 · Trial · Matte placement.** [M5J](film-toolkit.md#removing-the-helpers)
matched the two slips, revised punch and mode change with attached
sequences. Keep the carrier and clock checks together. A live dependency
on another placed layer would reopen [D23](#d23).

**2026-12-18 · Trial · Retry one child.** [A timed matte](api-review.md#the-two-mask-owners)
survived a failed last placement. Keep the original stack and shot on
retry. Correct the placement options in the guide. A live sibling
read remains [D23](#d23). [Six decisions](api-review.md#six-decisions).

### D48

**2026-12-17 · Trial · Project delivery library.** [Stellar Parallax r3](delivery.md#move-the-whole-project)
is **met** for one trusted author and a recipient folder on the same
machine. An explicit table and native input checks caught missing
brushes and sound. Checking the main index alone missed the cover and
alternate edit. Retain a local receipt for verifying a move. Compare
again with a second production using bound fonts on a different machine.
[Six decisions](delivery.md#six-decisions).

**2026-12-17 · Trial · Project delivery library.** [PIP! retail](pip.md#change-the-label-again)
is **met** for an independent recipient on the same Mac. The root alone
missed a font removed from the bumper. Delivery caught it. A new receipt
also accepted a structurally valid edit to the wrong cut. Keep approval
separate. Test a second machine and a changed installed font set in M8.
[Six decisions](pip.md#six-decisions).

**2026-12-17 · Trial · Delivery across package versions.**
[M8](artist-handoff.md#what-the-build-proved) preserved the old entries
and the new cut across dev19 and dev20. The earlier reader lacked two
needed behaviors. Check a supplied example on the receiving reader
and verify the package digest. A same-version install retained stale
instructions. The independent artist and changed host remain pending.

**2026-12-17 · Trial · Project delivery.** [Sail revision](producer-handoff.md#which-picture-plays)
is **met** for complete deliveries in two forms. A movie row refused
the overrun. A drawing ending in transparency remained legal. Test a
second author-declared coverage requirement before sharing the guard.
[Six decisions](producer-handoff.md#six-decisions).

**2026-12-17 · Trial · Reader acceptance.** [M10F](authoring-playback.md#where-the-first-failure-occurs)
changed a parent's eligibility by adding sound to a child. A successful
open missed a one-frame attachment error and a Metal crash. Keep receipt
scope, reader identity and sampled frames explicit. A mix needs its own
comparison.

**2026-12-18 · Trial · Recipient verification.** [PIP! retail handoff](delivery-review.md#four-pip-entry-points)
moved 43 files. Reusing an iterator after a refusal skipped the cover.
Require reusable extra entries. A [fresh operator](delivery-review.md#a-second-operator)
duplicated the verifier and missed links. Trial rechecking from the
trusted receipt fields. Drop the new call if a public route avoids both
copying the folder and duplicating validation. Changed-host verification
remains pending. [Six decisions](delivery-review.md#six-decisions).

**2026-12-18 · Trial · Moved delivery.** [M13E](delivery-review.md#m13e-results)
restored the PIP! cover after two refusals. The recipient checked a dev21
record with dev29 and rejected the wrong bumper, a linked parent and a
new manifest. Retain `nothing.delivery.verify` and reusable entries.
Recheck on another machine. Preserve the supplier's own evidence for
coverage and revision identity.

**2026-12-18 · Trial · Recipient verification.** [Afterglow](afterglow.md#what-survived)
added an unrelated fourth entry. The first receipt still verified the
three approved entries. Only the expanded receipt could detect a later
change to the lobby sign. Give each independently opened edit its own
font binding. Keep the list of approved entries with the producer.

**2026-12-18 · Adopt · Project delivery.** [M14F](promotion-review.md#editing-and-handoff)
Across [all three films](promotion-review.md#what-the-films-actually-used)
preserve every requested entry and cover. Keep [retry and reopen checks](../../../sdk/python/harness/delivery_pictures.py).
Reopen if a moved recipient loses a recorded dependency. A fresh receipt
can still verify a change to a protected frame.

### D49

**2026-12-17 · Trial · Polyline measurement.** [Stellar Parallax r4](coordinated-motion.md#put-the-light-on-the-trace)
and [By Air r1](coordinated-motion.md#visit-the-star-twice) are **met**.
One author needs all 205 observations and one needs two distinct visits
to a crossing. The independent cumulative sums produced the same files.
Trial one checked tuple of fractions with no timing or drawing side
effects. Reopen for animated geometry or a requirement to match a native
curve evaluator. [Six decisions](coordinated-motion.md#six-decisions).

**2026-12-17 · Trial · Vertex measurement.** The [M5J control](film-toolkit.md#the-lake-cut)
reproduced four telescope drawings with ordinary sums. Keep the
checked fractions per visit. This is the same production as r4.
Require native comparison before measuring a changing curve.

**2026-12-18 · Trial · Measurement inputs.** [Route inputs](discovery-inputs.md#three-collection-contracts)
are **met** with one explicit list for the path and `vertex_progress`.
Both refused ordinary generators unread. Keep their input form aligned
and their distinct empty-path behavior. Reopen widening if a necessary
ordered view loses information on conversion. The [signature comparison](discovery-inputs.md#which-hint-survives-a-second-caller)
found narrower hints rejecting ordinary lists. [Six decisions](discovery-inputs.md#six-decisions).

**2026-12-18 · Trial · Reusable inputs.** [M13C](discovery-inputs.md#m13c-results)
is **met** for the three stops, two detours and rejected edits. The same
list feeds both the contour and distance calculation. A partly consumed
list cannot replace three vertices with two. Keep the documented runtime
boundary and the broad read-only hint. Revisit if the wrapper conversion
loses necessary information or a narrower hint keeps all working callers.

**2026-12-18 · Trial · Distance and visits.** The [dock retake](measurement.md#back-to-the-dock)
matched keyed vertex indices for 129 marker frames with one cue per
vertex and no auto orientation. Sparse cues and facing diverged.
Keep checked local fractions for distance and stroke trim. Compute
before changing points. A delay alone reuses the result. Reopen on
evaluated curves. [Six decisions](measurement.md#six-decisions).

**2026-12-18 · Adopt · Vertex progress.** [M14F](promotion-review.md#motion-and-geometry)
[Stellar and By Air](promotion-review.md#a-calculation-that-earns-its-place)
need fractions in visit order. A new caller matched manual lengths
and recovered from zero travel. Keep [checked fractions](../../../sdk/python/tests/test_vertex_progress.py)
in recipes. Reopen on evaluated curves. Keep timing with the caller.

### D50

**2026-12-17 · Trial · Parameter and action discovery.** [Bird pair r1](inspection.md#what-can-this-bird-do)
kept both performances linked. The left bird stayed unchanged through
48 frames. An ordinary search for bounds also exposes spring outputs.
Read the same eligible inputs from a saved drawing and a frozen one.
Discovery can fail while [delay](#d45) works for a known name.
Reopen if a valid input and the reader disagree, or if correcting a
misspelled file input repeatedly costs an edit.
[Six decisions](inspection.md#six-decisions).

**2026-12-18 · Trial · Local declarations.** [M11](foundation.md#what-is-declared)
separates the declared camera, its selection and a same-named action.
Retain the narrow control read. A dormant member can be absent from
every sampled picture. Reopen if the declaration reader and native
eligibility disagree. No general tree access follows.

**2026-12-18 · Adopt · Control discovery.** [M14F](promotion-review.md#performance-and-repair)
Keep [local declarations](../../../sdk/parity/check.py) for saved and
authored inputs. A sampled picture can hide a dormant control.
Reopen if a computed output appears or a directable input disappears.

### D51

**2026-12-17 · Local · Selective ripple.** [Station recut](editorial-timing.md#move-only-the-followers)
is **met** in an author-owned draft. The caption follows Window and the
air vent stays booked. A native ripple moves both and owns its undo.
Discard a failed multi-row draft. Reopen if preserving unknown cues
through a selective move on an existing edit requires a host operation.
[Six decisions](editorial-timing.md#six-decisions).

### D52

**2026-12-18 · Adopt · Cover frame.** [M14F](promotion-review.md#placement-and-sampling)
The [late still](trial-01.md#what-ran-on-a-seek) needs no lead-in.
Keep [ordered request validation](../../../sdk/python/tests/test_source.py)
before invoking independent callbacks. Reopen if an invalid final address
runs the first call. A producer still chooses the actual cover.

### D53

**2026-12-18 · Local · Reading pause.** [M14F](promotion-review.md#editing-and-handoff)
The [restored pause](round-01/review.md#h01--a-mask-for-analysis-can-disappear-at-delivery)
keeps a reversible selection and the overlay. Retain the analysis mask
with the author. Revisit if a second transcript workflow loses source
timing on restore.

### D54

**2026-12-18 · Local · View quilt.** [M14F](promotion-review.md#editing-and-handoff)
The [packed views](round-01/review.md#h02--an-index-is-meaningful-in-its-own-dimension)
need separate time and view order. Keep packing with the supplier.
Reopen if independent producers need the same mapping across layouts.

### D55

**2026-12-18 · Retire · Match cut.** [M14F](promotion-review.md#editing-and-handoff)
A director can compare the reframed silhouettes. No demonstrated
rule accepts the correct match. Retire automatic approval. Reopen for
a measurable alignment check with an example the director rejects.

### D56

**2026-12-18 · Local · Still export.** [M14F](promotion-review.md#editing-and-handoff)
The [standalone export](round-01/review.md#what-ran-besides-the-two-reserved-jobs)
kept a transparent still without a project. Keep file selection local.
Reopen if a required dependency cannot resolve in that route.

### D57

**2026-12-18 · Adopt · Shared definition edit.** [M14F](promotion-review.md#editing-and-handoff)
[Recolouring a shared source](sources.md#s05) and the [received edit](../../../sdk/python/harness/received_pictures.py)
require preserving unrelated bytes and rejecting stale work.
Keep the single-source native patch. Reopen if the same repair requires
committing changes to two documents atomically.

### D58

**2026-12-18 · Retire · Rate conversion.** [M14F](promotion-review.md#placement-and-sampling)
The [different film grid](producer-handoff.md#which-picture-plays)
needs exact requests and decoder timestamps. Retire a second picture
clock in the writer. Reopen for a source timebase the evaluator cannot
address exactly.

### D59

**2026-12-18 · Adopt · Contour attachment.** [M14F](promotion-review.md#motion-and-geometry)
Keep [distance and facing](film-animation.md#distance-or-progress)
on the authored contour. The [dock reroute](../../../sdk/python/harness/pictures.py)
distinguishes distance from a vertex index. Reopen if the intended
tangent changes on a repeated seek.

### D60

**2026-12-18 · Adopt · Editable text.** [M14F](promotion-review.md#lettering-and-layout)
The [station sign](../../../sdk/python/experiments/station/README.md#change-the-sign-without-moving-letters-by-hand)
keeps copy editable. Preserve [literal text and spans](../../../sdk/parity/semantics.md#family-results).
Reopen if an unrelated span is rewritten. Layout of separate letters
remains a distinct question under [D42](#d42).

### D61

**2026-12-18 · Redirect · Backdrop refraction.** [M14F](promotion-review.md#compositing)
No demonstration here displaces a backdrop sample. Redirect to
the renderer. Require a moving plate with correct isolation, tile edges
and sharp later type before proposing an authoring control.

### D62

**2026-12-18 · Local · Coalescence.** [M14F](promotion-review.md#compositing)
The [common rim](foundation.md#when-two-windows-touch) works with
a shared outline. Leave construction with the author. Reopen when
two independent moving materials must survive contact and separation.

### D63

**2026-12-18 · Redirect · Range render.** [M14F](promotion-review.md#placement-and-sampling)
The [six requests](evidence.md#six-requests-four-paths) provide only
partial evidence. Redirect revision and completion accounting to the
renderer and host. Require a mid-batch revision with a precise receipt
for every delivered or refused request.

### D64

**2026-12-18 · Redirect · Cancel replacement.** [M14F](promotion-review.md#editing-and-handoff)
The [replacement rehearsal](../../../sdk/python/experiments/replacement/README.md#watch-the-change)
keeps the accepted export during cancellation. Leave acceptance with
the host. Require cancellation racing with completion on the same
revision before proposing a shared control.
