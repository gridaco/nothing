# Ring 0 decisions for the internal design review

**15 December 2026 · Nine scoped invariants ratified for internal use.**
[Standing method](archetypes.md) · [Independent study](archetype-study.md) ·
[Coverage](#coverage-and-residual-cases) · [Owning contracts](../spec/README.md)

**[M11 · 18 December 2026](sdk-harness/foundation.md).** Keep all nine
rules. Each still distinguishes outcomes outside the first five trials.
The [case index](archetype-index.md) now names the applicable rules,
operations and limits per heading. The revisions here clarify scope.
They do not amend any saved format or promise public support.

Ring 0 records what a design must preserve when it claims a particular
behavior. A tool that returns pixels can omit the original edit targets.
A tool that promises editable handoff must account for them. The same
test applies to a library, an external producer and a native evaluator.

Each **decision** below binds that internal comparison within its stated
scope. Only the cited owner can change file meaning, evaluation, API
availability or authority. **Open** claims remain outside Ring 0. A
conformance case gives an expected result. A linked experiment reports
what was observed under its own conditions. The [development checks](../../sdk/python/harness/README.md)
exercise selected cases. These decisions introduce no public guarantees,
package boundaries or mandatory interfaces.

## R0.1

**Authored identity and revision.** For edits to received work, identify
the owning revision, write site and affected uses. Preserve unrelated
work to the extent promised by that editor. If the target is ambiguous
or stale, obtain a new selection or report a conflict before applying
the change. The format owns source identity and preservation. The editor
owns the selected target and [revision check](../spec/editor-session.md#addressing-and-state).

Two equal paint values on different strokes remain [distinct edit
targets](../../ncf/spec/README.md#source-preserving-editing). Changing one
existing attribute replaces only its value. Editing a
[shared child composition](../../timeline/spec/README.md#a-composition-placed-in-another)
affects both uses. Test a proposed detach by editing the original again.
The detached use must keep its own value.

In the [received return trip](sdk-harness/received-artwork.md#isolate-the-return),
the selected drawing stayed byte-identical while a changed index
introduced a second reader. Check every input on which the promised
scope depends, including the reference owner. One row can serve two
occurrences. A handle on a live draft has no identity in a reopened file.

**Open.** Persistent correspondence through arbitrary reordering, overrides
and detachment needs its own contract. In the [head and map experiment](sdk-harness/evidence.md#what-disappears-with-the-last-target),
removing the last target made a missing part indistinguishable from one
never included. Recovery needs an independent expectation or a human choice.

## R0.2

**Geometric reference.** For an editable attachment, keep the locator
and resolve it against the sampled host geometry in the specified space.
The format defines valid hosts, orientation and degeneracy. The evaluator
applies the [specified diagnostics and fallbacks](../../ncf/spec/attached-drawables.md#what-is-reported).
For instance, a strict reader rejects competing locator kinds. A
zero-width rectangle still has bounds.

**Static counterexample.** Give two identical cards a left edge at 40
and width 80. Keep both badges inside their respective cards with the
same paint order. Attach one at the right edge and stamp the other at
x = 120. Reopen without the helper and widen both to 180 while keeping
the left edges fixed. Expect 220 and 120. A design storing only the
initial positions fails. The
[animated control](sdk-harness/evidence.md#same-pictures-different-edit)
matched all 21 original frames before the width edit. The independent
[road arrow](../../ncf/conformance/attached-drawables/01-road-arrow.expect)
also tests a change of bearing from 0° to 90°.

Evaluate the locator against geometry at the same time. A held
[third vertex](sdk-harness/authoring-playback.md#recover-one-bad-frame)
arriving one frame later than its follower invalidates only the early
sample. A valid open cannot establish registration at every instant.

**Open.** A repainted mesh can offer two plausible attachment sites.
Choosing a replacement triangle requires correspondence or repair policy.

## R0.3

**Placement and clocks.** Within the current unit-speed placement models,
test membership in each parent interval `[start, end)` before mapping
`local = in + parent − start` in common units. Keep each occurrence path
when reporting uses. A source instant can have zero, one or many answers.
The [timeline](../../timeline/spec/README.md#in-point) counts in-points
on the containing grid. [NCF sequences](../../ncf/spec/sequences.md#resolving-a-composition-at-time-t)
map enclosing time and diagnose an unavailable finite source window.

In the [nested case](../../timeline/conformance/README.md), parent frame
10 reaches child frame 4 and the card at ⅓ second. Frame 16 contributes
nothing. Slip the child window so an annotation lands exactly at its end.
The [marker](../../timeline/spec/README.md#timeline-markers) disappears
from that use and remains authored. In a split edit, incoming sound can
already contribute while the outgoing picture is still active.

Preserve the edit's stated relationship. A [crop](sdk-harness/editorial-timing.md#predict-the-head-trim)
keeps local time at retained parent instants. A move keeps the selected
source window. Apply a reported, clipped in-point once. A disabled row
still counts toward project duration. Keep delivery coverage, enabled
structural use and contribution to a picture or mix distinct.

**Open.** Retiming can require a different relation. Structural membership
alone cannot establish visibility through a mask or audibility after mixing.

## R0.4

**Authored addresses and sampling.** Keep an authored address in its
own units through a preserving edit. Distinguish the requested instant,
the grid and selection rule, and the resulting sample or interpolated
value. The authoring format defines key semantics. The media evaluator
or producer owns the supported selection policy.

At 30 fps, frame 12 precedes ½ second. At 24 fps [the two keys
coincide](../../ncf/conformance/README.md#property-animation-cases) and
require a diagnostic on the same track. A 24 fps child ramp from 0 to
24 in one second gives 0.8 at 1/30 second. Rounding to a child frame
would give 0 or 1. For [footage](../../ncf/spec/sequences.md#resolving-a-composition-at-time-t),
the containing presentation interval selects the picture instead.

In [Sail](sdk-harness/producer-handoff.md#which-picture-plays), two film
frames show picture 1003. Neither samples its start. A source can cover
every requested frame start while falling short of a continuous interval.
State which set the producer promised.

**Open.** Arbitrary resampling and exposure policies need separate
decisions. The [native request contract](../spec/render-requests.md#sources-and-samples)
excludes fractional-frame sampling with authored exposure.

## R0.5

**Required inputs, state and extent.** For a deterministic result,
distinguish the requested region and instant, possible output extent,
and required inputs in space and time. Under identical dependencies
and evaluation settings, supported seek orders and partitions must
agree within the owner's stated tolerance. The evaluator must supply
the required boundary conditions or report the unsupported exact result.

A [backdrop blur](../../ncf/spec/filters.md#backdrop-blur) can read a
bright pixel just outside a tile. Changing the split must preserve the
pixels at the join. A shadow can extend the output past its source.
For [aligned audio](../../ncf/spec/sequences.md#audio-sampling-and-mixing), splitting
an export preserves the root sample grid. Restarting the grid at each
chunk can shift a contribution.

The [two performances](sdk-harness/foundation.md#which-answer-can-be-reused)
agree on source, instant and current support position. The earlier
motion differs. Preserve each effective performance's history up to
the relevant reset, including motion before the trim.

**Open.** A detector with release and a display trace surviving a cut
need their own state and reset rules. Change only earlier speech or a
prior flash and seek to the same instant. A bounded window of decoded
source pictures can miss both changes. The [history comparison](archetype-study.md#what-does-evaluation-require)
leaves replay, checkpoints and new programmable inputs to their owners.

## R0.6

**Scope and combination.** For assembled outputs, preserve the specified
input roles, isolation, order, coverage and arithmetic. The format defines
the operation and the evaluator executes it. A required operation outside
the supported profile must be identified before claiming an exact match.

In the [frosted panel case](../../ncf/conformance/backdrop/panel.nothing)
the white stripe enters the backdrop and the later yellow stripe stays
sharp. Move the yellow stripe before the panel and check that it blurs.
In an [aligned child mix](../../ncf/spec/sequences.md#audio-sampling-and-mixing),
two samples
of 0.75 with compound gain 0.5 contribute 0.75. Clipping the child first
gives 0.5. Both errors can occur with all the correct inputs available.

Check the assembly boundary itself. [Isolating a parent](sdk-harness/authoring-playback.md#keep-the-stripe-frosted)
can remove the backdrop. Moving the blend from the scene into separate
film tracks can change its working space.

**Open.** Shared glass rims, additional blend modes and native stem taps
need their own combination or routing semantics. A finished sum loses
the individual contributions.

## R0.7

**Observation.** For a claimed measurement, identify the subject,
quantity, units and evaluation stage. Include the revision, occurrence,
instant or interval where the observation depends on them. The
measuring owner must distinguish an unavailable quantity from a
different reading.

At one film frame [two placed dots](sdk-harness/evidence.md#one-source-two-answers)
sample the same part at frames 60 and 108. Their pixel centers can
check placement but cannot supply a post-simulation angle. The
[host meter](../spec/host-protocol.md#master-audio-meter) returns and
clears device sample peaks since the previous pull or reset, independently
of picture revision. An empty interval gives zeroes. A peak between
stored samples can escape that measurement.

The [first reader](sdk-harness/runtime.md#the-cold-cut) checked one
trim. [M10C](sdk-harness/native-evaluation.md#which-angle) checked
two trims in one film and separated authored, solved local and world
angles. A [line advance](sdk-harness/inspection.md#will-the-label-fit)
can be measured before placement. A [declaration](ring-1.md#p13)
is an observation of the document itself. It needs no sample clock.

**Open.** Reconstructed true peak and integrated programme loudness
each require their own procedure.

## R0.8

**Requests and reuse.** Distinguish sample address, submission, admitted
work and outcome according to the provider's contract. Reuse may
substitute for evaluation only when permitted and observably equivalent,
including required history, output settings, diagnostics and promised
effects. If equivalence is unknown, evaluate again or decline the claim.

The [Python trial](../../sdk/python/README.md#ask-for-source-frames-in-any-order)
calls the producer twice for two equal entries. A changing producer
exposes a cache that skips the second call. A later exception leaves
earlier effects possible. A [native request](../spec/render-requests.md#admission-and-completion)
can be refused before admission. An admitted request settles once, even
in a cancellation race. A refused replacement leaves earlier work eligible.

Check result identity separately from work saved. In [Night Line](sdk-harness/native-evaluation.md#what-the-evaluator-reused),
one calculation could supply two answers with distinct occurrence paths.
The [ordered callback](sdk-harness/producer-handoff.md#what-ran-again)
could produce different answers for repeated entries.

**Open.** No universal cache key follows. A changed pre-trim impulse
can invalidate an angle at unchanged time. Conversely, a [marker-only
edit](../spec/host-protocol.md#live-project-reload) can preserve a
picture already in flight.

## R0.9

**Retention and authority.** Distinguish what the producer can replay,
what it can regenerate, which inputs it can identify and who may select
the accepted revision. A completed candidate confers no authority to
replace another. Apply the host's acceptance rule and preserve the
previous selection on a rejected transition.

A [retained movie](sdk-harness/evidence.md#can-a-prepared-movie-answer-the-film)
answered all twelve film frames after the input folder moved. It cannot
establish the provenance of the original drawings. Regeneration requires
the relevant inputs, recipe and evaluation conditions. A [rejected
reload](../spec/host-protocol.md#live-project-reload) keeps the accepted
inspection and parked picture. An uncached frame can still require
the original media.

This distinction was observable after a [rejected reload](sdk-harness/producer-handoff.md#after-a-rejected-reload).
The parked frame survived while a first visit to frame 371 failed after
a destructive overwrite. A promise of continued playback requires the
previous inputs to remain obtainable.

**Open.** Durable approval across writers needs an explicit owner and
conflict rule. Start B, approve C, then finish B. Under [conditional
replacement](rfcs/0015-scripted-sources.md#refresh-without-losing-the-cut),
B must fail against its superseded predecessor. This stronger proposal
requires separate adoption.

## Coverage and residual cases

Each row covers **every heading** in the linked group of the
[case index](archetype-index.md). The list is the union of the rules
identified by the individual edits in that group, including unsupported
effects. These checks grant no implementation
status. The last count excludes the six [first-trial](sdk-harness/promotion-01.md)
headings *Hard cut*, *Chapter marker*, *Find uses*, *Animate on twos*,
*Stagger* and *Bake a drawing sequence*.

| Case group | Rules to check | All | Remaining |
| --- | --- | ---: | ---: |
| [Authored identity](archetype-index.md#authored-identity) | R0.1, R0.2, R0.3, R0.4, R0.7, R0.9 | 9 | 9 |
| [Occurrences and intervals](archetype-index.md#occurrences-and-intervals) | R0.1, R0.3, R0.4, R0.6, R0.7 | 8 | 5 |
| [Selecting samples](archetype-index.md#selecting-samples) | R0.1, R0.3, R0.4, R0.5, R0.7, R0.8 | 8 | 7 |
| [Properties and cues](archetype-index.md#properties-and-cues) | R0.1, R0.3, R0.4, R0.5, R0.6, R0.7 | 15 | 14 |
| [Geometric relationships](archetype-index.md#geometric-relationships) | R0.1, R0.2, R0.4, R0.7, R0.9 | 7 | 7 |
| [Spatial inputs and coordinates](archetype-index.md#spatial-inputs-and-coordinates) | R0.2, R0.4, R0.5, R0.6, R0.8 | 17 | 17 |
| [Scope and combination](archetype-index.md#scope-and-combination) | R0.1, R0.2, R0.3, R0.4, R0.5, R0.6 | 15 | 15 |
| [Temporal inputs and state](archetype-index.md#temporal-inputs-and-state) | R0.3, R0.4, R0.5, R0.6, R0.8 | 9 | 9 |
| [Measurement](archetype-index.md#measurement) | R0.1, R0.3, R0.4, R0.5, R0.7, R0.8 | 5 | 5 |
| [Requests and completion](archetype-index.md#requests-and-completion) | R0.4, R0.7, R0.8 | 2 | 2 |
| [Keyed inputs and deliveries](archetype-index.md#keyed-inputs-and-deliveries) | R0.1, R0.3, R0.4, R0.6, R0.7, R0.8, R0.9 | 8 | 7 |
| [Authority and acceptance](archetype-index.md#authority-and-acceptance) | R0.1, R0.3, R0.8, R0.9 | 4 | 4 |
| [Recipes and judgment](archetype-index.md#recipes-and-judgment) | R0.1, R0.3, R0.4, R0.6, R0.7 | 3 | 3 |
| **Total** | **13 groups** | **110** | **104** |

The [five M2B edits](sdk-harness/five-edits.md) added three property
cases, one geometric relationship and one measurement. The original
comparison covered 88 headings and retained 82 after exclusion.
On 16 December the [film and animation review](sdk-harness/film-animation.md)
added six questions to the 93-heading M2B set. Reproducing procedural
variation requires the seed and stable item identity among the inputs
under R0.5. No new invariant follows from collecting these cases.

On 17 December the [M9 audit](sdk-harness/completeness.md) added
eleven headings to the 99-case comparison. The remaining set grew from
93 to 104. A declared input belongs to a revision under R0.1, even when
its value varies over time. Its [operation classification](sdk-harness/domain-ledger.md#d50)
was open at M9. M11 classified the document-local read separately
after testing dormant cameras and hidden cues. Apply R0.3 as well when
examining shared performances and matte clocks.

Production owns the expected delivery keys. A duplicated view can hide
a missing one in a count. Whether to key by view, stem or recipient
depends on the delivery brief. A lower third combines editable copy,
timing and scope under R0.1, R0.4 and R0.6. A match cut and room tone
can use placement and measurement under R0.3 and R0.7. The director
or listener judges continuity.

All groups, all nine rules and all fifteen [capabilities](ring-1.md)
survive removal of the first trials. That checks coverage
independently of those choices. It gives no count of independent users.
Reopen a decision on one conflicting case. Preserve the old scope,
the counterexample and the [owning contract's decision](topology.md#the-saved-film).
