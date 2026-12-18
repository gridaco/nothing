# First five operations for ratification

**Recommendation for internal trials · 15 December 2026** · [Full inventory](inventory.md) · [Selection rules](domains.md#how-to-choose-a-promotion) · [Decision history](domain-ledger.md#decisions-by-id)

**Decision · 15 December 2026.** All five scopes below were provisionally
ratified for internal comparison. This preserves the original case for each
vote. The [consumer contracts](contracts-01.md) and [comparison with the
foundation](reconciliation-01.md) are proposals for review. No implementation,
public names or package boundaries have been approved.

The question for each vote is whether to share the stated behavior across
projects. Ratifying one gives it a place in a consumer experiment. Public
support needs a separate decision after independent use. No import, native
operation or format change is approved here.

| Order | Proposed promotion | What the author gets back | Strongest smaller alternative |
| --- | --- | --- | --- |
| 1 | [Assemble a cut list with chapters](#cut-list) | Adjacent placements and markers derived from one schedule | Accumulate lengths in a loop |
| 2 | [Find every use of a source instant](#find-uses) | Exact root frames with the full placement paths | Walk a small edit manually |
| 3 | [Bake a drawing sequence](#bake-a-drawing-sequence) | Frame and drawing pairs suitable for offline delivery | Request frames directly and write each still |
| 4 | [Stagger entrances](#stagger) | Start times for named elements with a specified end constraint | List explicit starts |
| 5 | [Animate on twos](#animate-on-twos) | A source sampled in pairs on its own clock | Write hold keys for an authored drawing |

Start with the first three. They remove repeated work at film boundaries.
The last two test whether a short, familiar animation operation prevents
enough errors to repay a shared contract. Keep either as a recipe if the
control proves as clear on the second edit.

The counts below combine inspection of the private `0.0.0.dev1` sources
with the [wheel trial](trial-01.md) and [author experiments](domain-trial-01.md).
Different films demonstrate different constraints. Their existence does
not establish that separate authors have adopted any proposed helper.

## Cut list

[D01](domain-ledger.md#d01) · **Promote to a shared authoring trial.**
Take ordered targets, explicit lengths in film frames and optional chapter
labels. Compute adjacent half-open intervals on one track. Derive only
the chapter points the caller chose to bind to starts. Return values
before writing anything. A named shot can point to a scene, nested
composition or prepared media.

The [Hinge Study builder](../../examples/hinge-study/build.py) repeats
start arithmetic in two outputs. Reading its [23 chapters](../../examples/hinge-study/composition.timeline)
and [Offbeat's four](../../examples/offbeat/composition.timeline) found
every named start on its cut. The [78-row comparison](domain-trial-01.md#what-ran)
checked placement arithmetic only. A free annotation like the high-water
range in [Tide Table](../../examples/tide-table/composition.timeline)
must retain its own timing.

**Deciding edit.** Shorten the third shot of lengths 120, 90, 60, 114,
120 to 48. The following chapters start at 258 and 372. V1 ends at 492.
If A1 still ends at 504 the [composition](../../../timeline/spec/README.md#rows)
still lasts 504 frames with twelve frames of black at the end in this
five-shot example. Keep the original schedule intact on an invalid length.
Drop the helper if the caller still has to synchronize two lists.

## Find uses

[D09](domain-ledger.md#d09) · **Promote a read-only query over supplied
placement data.** Given a source identity and exact local time, return
each root frame that requests that instant, together with the route
through the edit. No decoding or writes. An obscured use still counts.
This differs from finding the nearest decoded frame or testing visibility.
A general reader for existing projects remains a separate question.

**Observed control.** Enumerate root frames and descend through every
active picture interval. At each level use the [in-point rule](../../../timeline/spec/README.md#in-point).
Compare exact seconds at the leaf. Change the second in-point in memory
and repeat. A Python check on the written rows of these two fixtures gave
the following results.

| Source and instant | Original root frames | Changed in-point | New root frames |
| --- | --- | --- | --- |
| [Mist Cuts](../../examples/mist-cuts/composition.timeline) · motion frame 36 at 24 fps | 72, 126, 186, 234 | Second Passage, 36 to 24 | 72, 126, 144, 198, 234 |
| [Route Card](../../examples/route-card/composition.timeline) · route at 11/12 s | 30, 60 | Second use, 14 to 0 | 30, 74 |

The first hit at 72 descends through Passage and Inserts. Count it once.
The second fixture's drawing uses 30 fps. The exact instant is at 27½
on that grid. Rounding to an authored frame would lose the match.
Compare a direct inverse lookup with this enumeration, including an
excluded end, a missing source and two simultaneous uses.

## Bake a drawing sequence

[D10](domain-ledger.md#d10) · **Promote the sampling loop to a shared
delivery trial.** Ask a reproducible source of still drawings for a
specified range. Deliver each original frame index with its drawing.
The caller retains file naming, storage, publication and any policy
for replacing a failed take. An animated NCF scene stays a scene unless
the caller explicitly asks to flatten its motion.

[Wave](../../../sdk/python/examples/wave_loop.py) retains a requested cover
before emitting 48 stills. [Night Line](domain-ledger.md#evidence-common-to-the-first-entries)
emitted 444 stills and kept one sign animated. These writers have different
packaging requirements. Compare the shared loop against both.

**Deciding edit.** Request frame 36 first. With explicit reuse from this
same build, count 48 total recipe calls for the cover and range 0–47.
Change the formula and refuse to reuse the earlier cover. Inject failure
at 37. Identify the failed index, leave the previous delivery playable
and report any staged results. If revision identity cannot be established,
omit reuse. Leave ordinary repeated [source requests](../../../sdk/python/README.md#ask-for-source-frames-in-any-order)
unchanged.

## Stagger

[D11](domain-ledger.md#d11) · **Promote a timing calculation for comparison.**
Return named starts from an order, an origin and a spacing. Keep the
common exit explicit. Let the author decide whether to use those values
for letters, layer entrances or strokes. Borrow the familiar
[stagger](https://gsap.com/resources/getting-started/Staggers/) concept.

[AV](../../examples/av/composition.timeline) places six picture rows at
0–5 with one end at 420. [UI Assembly](../../examples/ui-assembly/main.nothing)
has seven animated trims starting at 5, 11, 0, 3, 0, 12 and 0 in file
order. These examples were inspected directly. The latter is a control
where explicit timings may be better than an evenly spaced stagger.

**Deciding edit.** Change spacing from six to eight frames for two
eight-frame entrances in [J04](jobs.md#j04-delay-one-beat-of-an-editable-title).
At frame 10 the second opacity drops from ½ to ¼. The exit stays at 40–46.
Insert an item that would overrun the exit and report the conflict.
This promises cue arithmetic only. [D05](domain-ledger.md#d05) still
needs editable text and opacity tracks.

## Animate on twos

[D02](domain-ledger.md#d02) · **Promote a clock-specific exposure trial.**
Pair local addresses from source frame zero, retaining the duration and
rate. A cold request for 37 selects 36. A final unpaired even frame is
legal. The transform returns a source. It makes no cache promise.

[Koi Pond](../../examples/koi-pond/pond.nothing) already authors the
first wash at 0, 2, 4, 6, 8 and 10 with hold interpolation between
keys. For a procedural producer, [the mixed-rate comparison](domain-trial-01.md#d02--expose-each-pose-for-two-frames)
selected picture 1005 before conversion and 1006 after conversion at
film frame 4. Both outcomes are useful.

**Deciding edit.** Hold only a subject over a pan that moves every frame.
Cut at an odd frame. Applying the transform separately to each incoming
shot restarts pairing. Applying it to the whole cut may carry the outgoing
picture across the boundary. Check cold, backward and repeated requests
against export. Reject an implicit global frame-rate change.

## Why stop at five?

| Competing proposal | Evidence and decision |
| --- | --- |
| Draw-on with a following tip | [Route Card](../../examples/route-card/route.nothing) duplicates progress keys on stroke trim and tip. [Offbeat](../../examples/offbeat/README.md) distinguishes reveal from refitting. The trial wheel cannot author either trim or a contour follower. First show which relationships would survive an edit. |
| Pose grid and mesh repair | [D04](domain-ledger.md#d04) has a credible transfer test, but removing all targets for a part can fool recovery. Retain it as a demanding handoff case. |
| A complete meter, chart or title | The [meter failure](domain-trial-01.md#d03--draw-a-meter-that-stays-editable) leaves partial work. Editable labels need a different capability. Styling and text handoff should be judged independently. |
| Take storage, automatic reuse or approval | [D07](domain-ledger.md#d07) shows a small in-memory adapter. [D08](domain-ledger.md#d08) needs authority over the accepted film. A library cannot claim that authority from a successful render. |
| Remaining vocabulary | Keep the other [inventory](inventory.md) entries available for review. An unselected item has no negative verdict. An existing native effect alone does not demonstrate a recurring Python job. |

A promotion vote can be reversed. Append the result to the linked decision
with the independently attempted control, observed cost, recipient's
second edit, failure result and owner. Do not promote a package just to
group these five operations.
