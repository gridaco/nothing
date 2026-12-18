# Which operations does a film actually need?

**M11 · 18 December 2026 · Internal foundation review · Private dev21**
· [110 decisions by heading](../archetype-index.md)
· [Ring 0](../ring-0.md) · [Ring 1](../ring-1.md) · [Milestones](milestones.md)

**Keep the nine invariants. Retain P01–P12 and give three existing
capabilities their own contracts in the review.** An author can read
what a drawing declares, ask how wide a line will be in a particular
edit, or read a joint after its spring has moved. These are P13, P14
and P15. Each can be wrong while a neighbouring operation succeeds.
None implies a new Python export, file feature or general evaluator.

The most actionable authoring gap is smaller. A helper receiving an
unfamiliar handle cannot check the clock it will actually write against.
Compare exposing just that fact with keeping the owner alongside the
handle in [M12](#handoff-to-m12).

## How the inventory was reconciled

We kept the [M9 population](completeness.md#what-was-counted), including
the 45 production-only headings. The two ledgers share eight names.
For each heading the [case index](../archetype-index.md) pairs a change
that could expose a mistake with the rules at risk, contributing
operations, a route and its limit. When one name covers two jobs, keep
both meanings. For example, an owned luminance mask works while reading
an arbitrary placed sibling needs more information.

| Route for the distinguishing edit | All | Without the first five trials | What to do |
| --- | ---: | ---: | --- |
| Direct | 22 | 21 | Use the named operation at its owner. Some are native only. |
| Compose | 48 | 43 | Combine existing answers with explicit caller inputs. Compare the plain implementation before promoting a helper. |
| External | 33 | 33 | Keep the deciding step with the specialist, producer, operator or creative owner. |
| Open | 7 | 7 | Identify the missing guarantee and the test that would settle it. |
| **Total** | **110** | **104** | D01 contributed two of the original six headings. |

The exclusion leaves all 13 groups, every invariant and every named
capability represented. This tests dependence on the original selection.
It cannot establish independent demand. For example, the spring cases
include an analytic producer and a native measurement. Only the latter
requires a solved reading. At M11 the [SDK register](domain-ledger.md#register)
had 65 terms, 51 decisions, 55 shown, eight partial and two without a
demonstration. [M14F](promotion-review.md#decisions-by-job) added 13
decisions without changing those grades. Only the [glass comparison](#when-two-windows-touch)
changed a grade here. The 110 routes are design judgments. Executed
examples carry their own evidence.

## What breaks if a rule is removed?

Keep the [original scopes](../ring-0.md). Each comparison below holds
a tempting substitute fixed while the requested answer changes.

| Rule | Substitute that would give the wrong answer | Independent check |
| --- | --- | --- |
| R0.1 Identity | Identical scene bytes mean the same audience for an edit. | Change only the index so another row starts reading the copy. [Refuse the stale plan](received-artwork.md#isolate-the-return). |
| R0.2 Geometry | A stamped point follows its host. | [Resize the button](received-artwork.md#keep-the-cursor-on-the-button) around its pivot. Compare the cursor with the new edge. |
| R0.3 Placement | Matching film length preserves the same material. | [Crop and move](editorial-timing.md#predict-the-head-trim) disagree at frame 6. Check both source endpoints and the excluded end. |
| R0.4 Sampling | Search for a picture's start to find every display of it. | [Picture 1003](producer-handoff.md#which-picture-plays) appears twice between 30 fps ticks. Verify the containing intervals. |
| R0.5 Inputs | Current support position determines the pose. | Delay one step. [Compute the two turns](#which-answer-can-be-reused) from motion before the request. |
| R0.6 Scope | A successful render preserves the intended composite. | Compare [isolated glass](authoring-playback.md#keep-the-stripe-frosted) with both a clear and a frosted rectangle. |
| R0.7 Observation | Ink width determines text advance. | [Append a space](inspection.md#will-the-label-fit) without changing the painted line. Compare the advance with the editor's layout. |
| R0.8 Requests | Equal times permit one invocation. | [Count callback effects](producer-handoff.md#what-ran-again) separately from the work saved on a repeatable native source. |
| R0.9 Authority | A completed result or a warm preview establishes continuing availability. | [Finish B after C](../../../sdk/python/experiments/replacement/README.md#watch-the-change) and [seek to unseen 371](producer-handoff.md#after-a-rejected-reload). Check selection and retained bytes separately. |

A new rule for “validity” would collapse several of these distinctions.
[M10F](authoring-playback.md#where-the-first-failure-occurs) separates
an immediate argument error, an incomplete draft, a file accepted by
the writer, a resolved project, an individual sample and an approved
result. A one-frame bad vertex can survive open. Adding a WAV in a
child can invalidate an unchanged parent gain track. One nine-stop
ramp still crashes the GPU painter. The [CPU workaround](authoring-playback.md#the-nine-stop-ramp)
does not close that renderer issue. Keep the stage, owner, revision,
profile and samples checked with the observation.

## What is declared?

An artist supplies a character with a named performance. Before
directing a copy, the author needs the names and eligible controls,
even when no play is active. P04 captures the source. P07 projects
placements. P08 evaluates an authored value. P12 changes received work.
None of those answers lists what the source itself offers. Compare
three subjects for [P13](../ring-1.md#p13).

- [Actions and parameters](inspection.md#what-can-this-bird-do) can
  share a name. A bounded spring output must stay out of the input list.
  A parent referencing a child does not acquire the child's declarations.
- [Camera trial](../../../sdk/python/harness/received_pictures.py).
  Add an unused camera called `detail` to a drawing with an action
  called `detail` and a camera called `wide`. The frozen camera list
  grows from one to two. No picture changes at 4, 3, 7, 4. Cut to
  `detail` at 4. The list stays fixed and only 4, 7, 4 change. The
  action remains available across all three revisions.
- At 24 fps, put a child ruler point at ½ s. A parent showing child
  [0,12) projects no such point. Slip to [12,24) and it appears at
  film frame 0 with the original seconds address. Slip back and it
  disappears. We checked `n4 inspect --check-inputs` on all three.
  The [format reader](../../format/tests/markers.rs) can still read
  the child's own marker independently.

The declaration belongs to a revision and kind. Keep the original
units, owner and scope. An unreadable document cannot answer “none”.
Classify [D50](domain-ledger.md#d50) as **Declaration**. Use
`edit.controls` for supported controls, ordinary parsing of known valid
NCF for camera IDs and the timeline reader for markers. The operation
does not imply one universal returned type.

## What a borrowed handle knows

[M10D](library-composition.md#what-survives-a-refusal) found a partial edit.
A helper appended a span before discovering that the scene had no rate.
The span remained in the draft and retry could duplicate it.
We tried a [meter](../../../sdk/python/harness/test_composition.py) on a
borrowed group. Key the bar's width at frame 8 and ½ s. All three scenes
support animation.

| Owner rate | Frame 8 | Outcome of the second key |
| --- | --- | --- |
| 24 | ⅓ s | Accepted |
| 24000/1001 | 1001/3000 s | Accepted |
| 16 | ½ s | Refused at the coincident address. Retrying at ¾ s works. |

Rehearsing at an assumed 24 fps let the addition proceed on the
16 fps target. The rectangle remained after the track failed. A retry
left two bars. Rehearsing at the actual rate kept the target intact.
After retry, the next width edit matched a single clean construction.
A pending action could prevent freezing the owner to discover its rate.

This is a second design case. The original meter author owned a scene.
We have no second independent adopter requesting a borrowed-handle API.
Keep owner and clock together for now. For unknown handles compare a
read-only exact rate or absent-clock answer on the actual container
against refusing borrowed targets. A Boolean loses the 16 versus 24
distinction. Equal rates cannot establish common ownership. A clock
read alone cannot make a compound edit atomic.

## What is complete?

**Occurrences.** The resolver owns the entry, capture, definition catalog
and clipped path records described by [P07](../ring-1.md#p07). For an
enabled picture use with project interval [a,b) and adjusted head h,
the candidate film tick for source seconds t is `a + t × film_fps − h`.
Return integral ticks in [a,b) with every matching path. A forward scan
checks the result independently. Preserve unknown definition, unavailable
report and known definition with no matches. An offline answer belongs
to the supplied capture. [Station, Mist Cuts and Route Card](editorial-timing.md#find-the-affected-pictures)
cover lost hits, a nested slip and simultaneous hits.

Opening [Route Card](../../examples/route-card/README.md) reports two
route rows. Opening the thumbnail by itself reports the thumbnail as
the sole definition while reading both route and map as inputs. An
occurrence search alone cannot prove that a file has no other readers.

**Available media.** Distinguish the complete numbered delivery from
the exact interval the editor needs and the presentation samples it
selects. [Sail](producer-handoff.md#losing-a-file) needs unused 1010
in the order. [Camp](film-animation.md#keep-the-cut-fixed) uses the
same day artwork for 54 or 53 declared frames. Twelve frames of dissolve
work with 54, fail with 53, then ten work with 53. The producer knows
the promised supply. P06 maps the requirement. A last animation key,
a valid transparent frame and the presence of a file cannot imply it.

**Issued chapters.** Rebuild a known [Station](editorial-timing.md#rebuild-the-chapters)
schedule and issue ruler cues last. The live draft cannot revise them
by adding a duplicate ID. On a received cut, [`setMarker`](../../spec/editor-session.md#marker-views-and-edits)
already supplies the P12 edit. We changed Window 270 → 258, refused
Harbor on stale revision zero, then changed Harbor 384 → 372 on the
fresh revision. Passing the labels explicitly preserved them. Two
undos restored the exact CRLF input including an unfamiliar seconds
range, comment and unrelated cues. No one-step transaction was tested.

**One use.** Select the reference by entry, owning file revision and row.
The [format parser](../../format/src/index.rs) can locate the written
reference token. A clipped occurrence path alone cannot safely address
that token. One child row can reach returns at 60 and 156. To separate
only 156, fork the shared ancestor or ask for a narrower selection.
On a detached delivery, preserve relative dependencies, check destination
occupancy and compare all declared readers with the reviewed versions,
even for a no-op. Reopen and change the original again. The host must
recheck before accepting a live edit. An intervening writer can win a
manual check-then-save race. [P12](../ring-1.md#p12) supplies no
multi-file atomicity or automatic undo for an outside script.

## Which answer can be reused?

**Line layout.** [P14](../ring-1.md#p14) is independent of P01
construction and P09 pixels. With the same requested family the label
measured 301.938 or 291.270 in two bindings. Installed Arial gave
289.386. An unplaced line needs its chosen entry and resolved face,
without any occurrence or film instant. Safe pieces must be measured
again after a rename. A caller-supplied polyline's [progress](coordinated-motion.md#visit-the-star-twice)
also needs no playback. Its distances are derivable from the points
and ordered visits, so D49 needs no text or native measurement service.

**Motion.** [M10C](native-evaluation.md#what-the-evaluator-reused)
saved integration steps across different trims with identical inputs.
M11 changes the performance at the same source instant. In the
[paired source](../../../ncf/conformance/performances/02-pair.nothing)
both supports reach x = 24 by frame 7. One step began six frames later.

| At 7/24 s | Left | Right |
| --- | ---: | ---: |
| Authored local bob rotation | 0° | 0° |
| Local rotation after the spring | −15.331871° | +28.647890° |

A single answer keyed by file and time fails. The [Rust comparison](../../../sdk/python/experiments/swing_pair/tests.rs)
checks backward and repeated reads against fresh samples at the
appropriate phase. The first delayed impulse is 24/48 radians.
Sixteen independent preview angle readings agreed within 0.000001°
with the [discrete recurrence](../../../sdk/python/experiments/swing_pair/verify.py).
All 48 preview PNGs also matched fresh reverse-order requests.
The second placement has an unrelated blink input. Its bob agreed
with the delay-only calculation.

The [native painter](../../engine/src/render/ncf/rig.rs) already separates
prepared motion by revision, host list and saved inputs. Keep that
conservative boundary. These results give no general rule for merging
different host assignments. P08 answers the authored sample. [P15](../ring-1.md#p15)
is the narrower solved reading. Neither a hidden joint's pixels nor
the world angle returns that quantity.

## When two windows touch

Two finished outlines leave a seam. We initially counted coalescence as
an open rendering question. The [NCF Boolean rule](../../../ncf/spec/graphics.md#boolean-geometry)
already lets the author combine the moving regions before painting.
Keep both rectangles editable. Give the union one stroke and one backdrop
blur. No new shader operation is required for this edge.

In the [two-pane test](../../../sdk/python/harness/glass.py) each pane is
32 units wide. N4 matched a single 64-unit rectangle at contact and a
56-unit rectangle during overlap. The independently stroked pair differed
at both instants. The clear controls also differed. At frames 0, 3 and 4,
the panes were apart and the union matched two separately painted panes.
The [strict batch](../../../sdk/python/harness/graphics_limits.py) requested
1, 0, 2, 4, 1, 3, 2. A separate retake changed the stripe color and moved
a thin line above or below the glass. All four combinations produced
different pairs of frames. Each matched its own reference on fresh seeks.

The [standalone previewer](../../../sdk/python/harness/graphics_preview.py)
refused the derived Boolean stroke at contact and painted the single
rectangle. Keep that reader limit explicit. The experiment covers the
shared rim. Bending the stripe across the glass edge remains open.

## Seven open relationships

These are the Open rows in the case index. Each smaller approach loses
one particular fact. They imply no approval for a new SDK primitive.

| Heading | Smaller route and owner of the missing guarantee | Independent check before extending |
| --- | --- | --- |
| Instance override | A producer's keyed role table handles reordering. The producer must distinguish a hidden role from permanent removal when correspondence disappears. | Hide, restore and remove the role. Report unmatched edits on removal, never apply one to a neighbour. |
| Mesh pin | A supplied triangle and reviewed correction work on known art. [The artist or rig owner](received-artwork.md#repair-after-another-edit) must resolve ambiguous correspondence. | Repaint with two plausible contacts. Refuse a stale choice, then check contact and the later independent lift. |
| Backdrop refraction | Blur cannot read a displaced coordinate. The [renderer](../rfcs/0016-programmable-rendering.md#what-the-host-and-author-exchange) must supply scoped backdrop reads. | Move a patterned plate behind the lens. Compare full and tiled results while keeping later letters sharp. |
| Screen and Add | Screen already works. Addition requires an explicit color space and range rule from the paint owner. | In one space two opaque 0.5 channels yield 0.75 under Screen and 1 under Add. Test alpha separately. |
| Track matte | [Independent mask references](film-animation.md#where-a-placed-layer-still-differs) share art. The evaluator would need a live read of one placed sibling with clock, transform and cycle rules. | Slip just the matte placement. Check every follower, an unrelated copy and a cyclic proposal. |
| Phosphor persistence | Source-only history stops at the cut. A display processor owns persistence and reset through a change of shot. | Flash, cut to black and seek cold. Compare with uninterrupted playback and a version with the flash removed. |
| Stems | An external mixer can retain buses. A final sum cannot supply the missing routing and capture points. | Export aligned buses, mute one and compare a recombination under the specified processing and clipping policy. |

Keep two stronger requests separate from the narrow cases that work.
A [known received play](film-animation.md#select-the-second-wave)
can be patched after checking its schedule. A [single play on one linked
copy](received-artwork.md#direct-one-blink) still lacks an override.
An operator can refuse a late take. Durable approval across writers
requires [conditional selection](../rfcs/0015-scripted-sources.md#refresh-without-losing-the-cut).
Neither justifies widening P12 by default.

## Handoff to M12

Start with the [six questions](design.md#six-decisions-for-every-proposal)
on live handles, mixed-unit keys, target clocks, errors and retries.
Then compare the placement verbs together, followed by discovery,
measurements, delivery and library helpers. Include all declared exports,
returned handles and candidates, including the ones with no new API
recommendation. Preserve the [18 paired behaviors and precision regression](authoring-review.md)
and existing editor import. Record migration cost before implementation.

The [surface scan](../../../sdk/python/experiments/inspect_surface.py) on
dev21 still finds 32 declared exports and 59 types with 195 distinct
member names. No SDK, format, native or distribution change was made
for M11. The [M8 artist session](artist-handoff.md#artist-session)
and public decision remain pending.

## Repeat the review

From `n4/` run `python3.13 -IB wg/sdk-harness/check_ledger.py`. The
checker verifies the inventory join, one comparison per heading,
references to both rings, route vocabulary, access map, rule unions
and the exclusion check. It cannot judge the evidence or derivations.

The [development harness](../../../sdk/python/harness/README.md) on
private dev21 passed 26 portable cases per CPython 3.11–3.15. The
combined run on CPython 3.13 and Apple M4 Pro with Metal passed 50
Python cases and two Rust tests, including the default cases, the
standalone preview comparisons and the swing recurrence. All nine
[Station cases](../../../sdk/python/experiments/station_recut/README.md)
also passed, including the inverse and forward searches. The camera,
meter, glass and paired motion controls stay in the harness. Scratch projects,
larger sweeps and pictures stay local.
