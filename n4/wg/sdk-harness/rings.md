# The SDK rings in one production

**Internal design review 01 · 15 December 2026.** The nine Ring 0 rules
are ratified for this design within their stated scopes. Ring 1 describes
twelve capabilities and their owners. Five domain jobs retain provisional
trial status. The other sixteen received a separate review. This decision
introduces no new code, exported name, distribution or saved-file rule.

The trial statuses here date from this first review. The
[M5J reconciliation](film-toolkit.md) later moved regular pairs and
stagger to local recipes. The [ledger](domain-ledger.md#register)
records current decisions. The [M11 review](foundation.md) keeps the
original twelve capabilities and distinguishes three more.

**Start with [the station film](station.md).** Follow a director's
change through the edit, a source supplied from outside the film, the
authoring work and a failed delivery. Use the [dispositions](#dispositions)
to see which abstractions survived removing them.

| Ring | What a consumer may rely on | Evidence |
| --- | --- | --- |
| [0 · Invariants](../ring-0.md) | The meaning a design must preserve when it claims a behavior | The [case index](../archetype-index.md) spans 13 groups. All groups survive excluding the first five operations. [Counts by review](../ring-0.md#coverage-and-residual-cases) |
| [1 · Primitives](../ring-1.md) | Precisely the capabilities available from the named owner | [Access map](../ring-1.md#access-today) and [requirements per tool](../ring-1.md#what-the-tools-actually-need). A Rust operation can exist without a Python entry point. |
| [2 · Shared trials](contracts-01.md) | Five explicit hypotheses available for internal comparison | Original controls and sketches, kept intact. Review changes are below. |
| 3 · Candidates | [Timing, footage and delivery](tools-timing.md) and [authoring](tools-authoring.md) sketches can be replaced in isolation | Sixteen comparisons with plain Python, existing formats or other tools. |
| [4 · Productions](station.md) | Choices specific to a film, rig, title or delivery | Three linked edits and transfer tests for a folding map and view quilt. |

**Read inward when a job fails.** The project can use a primitive
directly. Lower rings must remain usable when the outside tools change
or disappear. A ring describes permitted dependence. The [ledger](domain-ledger.md)
records maturity and evidence separately. A popular tool can stay a
domain operation indefinitely. A normative rule can have several
implementations. Neither requires a matching package or class.

## Review method

Compare the same revision with the operation removed. Give the recipient
the promised materials. Distinguish a recipe they can rerun from an
artifact they can revise independently. Name every unavailable dependency.
Preserve the [first comparison](reconciliation-01.md) and distinguish
a design recommendation from an approved implementation.

A second coding agent checked each family against the documented control
and proposed calls. Readers caught an untagged clock that could not
detect mixed units, a Python closure that could follow a rebound tuple,
an untested insertion before a caption break and a stronger input
requirement for a track matte. The revised sketches expose these limits.
The [control checks](station.md#what-ran) ran independently of any
proposed helper. This is a desk review with executable controls. There
has been no independent use of a new library.

## Dispositions

The links open the paired consumer examples. **Keep** retains an
existing trial. **Nominate** recommends a future comparison without
moving a candidate to Trial. A split, combination or drop refers to
a particular promise. Existing ledger decisions and compatibility
obligations remain in force.

### Five internal trials

| Job | Recommendation | Deciding observation and condition for reversal |
| --- | --- | --- |
| [D01 · Cut list](contracts-01.md#d01) | **Keep, narrow validation** | Keep occurrence keys unique. Require marker-safe spelling only for keys emitted as chapters. An unlabeled shot called “Act 2 / return” need not become a marker. Drop sharing if the chapter and film writers still re-key or recalculate. |
| [D09 · Find uses](contracts-01.md#d09) | **Keep, compare first** | Five structural paths can yield four picture hits. An instant between ticks yields no exact picture hit even when a cue projects. A reader that discards simultaneous paths, rounds timestamps or silently skips missing input fails. |
| [D10 · Bake drawings](contracts-01.md#d10) | **Keep for failure comparison** | An invalid final index must cause zero starts. A valid order must allow stopping after the cover and report the original index and cause on failure. Compare against a prevalidated direct loop. Remove if that preserves all three with similar effort. |
| [D11 · Stagger](contracts-01.md#d11) | **Prefer explicit cues** | For 0, 6, 12 → 0, 8, 12 a global spacing change moves an unrelated entrance. Reconsider when multiple authors repeatedly insert uniformly spaced roles against a fixed exit. |
| [D02 · On twos](contracts-01.md#d02) | **Keep the source shape as a recipe** | Pre-mapping can turn an invalid address into a valid one. An ordinary source wrapper already validates the original batch. Share only if independent authors still misplace the transform across a cut or conversion. |

### Sixteen candidates

| Job | Disposition | What remains after removing it |
| --- | --- | --- |
| [D12 · Slip](tools-timing.md#slip-edit) | Local | One field replacement and a window check. The author still needs extent and an untrimmed row. |
| [D13 · Clip marker projection](tools-timing.md#clip-marker-projection) | Combine arithmetic with placement, drop a parallel reader | P06 and P07 supply projection. A point at tick 6½ can land at 11½. D09 correctly returns no exact picture there. |
| [D14 · Protected hold](tools-timing.md#protected-hold) | Defer | Five explicit keys win one edit. The general formula detects an impossible collision. Seek a second constrained track before committing to a rounding policy. |
| [D15 · Freeze frame](tools-timing.md#freeze-frame) | Split, keep local | A repeated address and a retained result disagree with a changing producer. Capture a result explicitly when identical output matters. |
| [D16 · Loop](tools-timing.md#loop) | Combine validation tests with D02 and D15 | Modulo alone conceals illegal requests. A three-frame loop proves that pairing and repeating do not commute. No general time graph is required. |
| [D17 · Sequence preflight](tools-timing.md#sequence-preflight) | **Nominate the diagnostic** | An expected final number, duplicate locations and a missing picture invisible to the edit justify comparing two providers. Separate byte validation, discovery and file naming. |
| [D07 · Plate adapter](tools-timing.md#plate-adapter) | Drop a dedicated constructor | A captured tuple and P05 already suffice. Retaining all bytes is a producer decision. A prepared movie is a second route. |
| [D18 · Instance overrides](tools-authoring.md#instance-overrides) | Local | Stable roles, two dictionary operations and an unmatched report. The producer must still maintain identity through replacement. |
| [D19 · Make independent](tools-authoring.md#make-independent) | Split planning from commit | A proposed copy and localized reference change can be inspected. P12 must recheck both inputs. A row in a reused child has a wider effect than its selected occurrence. |
| [D20 · Draw-on](tools-authoring.md#draw-on) | Combine at authoring time | Share progress data across two tracks. Save both trim and attachment where expressible. A width-only Python API cannot author this pair. |
| [D04 · Pose grid](tools-authoring.md#pose-grid) | Split weights from repair | Cell search and weights can use plain values. Reporting a lost part after handoff needs evidence beyond the surviving targets. Continue the calculation study independently. |
| [D21 · Mesh pin](tools-authoring.md#mesh-pin) | Split offset from binding | The triangle determines an offset. Correspondence, correction baseline and an idempotent writer determine whether a second repair is safe. |
| [D05 · Text entrances](tools-authoring.md#text-entrance-cues) | Combine the example with D11, keep the operations separable | Irregular starts still feed opacity keys. Base opacity and editable spelling remain the writer's responsibility. |
| [D22 · Caption pagination](tools-authoring.md#caption-pagination) | Local | Slices handle a fixed transcript. A break by ID beats positional slicing after an earlier insertion. The producer still has to preserve word IDs. |
| [D23 · Track matte](tools-authoring.md#track-matte) | Redirect the stronger promise | A nested shape mask is sufficient for one owned window. Sharing independently placed layers needs reference, scope and read rules. |
| [D24 · Batch selection](tools-timing.md#batch-delivery-selection) | Local to producer | A manifest comparison isolates one record. Template changes invalidate the entire batch. A changed-row list cannot certify completeness or authorize publication. |

## What survives the combined review

**Start with a query, a schedule and a failure test.** D09 is the strongest
library experiment. D01 should justify itself across two writers. D10
must earn its extra iterator. D17 is the strongest new challenger because
the selected film frames can never reveal every required delivery input.
It remains an investigation. The [growth doctrine](domains.md#separate-reuse-ownership-and-release)
still requires evidence from distinct consumers before public support.

**Keep the Python side independent where it can be.** Ordered data,
timing calculations, address adapters and producer-owned manifests need
no native dependency. Read the [capability map](../ring-1.md#what-the-tools-actually-need)
before choosing a binding. Use existing authoritative operations when a
job needs a real project inspection, authored value, render or checked
write. An offline reader, editable text or contour track may require
better access. A new Python spelling cannot recover missing information.

**Leave the harder foundation problems visible.** In the full inventory,
optical focus needs depth, a scoped filter needs its actual backdrop and
a mixed signal cannot reveal a muted stem. The [five unresolved cases](../ring-1.md#where-composition-fails)
concern correspondence, posed measurements, effect inputs, audio routing
and durable approval. They remain with the owners that can supply the
missing evidence or authority. No umbrella runtime, shared cache, editor
session or mandatory binding follows from these 21 tools.
