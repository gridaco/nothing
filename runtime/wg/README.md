# Working group

This directory holds design decisions, proposals, experiments, and historical results. Use the [documentation index](../docs/README.md) for current usage and the [spec index](../spec/README.md) for supported behavior.

- [Repository topology](topology.md) defines component ownership.
- [Archetypes and primitives](archetypes.md) defines the review method. The [foundation study](archetype-study.md) collects comparisons across [the complete ledger index](archetype-index.md).
- [Ring 0](ring-0.md) records the internal design decisions. [Ring 1](ring-1.md) maps the primitive operations and their owners. [The SDK review](sdk-harness/rings.md) compares 21 tools in a [station film](sdk-harness/station.md).
- [JAnim and Motion Canvas](research/video-editor/direction/index.md) direct the same shot. The [libnothing comparison](sdk-harness/direction/README.md) includes a working JAnim adapter and a proposed Python script.
- [Authoring API maintenance](research/video-editor/authoring-parity/index.md) compares Altair, OpenUSD, MLIR and Buf. The [NCF parity review](sdk-harness/parity.md) applies those comparisons to the Python writer.
- [RFCs](rfcs/) record decisions and proposals. Read a proposal's status before using it as implementation guidance.
- [Which cut is the script editing?](rfcs/0017-scripted-edits.md) asks whose changes and undo history must survive. Compare the [Route Card controls](sdk-harness/received-edits.md) and [scripting precedents](research/video-editor/scripted-editing/index.md).
- [Is a scene a stack or a space?](rfcs/0018-hybrid-scene.md) asks how flat art and 3D share one scene. The question is ratified and its answer is deferred.
- [Nothing's own 2D painter](rfcs/0019-painter-cutover.md) replaces Skia in the native engine and lets a scene use its author's own shader. The plan is approved, and its shader contract is provisional.
- [Architecture overview](research/video-editor/architecture-overview.md) and [rendering pipeline notes](research/video-editor/rendering-pipeline.md) explain the design.
- [Inspecting motion and editing source footage](research/video-editor/source-footage-inspection.md) records film-review findings and explores a separate toolkit with pixel-based and N4 animation track providers.
- [Native engine backlog](todos/README.md) tracks engine and [editor work](todos/editor.md). See [SDK decisions and backlog](../../sdk/TODO.md) for authoring and distribution.

[Render requests across project sessions](rfcs/0014-render-requests.md) records the design for asynchronous picture requests. [Current render request contract](../spec/render-requests.md)

## After character motion

[Try the private libnothing alpha](../../sdk/python/README.md) for a two-shot
film and the installed tool guide. [Versioning and compatibility](sdk-harness/compatibility.md)
· [First author trial](sdk-harness/alpha.md)

Start with the [SDK capability matrix](../../sdk/parity/capabilities.md),
[closing API decisions](sdk-harness/api-review.md) and
[installed surface index](../../sdk/python/harness/surface.md). The Python
SDK review covers [library helpers](sdk-harness/library-helpers.md),
[delivery, inspection and external sources](sdk-harness/delivery-review.md),
[measurement, text and geometry](sdk-harness/measurement.md),
[discovery and collection inputs](sdk-harness/discovery-inputs.md),
[placement and editorial time](sdk-harness/placement-time.md),
[live handles and recovery](sdk-harness/authoring-handles.md),
the [M11 foundation review](sdk-harness/foundation.md),
[M9 completeness audit](sdk-harness/completeness.md),
[ratified design doctrine](sdk-harness/design.md) and
[milestones](sdk-harness/milestones.md). The [Station recut](sdk-harness/editorial-timing.md)
tests what should move when a director shortens one shot. The
[Blender handoff](sdk-harness/producer-handoff.md) tests replacement,
reuse and recovery across two uses of one outside take.
The [native evaluation trial](sdk-harness/native-evaluation.md)
reads the swing of a joint at two source times in one film frame.
The [outside author trial](sdk-harness/library-composition.md) checks
timed text, interruptions and recovery. The [received artwork comparison](sdk-harness/received-artwork.md)
separates edits to a drawing, one placement and one performance.
The [authoring and playback comparison](sdk-harness/authoring-playback.md)
traces the same edit through Python, NCF, reader checks and actual
samples. The [playback regressions](../../sdk/parity/semantics.md#regression-results)
cover the repair for the nine-stop Metal failure.
Run the [development harness](../../sdk/python/harness/README.md)
to repeat the selected consumer edits against an installed wheel.
The [original SDK discussions](sdk-harness/shared-sdk.md)
separate evidence from proposals for Python and JavaScript. Compare the
[film and animation briefs](sdk-harness/film-animation.md) with the
[first full production](sdk-harness/stellar-parallax.md) and the
[internal release profile](sdk-harness/release-profile.md). The
[project authoring trial](sdk-harness/project-time.md) reuses the
same drawings across a revised full film and its last 30 seconds.
The [delivery trial](sdk-harness/delivery.md) replaces a shared shot
and verifies the film after a move.
The [coordinated motion trial](sdk-harness/coordinated-motion.md)
compares event timing with distance along two different routes.
In [PIP!](sdk-harness/pip.md), a second author recuts a soda campaign
for retail while protecting an already booked ad.
In [Open Me!](sdk-harness/film-animation.md#stable-procedural-variation),
a new foil heart joins an approved burst of confetti.
The [film toolkit review](sdk-harness/film-toolkit.md) compares those
tools with ordinary Python and direct drawing calls across both films.
The [inspection and evaluation trial](sdk-harness/inspection.md) measures
a label in the delivered film's fonts and directs one copy of a received drawing.
The [libnothing design harness](sdk-harness/README.md)
holds the consumer jobs and evidence. The existing editor API and the
earlier proposal below carry no preference in the new study.
Read the [five competing sketches](sdk-harness/round-01/README.md),
[review](sdk-harness/round-01/review.md) and
[second attempts](sdk-harness/round-01/revisions.md) together.
The [stage 4 recommendation](sdk-harness/boundary.md) proposes Python
authoring, optional native evaluation and a common way to request a
source in time. Its [evidence](sdk-harness/evidence.md) and
[job audit](sdk-harness/routes.md) identify the remaining gaps.
The [first implementation trial](sdk-harness/trial-01.md) tests the
[standalone package](../../sdk/python/README.md) with
[runnable examples](../../sdk/python/examples/README.md).

For higher-level Python APIs, start with the
[combined inventory](sdk-harness/inventory.md), then apply the
[domain library doctrine](sdk-harness/domains.md) to the
[first five internal trials](sdk-harness/promotion-01.md). Compare
[consumer contracts](sdk-harness/contracts-01.md) with the [foundation
and ownership review](sdk-harness/reconciliation-01.md).
The [ledger](sdk-harness/domain-ledger.md) retains evidence and decisions.
Compare the
[three experiments](sdk-harness/domain-trial-01.md) with
[approaches in other libraries](research/video-editor/domain-apis.md)
and [editorial and timing precedents](research/video-editor/operation-precedents.md).

[Scripted shots and editable scenes](rfcs/0015-scripted-sources.md) asks
whether an artist can change how one shot is made, keep both cuts and
reproduce the chosen picture on a fresh open. The [handoff and Blender
trials](scripted-sources-study.md) test that goal from the
[v1 release proposal](rfcs/0005-video-editor-v1.md). The
[authoring SDKs](../../sdk/README.md) now build scenes in memory. The
[producer comparison](sdk-harness/producer-handoff.md) covers replacement
and acceptance of a take made in another tool.

Read [When a script changes a scene](research/video-editor/scene-authoring-models.md)
for the Blender Python experiment and the comparison with Houdini,
Rhombus Pict and other authoring models. The [wider survey](research/video-editor/scripted-graphics-precedents.md)
covers animation, publication and native bindings. The [current contracts](../spec/README.md) still govern files and hosts.
