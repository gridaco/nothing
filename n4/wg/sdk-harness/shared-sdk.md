# SDK design discussions

**17 December 2026 · Internal discussion record following M5J and M7E.**
The [design doctrine](design.md) guided these comparisons. See the
[SDK backlog](../../../sdk/TODO.md) for current decisions and the
[milestone record](milestones.md#next-decisions) for review criteria.
The artist handoff is optional.

| Question | Current standing | What would change the answer? |
| --- | --- | --- |
| Can a script direct existing artwork? | [Demonstrated](#directing-linked-artwork) with three linked scenes. [Trial discovery](inspection.md#what-can-this-bird-do) on a received character. | An author needs a control the artwork does not expose. Distinguish discovery from new deformation. |
| Can an author inspect a drawing before delivery? | [Partial](#which-document-is-being-inspected). The [label trial](inspection.md#will-the-label-fit) uses the chosen film's fonts before placement. | An author needs a value they cannot reliably keep in Python or recover from the delivered scene. |
| Does Python need a cursor into a live editor? | [RFC 0017](../rfcs/0017-scripted-edits.md) accepts the question. No interface selected. | A snapshot and a change applied by the artist fail to preserve the intended revision or history. |
| What should Python and JavaScript share? | [Paired examples](paired-authoring.md) and [two builder designs](authoring-core.md). Start with common behavior and language-native construction. | Repeated divergence or measured costs favor sharing one calculation or the state of a draft. |
| What would a parity claim mean? | Both writers passed the [18 cases](authoring-review.md) and the additional timing check with the corrected reader. Both writers now have [structural checks](../../../sdk/parity/capabilities.md) for different profiles. | Both installed authoring SDKs meet independent expectations for the claimed profile, including failure and repair. |
| Should a placement accept new text or other typed values? | [Placement inputs RFC](../../../ncf/rfcs/placement-inputs/README.md) accepts the problem and defers format design. | A recipient needs new copy to survive future shared edits without the generator. |
| Would optional JSX help Python authors? | [Trial on dev19](ergonomics.md). Keep direct calls, allow local nesting and defer SDK support for tags. | Repeated revisions favor tags over both ordinary Python controls with usable source locations, predictable ordering and recovery. |

## Directing linked artwork

One private dev18 check composed three prepared assets, in order, at
24 fps. The [tracker](../../../ncf/docs/media/ball-tracker/source.nothing)
and [portrait](../../../ncf/docs/media/turn-and-blink/source.nothing)
moved together under a new parent morph. The center
[bird](../../../ncf/docs/media/bird-pair/bird-hop.nothing) kept its
own motion. Its placement delayed the hop by four source frames and
set blink weights of 0, 1 and 0 at source frames 0, 8 and 12.

Removing the blink assignment changed 579 pixels at frame 8, all on
the bird, and none at 0 or 16. Removing the lift changed both outer
panels and left the center alone. All three input files retained their
bytes. The pixel count records one run on macOS with Metal.

The [delivery inspection](delivery.md) listed the linked inputs and the
parent placement. It did not list the bird's accepted controls. An
invented input serialized and failed native validation. The
[dev19 trial](inspection.md#what-can-this-bird-do) lists existing
[parameters](../../../ncf/spec/parameters.md#the-range) and
[actions](../../../ncf/spec/performances.md#actions) before placement.
The bird's paths remain with the source artist.

The [cat parade](../../../sdk/python/examples/lucky.py) generates six
coats in Python and directs fifteen seats. The [robot pair](../../../sdk/python/examples/rise.py)
gives two placements distinct performances. The [station signs](../../../ncf/rfcs/placement-inputs/README.md)
show where those approaches run out. A prepared menu cannot accept
an unforeseen name. A detached copy loses future timing revisions.

## Which document is being inspected?

| The author's question | What exists | Remaining distinction |
| --- | --- | --- |
| What did I just make? | A working scene and retained handles. | Traversing a half-built document is different from inspecting a valid snapshot. |
| What will I hand off? | A frozen drawing captures editable NCF bytes. External references remain links. [Control discovery](inspection.md#what-can-this-bird-do) reads either a snapshot or a saved drawing. | Each linked child owns its own declarations. The final edit still needs native validation. |
| Where is the edge at frame 6? | The native evaluator can sample geometry. | An in-memory Python query would need to specify the revision and clock. Placed results also depend on viewport, camera, occurrence and resources. |
| What does the artist currently see? | A saved film, private draft and host session can disagree. | Reopening the same path cannot identify somebody else's unsaved draft or join their undo history. |

A bar grew from 60 to 140 over 12 frames. Revising the end key to
180 left the first snapshot intact. The native reader measured widths
of 100 and 120 at frame 6 on temporary files. The calculations are
simple enough to keep in Python here. The [spring-driven sign](runtime.md),
[project-bound label](film-toolkit.md#the-printed-label) and
[Route Card histories](received-edits.md) show when that shortcut fails.
[Blender's dependency graph](https://docs.blender.org/api/5.4/bpy.types.Depsgraph.html)
is a precedent for distinguishing authored and evaluated data.

## One authoring design in two languages

The [JavaScript host kit](../../web/editor-kit/README.md) connects a UI
to a native editor. The [JS authoring package](../../../sdk/js/README.md)
builds scenes in memory. The [original TypeScript trial](paired-spike.md)
authored linked birds, a retimed slide, the Station drawing and
[all 45 cat placements](paired-films.md) independently of the
[Python SDK](../../../sdk/python/README.md). The
[paired scripts](paired-authoring.md) place a drawing twice, direct
one use, freeze, revise the same handle and recover after a rejected
edit. The [builder comparison](authoring-core.md#follow-the-revisions)
follows each edit through both designs.

| Alternative | Benefit | Cost |
| --- | --- | --- |
| One Rust builder behind both APIs | Shared mutation rules, early refusal, identity and serialization | Both languages need a runtime, distribution and object lifetime rules even for simple construction. [OpenTimelineIO](https://opentimelineio.readthedocs.io/en/v0.18.0/cxx/bridges.html) is a native object model precedent. |
| Language-native builders against a common contract | Ordinary standalone construction, tooling and idioms | Two implementations can disagree before emission. [Pulumi](https://www.pulumi.com/docs/iac/guides/building-extending/providers/build-a-provider/) illustrates deriving language SDKs from a package schema. |

**Working preference.** Keep construction native to each language and
share Rust operations where one interpretation matters, particularly
for validation and evaluation. The [NCF type model](../../../ncf/spec/type-model.md)
and [existing resolver](../../../sdk/python/parity/model.mjs) already
describe structure and legal choices by owner. The [generation study](parity.md)
explains what remains a public API design decision.

Compare PyO3, WebAssembly with JavaScript bindings and a retained worker
against the same workload before choosing a transport. The
[runtime comparison](runtime.md#cost-of-asking) used a private binding
and a worker. It did not test a PyO3 editor. A ring assignment describes
a responsibility. It cannot decide a programming language or grant
access to a running editor.

## What parity can guarantee

The [current matrix](../../../sdk/parity/capabilities.md) covers 747
Level 1 and 26 Level 2 observations in Python and 104 Level 1 observations
in TypeScript. Compare [behavior](../../../sdk/parity/semantics.md)
separately. A structural count cannot establish edit or playback parity.

The [inventory test](../../../sdk/python/parity/test_parity.py#L47)
observed 773 of 773 structural rows on the dev18 Python wheel. Automatic
output counts. [Three authoring gaps](release-profile.md#what-escaped-the-count)
had survived an earlier full structural count.

The [test for fades across play repeats](../../../sdk/python/tests/test_animation.py)
illustrates the risk. Two passes of 12 frames at 24 fps and 1.5× speed
last exactly 16 frames. Fades of 10 frames and ¼ second fit exactly.
A direct Node calculation reported `10/24 + 1/4 > (12/24)*2/(3/2)`
as true. Exact arithmetic, Python and the [native reader](../../../ncf/shared/motion/src/sample/action.rs#L64)
accepted the boundary. At 2× Python rejected the edit and the native
reader refused the corresponding file. Python preserved both plays
and the earlier snapshot. The JavaScript result came from an
arithmetic probe. A [subsequent TypeScript writer](paired-spike.md#what-matched)
with exact integer arithmetic agreed with Python and N4 on the boundary
and on either side of it.

The [saved parameter timing probe](authoring-review.md#saved-parameter-timing)
showed the other failure direction. Both writers preserved two distinct
instants and the shared reader collapsed them. Keeping times rational
in the evaluator fixed the same files from both writers.

**[Proposed release condition](behavioral-parity.md#what-blocks-a-claim).**
For each claimed profile and version,
require each SDK to demonstrate every inventoried operation through
public calls. Missing, skipped or failing required cases block the
claim. Compare against independent expectations for omission, clocks,
ownership, failure stage, recovery, editable output and sampled results.
Agreement between SDKs can hide a shared defect. A reader cannot catch
a builder that refused valid input before writing a document.

A recurring disagreement in exact timing would support sharing that
operation. Repeated disagreement over handle identity, recovery and
snapshots would strengthen the case for sharing the builder itself.
The [optional syntax trial](ergonomics.md) used the same installed
Python SDK for all three styles. It leaves both implementation models open.
