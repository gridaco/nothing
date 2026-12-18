# What must survive an edit, a seek or a handoff?

**Architecture study · 15 December 2026 · candidates for review.**
[Standing method](archetypes.md) · [All ledger cases](archetype-index.md) ·
[Upstream comparisons](research/video-editor/operation-precedents.md#cross-domain-precedents)

A film can use an editable drawing, a procedural image and a take from an
outside tool. It can ask all three for a picture. That common request says
very little about which part an artist can edit, which earlier events
matter or who can approve a replacement. Keep those questions independent.

This study proposes **relationships and their smallest enforceable rules**.
Names in headings describe questions. No new type hierarchy, serialized
graph, runtime or language binding is implied. A primitive is justified
where an owner must preserve information or make a decision that consumers
cannot reconstruct.

## How the cases were selected

Start with the [production terms](research/video-editor/ledger.md) and
[author jobs](sdk-harness/domain-ledger.md#register) together. For each
heading, find an edit or observation on which plausible implementations
disagree. The [case index](archetype-index.md) assigns each to one primary
question so omissions can be counted. Thirteen groups of comparisons yield
the relationships below. One relationship can explain several groups,
and one example may require several relationships.

**Sensitivity check.** Set aside hard cut, chapter marker, find uses,
bake a drawing sequence, stagger and animate on twos. This leaves 82
of the original 88 headings. The [M2B additions](sdk-harness/five-edits.md)
bring this to 87 of 93. Every group still has at least two entries. All principal
examples below are drawn from the remainder. This checks dependence on
selection. It cannot establish completeness or independent demand. The
inventory is particularly rich in finishing techniques.

**16 December follow-up.** The [film and animation jobs](sdk-harness/film-animation.md)
add six cases outside the excluded set. The same comparison now retains
93 of 99 headings across the [same 13 groups](ring-0.md#coverage-and-residual-cases).

**17 December follow-up.** [M9](sdk-harness/completeness.md) extends
the index to 110 headings, with 104 retained after exclusion. The
new cases broaden the comparisons for the next foundation review.

## What must retain identity?

**Authoring and revision.** Given a base revision, an authored target
and a proposed change, identify the affected definitions and occurrences
and produce a candidate or a conflict. A read of the composed result is
insufficient to choose the write site. Sharing a definition, overriding
one instance and detaching it have different effects on the *next*
shared edit. A name, a path inside one inspection and a durable recipe
key have different lifetimes.

- Try [recoloring both arrows and then only one](sdk-harness/jobs.md#j06-recolor-both-appearances-of-one-arrow).
  In a separate job, move a pose column after a recipient has corrected
  a part. A correct first frame can hide a lost relationship.
- Preserve omission, unrelated bytes and intervening edits where
  [source preservation](../../ncf/spec/README.md#source-preserving-editing)
  is promised. A new script-owned drawing can be built privately. Its
  handles need not survive serialization. A received drawing requires
  an explicit edit target and a conflict rule. [Editor writeback](../spec/editor-session.md#history-and-writeback)
  and [OpenUSD edit targets](https://openusd.org/release/glossary.html#edittarget)
  illustrate different scopes.
- **Open.** A local key table or companion file can preserve a recipe.
  If the delivered artwork alone must identify a missing rig part, compare
  the saved evidence with two plausible original rigs. Where they become
  indistinguishable, require additional correspondence data or an explicit
  repair decision. A universal ID on every node would still leave intent
  unspecified.

**Reference and resolution.** A host, locator, coordinate space and
optional authored offset resolve to a dependent transform at a given
sample. A point copied from that transform stays fixed. Preserve the
locator when the author wants the dependency to survive. A width change
distinguishes the pointer from the pin. On a path, equal distance and
equal fraction diverge after lengthening. In a mesh, two possible
triangles after repaint require disambiguation.

[NCF geometry locators](../../ncf/spec/attached-drawables.md#locators)
already describe several such relationships. A binding can expose them
without inventing new saved semantics. A new locator needs a definition
of valid hosts, orientation, degeneracy and failure after topology changes.
One ambiguous contact is grounds to refuse an automatic repair.

## Which clock answers the question?

**Placement.** An occurrence maps each active parent instant to a local
instant. Restrict to the active interval before composing mappings.
For unit speed in common units, `local = in + parent − start`. Outside
the interval there is no contribution. Inverse lookup can produce zero,
one or many occurrences. Keep the path. A slip moves the source window.
A split edit can advance incoming sound while retaining outgoing picture.

[Timeline rows](../../timeline/spec/README.md#in-point) and
[NCF sequences](../../ncf/spec/sequences.md#resolving-a-composition-at-time-t)
supply separate primitives. The former uses film frame counts for the
in-point. The latter maps exact time in its enclosing scene. Reapplying
ancestor offsets to already resolved placements changes the answer.

**Authored address and value.** A property, its authored addresses,
interpolation and owner clock determine a value. At 24 fps, frame 12
and ½ second agree. At 30 fps they diverge. Preserve the original
[key address](../../ncf/spec/animation.md#key-addresses) through edits.
A [camera switch](../../ncf/spec/spatial.md#cameras) changes a held
selector while leaving subject time running. A clip gain can vary on
the parent clock while the sound reads its own local time. Writing the
currently observed value back as a key changes future behavior.

**Sampling policy.** A local instant plus a discrete grid, origin and
selection rule gives one or more sample addresses. Keep the exact instant
available until such a choice is required. Rate conversion, a freeze
and a looping source can share a grid and differ at every boundary.
A pose can be held while ink variation advances. Distinguish repeated
addresses from repeated values and call counts. A shutter with several
samples additionally needs an integration rule.

For audio, preserve the root sample grid at chunk boundaries. The native
[PCM writer](../engine/src/export.rs) quantizes absolute frame boundaries.
At 48 kHz and 30000/1001 fps the first three are 0, 1602 and 3203.
Rounding two one-frame durations independently gives 3204. This is a
native boundary rule. [NCF aligned mixing](../../ncf/spec/sequences.md#audio-sampling-and-mixing)
defines its own grid and supported layouts.

## What does evaluation require?

**Requested result and required inputs.** Describe the requested output
region and time, the extent the operation can produce, and the inputs
needed from each source. Give spaces, units, sample representation, edge
policy and the owner of each input. Ask separately whether the operation
needs state. The [OpenFX actions](https://openfx.readthedocs.io/en/main/Reference/ofxImageEffectActions.html)
show why these questions can be answered separately.

| Example | Demand | What a correct result can require | Deciding check |
| --- | --- | --- | --- |
| Ordered dither | Output tile | Original pixel coordinates and matrix phase | Changing tile boundaries preserves the pattern |
| Bloom and shadow | Small rectangle | Neighboring highlights for bloom, enlarged output for a shadow | Render a tight crop against a crop of the full output |
| Shutter exposure | One picture | Samples across a specified interval | A held pose and moving edge coincide at the center only |
| Ducking | Block of one track | Another track, detector state and a release rule | Identical bed, different preceding speech |
| Display persistence | Screen position after a cut | Earlier screen excitation | The old source disappears while its trace remains |
| Placed swing | First visible angle | Motion before the trim, initial state and integration grid | Same current input, different impulse history |

A finite read window is sufficient for some effects. A recursive process
needs an initial condition and a way to reconstruct state, such as replay
or a compatible checkpoint. State has a scope and a reset boundary. The
existing [decoded source history](../engine/src/render/gpu/history.rs)
is bounded and [placement-scoped](../engine/src/plan.rs). It cannot
stand in for all three of a screen trace, a detector or an untrimmed
simulation. A phase computed from absolute time can need no history at all.

For deterministic claims, cold seek, continuous playback and range
partitioning must agree under the owner's stated tolerance. If necessary
inputs cannot be supplied, report the missing capability. An arbitrary
callback may make weaker promises. Avoid imposing advance declarations
on every Python function. [RFC 0016](rfcs/0016-programmable-rendering.md#initial-execution-profile)
proposes a restricted point operation first. General neighbor and history
access are separate questions.

**Combination and scope.** Given named contributions, coverage, order,
group boundaries and a mixing rule, determine which inputs can interact
and in which representation. The same read set can produce different
answers. An isolated group changes the initial backdrop. [Backdrop
blur](../../ncf/spec/filters.md#backdrop-blur) affects earlier content,
a source shadow follows its owner, and a shared glass rim needs a
combined silhouette. Independently shading two outlines loses the
boundary needed to remove the seam.

- State the color encoding, alpha convention and space of the arithmetic.
  [NCF paint](../../ncf/spec/graphics.md#paint) and [filter operations](../../ncf/spec/filters.md#operations)
  have distinct rules. With opaque components of 0.5 in one working
  space, Screen gives 0.75 and Add gives 1. Support for one establishes
  nothing about the other. See the [color compatibility proposal](rfcs/0016-programmable-rendering.md#color-compatibility).
- The aligned audio case has a parallel failure. Two 0.75 contributions
  in a child mix with parent gain 0.5 yield 0.75. Clamping the child
  first yields 0.5. A finished sum cannot recover separate stems. A
  producer retaining each input can compute its own buses. To promise
  stems of a native mix, identify the routing and processing point first.

**Observation.** A revision, subject or occurrence, quantity, units,
evaluation stage and temporal support determine a reading or an explicit
unavailable answer. Ask whether the result is authored, sampled,
post-deformation or delivered. A placed angle differs from an animation
key. Integrated loudness, sample peak and true peak have different
measurement procedures. The [device meter](../spec/host-protocol.md#master-audio-meter)
cannot certify programme loudness. External analysis can measure supplied
PCM. [J12](sdk-harness/jobs.md#j12-inspect-the-swing-inside-a-trimmed-shot)
needs the actual placed state. A rendered picture alone loses the angle.

## Who may finish or accept work?

**Request and outcome.** Separate the address of a sample from the work
started to obtain it. [Native admission](../spec/render-requests.md#admission-and-completion)
distinguishes a refused submission from admitted work that must settle.
The [Python source](../../sdk/python/README.md#ask-for-source-frames-in-any-order)
prevalidates a batch and calls the producer for each request in order.
If the second callback fails, earlier effects may survive. Neither
contract implies durable retention. A producer can validate a keyed set
of outputs independently of either API. For a view quilt, compare the
expected and actual pairs of time and view, checking multiplicity and
order. A duplicate can disguise a missing view.

**Revision and authority.** Keep these lifetimes distinguishable even
if one application represents several with the same value.

| Question | Identity needed | Why another identity fails |
| --- | --- | --- |
| What did the artist edit? | Authored revision and write site | A rendered color can come from many sites |
| Which inputs were used? | Identified dependency snapshot or provenance record | An unchanged path can name replaced bytes |
| Which call finished? | Request within a session | Two calls can ask for the same instant |
| Does this answer still belong in the viewer? | Current display intent and valid render generation | A marker-only change can advance the revision and leave an in-flight picture valid |
| Which delivery may another person use? | Accepted selection and retrievable contents | A late success may belong to an older candidate |

The [reload protocol](../spec/host-protocol.md#live-project-reload)
already separates some of these. A [native snapshot](../spec/render-requests.md#sources-and-samples)
can still fail on an uncached replaced movie. For lasting reproducibility,
retain the outputs for replay. To regenerate them, retain the inputs
and identify the recipe, evaluator and evaluation policy. A saved
picture alone cannot identify the inputs that produced it. A film owner
must check the intended predecessor before changing the accepted selection.
[Take replacement](rfcs/0015-scripted-sources.md#refresh-without-losing-the-cut)
is a proposal for that stronger guarantee.

**Reuse needs its own proof.** Reuse an evaluation only when the producer
permits reuse and the relevant inputs, operation, placement context,
sampling policy, output settings and required history are equivalent.
Changing a pre-trim impulse can invalidate the angle at the same instant.
A chapter spelling change can leave a picture valid. If a callback reads
untracked state, the safe default is to invoke it again. A retained result
can still be deliberately chosen by the caller.

## Which primitives have a case?

Each row tests a capability independently. The proposed results below
are deliberately narrower than a general scene API or effect graph.

| Desired observation | Smallest proposal and owner | Strongest smaller control or reason to decline |
| --- | --- | --- |
| A recipient distinguishes removal from lost correspondence | Authoring owner supplies persistent correspondence or a declared companion with explicit unmatched parts | Try a recipe table first. If artwork alone suffices, preserve its existing representation. |
| A cold seek gives the same placed quantity as playback | Evaluator resolves a specified property, space and stage on one occurrence and snapshot, with the required history or a diagnostic | Use authored sampling for ordinary keys. Escalate only where post-simulation values disagree. |
| Cropped, nested or temporal effects agree with full evaluation | Renderer defines accessible inputs, spaces, scope, permitted reads and failure by supported profile | Point operations need no general frame graph. Independent producers can render externally. |
| A take stays reproducible through replacement and stale completion | Producer retains identified contents. The film host conditionally selects a candidate against the expected revision. | A disposable build directory suffices for a single writer. Durable multi-writer approval is a different obligation. |

A chart, lower third or pose grid can compose several of these rules.
Choosing a pleasing match cut or convincing room tone remains a production
judgment. A measurement may inform that decision. Preserve those residual
cases rather than filling the gaps with a generic plugin hook.

Reopen a rule when an independent subject breaks it. Add the smallest
counterexample to the [case index](archetype-index.md), identify the lost
information and test a derivation with existing primitives. Only the
[owning contract](topology.md) can settle a new invariant.
