# Where the five trial contracts belong

**Design review · 15 December 2026.** All five jobs are
[provisionally ratified for internal trials](domain-ledger.md#decisions-by-id).
The contracts below are proposals. Naming, packaging, implementation and
public support remain open.

**Prioritize finding uses and assembling chaptered cuts.** Both can prevent
an author from maintaining inconsistent interpretations of the same edit.
Test drawing delivery on failure. Keep stagger and paired sampling close to
their ordinary Python controls. None of the five narrow proposals requires
a new engine primitive.

[Before and after in Python](contracts-01.md) · [Precedents](../research/video-editor/operation-precedents.md) · [Independent foundation study](../archetype-study.md) · [Current comparisons](../archetype-index.md)

## Reconcile by removing the library

| Trial | What remains with ordinary inputs | What sharing might buy | Where the promise stops |
| --- | --- | --- | --- |
| [D01 · Assemble](contracts-01.md#d01) | Accumulate lengths and project selected starts into marker points | One validated schedule, unique occurrence IDs and a single correction for two writers | The writer resolves targets and IDs. The film owner chooses audio, ripple and retiming. Persistent chapter binding through unrelated editor operations needs a separate design. |
| [D09 · Find uses](contracts-01.md#d09) | Invert each resolved placement and test its active interval | One exact query that preserves nested and simultaneous paths | A reader supplies a complete snapshot. Visibility, decoded picture equality and inverse lookup through arbitrary time effects are different questions. |
| [D10 · Bake](contracts-01.md#d10) | Enumerate a trusted still source, cover first, staging each result once | Whole-order validation, no read-ahead, bounded live drawing count and an indexed cause on failure | The producer keeps inputs stable and stages files. Flattening timed artwork needs evaluation. The film owner accepts a completed delivery. |
| [D11 · Stagger](contracts-01.md#d11) | Calculate named starts and check the last finish against the exit | Detect conflicts after a uniform insertion | Explicit cues win when the artist moves one of three words. Editable typography requires an authoring surface. |
| [D02 · On twos](contracts-01.md#d02) | Map indices or wrap a source | Preserve validation and make the chosen clock visible to a downstream consumer | The producer guarantees repeatability. The film determines placement. An authored exposure sheet has different duration semantics. |

The first, second and fourth are calculations over values. D02 is a
deferred source adapter. D10 drives user code when consumed. Both can
live in a domain library even though user callbacks may perform I/O.
The calculations can run in standalone Python. A Rust binding is useful
where it gives access to an authoritative answer. The five consumers
alone supply no reason to require it for installation, or to maintain a
second Python implementation of project resolution.

## Three interactions to review

1. **Shorten a cut, then query it.** The sign occupies [210,270) at
   first. Its local frame 48 maps to 258. After shortening to 48, the
   next chapter is at 258 and that sign use disappears. Rebuild the
   placement view from the new edit. Reusing an old path or returning
   the candidate frame without checking the end fails this comparison.
   D01 produces one lane. It cannot claim to be a complete D09 snapshot.
2. **Sample on twos, then bake.** Output 37 has source address 36.
   An output order beginning with 36 and containing 37 still makes
   two requests for that address. Retaining output 36 for a cover
   avoids one extra invocation. Neither operation licenses reuse of
   the value at 37. Deduplicating by address changes a counter-based
   producer and can lose a required delivery key.
3. **Move the cut without moving the title's clock.** A title exit at
   local 40 follows its occurrence. If the director means film frame
   40, moving the occurrence from 0 to 6 changes the local deadline to
   34. The caller must choose the clock before invoking D11. No implicit
   playhead or global timeline object is needed.

## Access gaps and genuine missing guarantees

| Request beyond the trial | Smallest sufficient owner and evidence |
| --- | --- |
| Resolve an arbitrary project without media | The [native resolver](../../engine/src/project/composition.rs) already clips nested intervals. The [format reader](../../format/src/index.rs) can read authored rows. A supported offline path must establish which definitions and paths are complete when dependencies are absent. Test the format reader against full inspection before proposing a new binding. |
| Deliver editable words, opacity and contour attachments | These have existing [text](../../../ncf/spec/text.md), [key](../../../ncf/spec/animation.md) and [locator](../../../ncf/spec/attached-drawables.md#locators) semantics. The trial Python authoring surface is narrow. Exposing existing capabilities is an access question. |
| Certify or flatten stills | Producer assertion suffices for D10. A frozen drawing can contain tracks. Mechanical proof of an untimed construction needs trustworthy metadata or validation. Generating pixels from one scene is already a [render operation](../../../sdk/python/src/nothing/_render.py). Recovering editable static artwork after evaluation is a separate output contract. |
| Inspect a placed, simulated quantity or preserve an unexpressible dependency | A fresh evaluation with the same history must produce the requested quantity, or the evaluator must report it unavailable. A saved relationship that cannot be reconstructed needs explicit correspondence or a declared companion. [Independent counterexamples](../archetype-study.md#which-primitives-have-a-case) justify exploring these capabilities outside the five. |
| Reproduce a chosen take after replacement or let a shader read its surroundings | Durable retention and conditional acceptance need producer and host authority. A programmable pass needs renderer-owned input, scope and read permissions. Keep these with [scripted sources](../rfcs/0015-scripted-sources.md#refresh-without-losing-the-cut) and [programmable rendering](../rfcs/0016-programmable-rendering.md#what-the-host-and-author-exchange). |

## What was checked

**Controls only**, at checkout `0b5736c0` using Python 3.13, local
`libnothing` sources and the existing release CLI. The five before blocks
ran with a scratch staging directory. The after blocks were checked for
syntax only. No GPU rendering, new library, independent author handoff or
public adoption was tested.

| Check | Observed result |
| --- | --- |
| Run the ordinary scheduling and staging code | The revised window spans [258,372), V1 ends at 492, the wave has 48 files with its cover at 36, and the edited descriptor starts at 8. The direct paired requests matched drawings at 36, 0, 46, 36 byte for byte. |
| Raise on wave frame 37 in a new directory | The direct loop failed on call 38 with index 37 still in scope. It staged 36 and 0–35. All 48 original files remained byte-identical. An eager batch also made 38 calls and raised without returning a prefix. A shared iterator would still need to beat the direct loop. |
| Ask a three-frame source for index 3 | The source rejected the address with zero calls. Mapping before validation sent a valid 2 and invoked the producer at 1/12 s. This is a concrete reason to prefer wrapping the source over rewriting an unchecked request. |
| Walk CLI inspection on two original films and separately slipped copies | The control matched independent [forward enumeration](promotion-01.md#find-uses) before and after both slips. Mist Cuts changed from four matches to five. Route Card changed from 30, 60 to 30, 74. |
| Add another use at [8,44) on V3 in the slipped Route Card | Two distinct paths matched at 30. A query at local tick 36 excluded the two uses ending at 44 and retained root 88. At 1/48 s there was no exact match. |
| Omit the media directory in a copy of Mist Cuts | The CLI rejected inspection for a missing media file. A supplied report permits offline calculation. Reconstructing it from this copy remains outside the trial. |

The next decision is which **guarantees** merit shared trials in code.
For each, compare a second author's edit and recovery with the documented
control. Keep the [existing evidence grades](domain-ledger.md#register)
until that evidence exists. A passing arithmetic check cannot justify
release or a change to saved-film semantics.
