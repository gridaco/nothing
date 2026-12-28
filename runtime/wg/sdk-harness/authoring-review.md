# Python and TypeScript authoring review

**17 December 2026 · Internal alpha** · [Acceptance cases](behavioral-parity.md)
· [Paired scripts](paired-authoring.md) · [Builder comparison](authoring-core.md)

**Promote the 18 tested behaviors to internal regression requirements.**
All 18 passed their stated checks. The additional [saved parameter
timing check](#saved-parameter-timing) now passes for both writers
after a shared reader fix. The public SDK surface and distribution
remain open.

**18 December update.** The [two SDKs](../../../sdk/README.md) now
include a [portable comparison](../../../sdk/parity/README.md). The
[M13A replay](authoring-handles.md#m13a-results) checked the original
cases separately and added a refusal when a property hides an action.

## One name, two controls

In the [original bird](../../../ncf/docs/media/bird-pair/bird-hop.nothing),
the action is `hop` and the eye weight is `blink`. For B6 the artist's
drawing is a controlled variant. Rename the eye weight and its two
targets to `hop`. Key that weight linearly at 0f, 8f and 12f with values
0, 1 and 0. Keep the eye on the source clock. The body and wing still
follow the two plays. Both writers received this same file and placed
it twice at 24 fps. Only the right copy received direction.

| Saved state | Right copy's assignments | What changed |
| --- | --- | --- |
| Original | None | Both birds blink and reach the first peak at frame 8. |
| Late hop | `hop.delay=6f` | The body rises 14 pixels by frame 8 and peaks at 14 and 34. The eye still closes at 8. |
| Hold open | `hop=0 hop.delay=6f` | The right eye stays open. The late body and wing motion survive. |
| Clear delay | `hop=0` | The bodies move together again. Only the left bird blinks. |
| Restore delay and release eye | `hop.delay=6f` | The late take returns byte for byte. Only the right eye changes from the held take, on frames 1–11. |
| Clear remaining delay | None | The empty performance disappears. Original bytes and pictures return. |

A missing value, duplicate key instant or negative delay left the
held take intact. Nothing accepted the two different control kinds under
one name. It rejected duplicate assignments of either kind in files
that bypassed the writers. These are [saved performance rules](../../../ncf/spec/performances.md#saved-performances).
Clearing an assignment lets the source decide again. It cannot be
implemented by writing its current default.

**Picture check.** Each language delivered six byte-identical counterparts.
Nothing rendered all 48 frames of each state, starting cold at 8 and revisiting
it after playback. All 300 cross-language pairs matched in decoded RGBA.
Another 200 requests used four references built from the original bird
with open eyes or explicit eye tracks. This checked the expected outcome
independently of agreement between the writers.

An initial check compared the left eye with a translated right eye.
At frames 4 and 10 two edge pixels differed by one channel level.
The final test compares each copy against a reference at the same
screen position. It uses exact equality throughout.

## Decisions by case

Each row passed the [specific expectation](behavioral-parity.md).
“Promote” means keep the behavior mandatory when comparing future
builders. The last column separates that decision from a decision
to expose a particular interface.

| Case | Evidence | Design decision |
| --- | --- | --- |
| B1 | A 24 fps lookup survived an in-place change to 48. Parent discovery stayed local. | Promote snapshot-based discovery. Defer traversal of an arbitrary draft. |
| B2 | Two links, one source, one delayed performance. Both right-hand peaks moved six frames. | Promote placement ownership. Keep external files under caller control. |
| B3 | Duplicate keys failed before and after a valid edit. The same handle repaired it. | Promote validation before mutation and independent clearing. |
| B4 | `wink` failed at assignment on a known shot and at link checking on an unresolved reference. | Promote staged validation. Explain when a name can first be checked. |
| B5 | The same mixed keys passed at 48 fps, coincided at 40 and reversed at 24. | Promote the source clock rule. Keep the narrow interval check below. |
| B6 | Zero suppressed a keyed blink. Release restored it without moving either hop. | Promote separate action and parameter operations. Keep the two clear conventions explicit. |
| S1 | A miss and a unit error preserved the train. Changing and restoring the correct key recovered all bytes. | Promote exact, unit-aware edits with a repair hint on the chosen track. |
| S2 | Ticket 07 moved 840 → 860 under the map zoom while the train moved 240 → 970. | Promote explicit parents. Keep the ticket helper local. Defer live reparenting. |
| S3 | Two tracks ended at the same address. Only their handles could select between them. | Promote contribution identity and refusal of ambiguous edits. Preserve explicit repeat and omission. |
| C1 | Both authors restored 45 individual delays and 45 camera keys. The middle edit removed 14 delays and kept two outside it. | Promote independent placements and file snapshots. Keep the wave loop local. Defer group transactions. |
| T1 | Two passes and both fades fit exactly in 16 frames. Frame 20 retained the envelope. | Promote rational duration checks and one envelope across repeats. |
| T2 | Oversized fades and freezing with an exit fade failed without changing the prior schedule. | Promote atomic validation of one play. |
| T3 | A repaired second play matched a direct fresh construction. Its local track released at 30. | Promote one edit with several fields. Keep play fill distinct from track fill. |
| V1 | Direct keys distinguished a 10⁻³⁰ s increment. The same half-second key accepted 2/4s. | Promote exact authored instants. Check saved inputs separately in the reader. |
| V2 | Both writers rejected invalid values. Both preserved the rate 9007199254740993/9007199254740992. | Promote lossless conversion at each language boundary. Keep idiomatic integer inputs. |
| V3 | Omission preserved a field, zero recorded a fade and cleared a delay, and missing JS input failed. | Promote field-specific omission and clearing rules. Test plain JS alongside declarations. |
| V4 | Mutating keys, returned buffers or file maps left snapshots intact. Foreign targets failed. | Promote detached results and owner checks. |
| V5 | Capturing an incomplete action named it. Adding its first play repaired the draft and preserved the prior bytes. | Promote validation at capture for incomplete drafts. |

The [bird and slide](paired-spike.md) and [Station and Lucky Cats](paired-films.md)
records distinguish structural checks from picture checks. This review
also exercised direct construction of the final play, in-place source
mutation, exact large rates and prior snapshot bytes. The film checks
collect both writers' restored placement indices. The overlap probe
and guarded cat take have structural evidence only.

**Replay after the reader fix.** We installed the private dev19 wheel
and rebuilt the TypeScript spike from the archived kit. All 122 files
matched their respective original hashes. The rebuilt Nothing CLI on Apple
silicon rendered every request again. All 1,033 pairs matched
across languages. All 2,267 PNGs, including 201 reference requests,
matched the previous renders byte for byte.

## Saved parameter timing

**The original reader rejected a valid file.** The first key is at frame 12
in a 24 fps source. A second key at 1/2s − 10⁻³⁰s, exactly 1/2s, or
1/2s + 10⁻³⁰s should respectively reverse, coincide or advance. Both
writers kept all three rational addresses on raw links. Nothing rejected
all three as non-increasing. Only the first two refusals were correct.

**Fixed in the [shared evaluator](../../../ncf/shared/motion/src/sample/parameter.rs).**
All three instants round to the same floating-point second. The reader
now keeps both keys and queries rational through ordering and interval
selection. Only the local interpolation fraction converts to floating
point. Nothing accepts the later key from both unchanged writers and rejects
the other two. This extends B5 beyond its three original rates. V1
continues to check direct animation keys separately.

We rendered the accepted files at frames 12, 11, 13 and 12 again.
The right eye stayed open through 12 and closed at 13. The left bird
matched the control throughout. These eight requests are separate
from the original 18 cases.

**Check the motion as well as the file.** Set values 0 and 1 at 1/2s
minus and plus 10⁻³⁰s. At frames 11, 12 and 13, the [host bar](../../../ncf/conformance/parameters/01-host.expect)
centers on x = 55, 75 and 95. The [second placement](../../../ncf/conformance/performances/02-pair.expect)
moves to y = 0, 4 and 8. The first placement stays independent.
Both readers passed all 1,929 motion expectations. Nothing also repeated
the midpoint exactly after seeking in both directions. A [Rust regression](../../../ncf/shared/motion/tests/evaluation.rs#L62)
samples halfway between 12f and the later key itself, so rounding just
the query would also fail.

## What earns promotion

| [Design question](design.md#six-decisions-for-every-proposal) | Decision |
| --- | --- |
| What works without a new tool? | Two typed control kinds, retained handles, normal loops and local drawing functions handled all four briefs. |
| What should ship? | Adopt the behavioral checks internally. A second language repeating a brief supplies another implementation, not another independent production. Public JS support needs its own consumer and [release review](behavioral-parity.md#what-blocks-a-claim). |
| Who owns it? | The language validates calls, the builder owns edits, NCF defines the saved meaning, and the reader resolves links and evaluates. The editor retains history. |
| What names work? | Keep `parameter` and `delay` distinct. A name alone is ambiguous. Keep `set_key` and `setKey` for replacement. Public naming and package boundaries remain provisional. |
| What should revision feel like? | Preserve the approved take, identify the bad input and allow repair on the same handle. Independent artist discovery remains unmeasured. |
| What else should change? | Make zero, release and omission visible together in examples. Keep timing regressions in the shared evaluator. Revisit shared draft state only for repeated writer disagreements or measured maintenance costs. |

The comparison favored language-native builders and deferred broader JS
coverage, a shared Rust draft, PyO3 or WASM bindings, JSX and a mutable
editor cursor. See the [current writer profiles](../../../sdk/parity/capabilities.md).
The cases establish neither complete NCF coverage nor browser compatibility.
The [artist handoff](../../../sdk/TODO.md#active) is optional.
