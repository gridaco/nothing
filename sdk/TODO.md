# SDK decisions and backlog

Start here for work on the Python and TypeScript authoring SDKs. Use the
[capability matrix](parity/capabilities.md) for what each writer covers and
[semantic checks](parity/semantics.md) for what survives an edit and playback.
The [decision ledger](../n4/wg/sdk-harness/domain-ledger.md) holds the evidence
behind individual tools. Give each question an owner and a way to decide
it. Link filed work to the owning issue. When a decision
lands, update the evidence and remove the resolved item from this list.

## Active

**Hold public distribution.** The [authoring PR](https://github.com/gridaco/nothing/pull/204)
introduces both writers. The [support review](../n4/wg/sdk-harness/alpha-readiness.md)
proposes a broader Python profile and a smaller TypeScript profile. Both
use language-native builders and share behavioral checks.

- [ ] **SDK maintainers** agree on the public operations, experimental labels,
  reader builds and installation instructions for each platform. Recheck the
  [migration and rollback](README.md#moving-from-the-earlier-packages) on the
  exact candidate. Keep the public manual gated until that scope is approved.
- [ ] **Release maintainers** qualify one clean revision on Apple Silicon macOS,
  Linux x64 glibc and Windows x64. Compare [installed packages and receipts](../n4/RELEASING.md#build-a-candidate)
  across all three hosts. Verify that opting into `alpha` leaves stable installs
  on `latest`. Check the [earlier Python requirements](https://github.com/gridaco/nothing/issues/199)
  against the [release workflow](../.github/workflows/release.yml).
  Simulate retrying a partial upload with the original archives.
  The [local rehearsal](../n4/wg/sdk-harness/alpha-readiness.md#prerelease-rehearsal)
  used a real native package only on macOS. Publication needs separate authorization.

**Optional personal trial.** Direct a fresh agent through a creative brief
and one revision. Give it the job without suggesting tool names. Have a second
agent record its search terms, first choice, wrong turns and recovery.
This and the [artist handoff](../n4/wg/sdk-harness/artist-handoff.md) are optional.

## Open decisions

| Question | Who decides and what would settle it |
| --- | --- |
| Which operation should TypeScript gain next? | SDK maintainers need a second caller with a concrete edit outside the [shared profile](parity/README.md). Check both writers against the intended result, including refusal and retry. |
| Can a recipient isolate one use of a shared drawing? | Editor and SDK maintainers should compare a sibling copy with a reviewed edit while both parent and child change. Preserve other uses and detect stale edits. [Received artwork](../n4/wg/sdk-harness/received-artwork.md) |
| Does another production need a numerical pose? | N4 has a [two-placement test](../n4/wg/sdk-harness/native-evaluation.md#six-decisions) for different histories and cold seeks. A second production must identify the occurrence and stage, and show why checking the picture is insufficient. |
| Can a loop keep another editor's cues? | The editor must distinguish a source cue from a ruler cue after a split, slip and crop. Compare the next edit even when the first pictures match. [Lobby loop](../n4/wg/sdk-harness/promotion-review.md#one-frame-changes-the-meaning) |

## Deferred

| Idea | Keep using | Reopen when |
| --- | --- | --- |
| [Live Python cursor](../n4/wg/rfcs/0017-scripted-edits.md) | Saved edits or a change applied by the owning editor | An unsaved target, revision or undo history cannot survive that handoff. |
| [General scene traversal](../n4/wg/sdk-harness/shared-sdk.md#which-document-is-being-inspected) | Retained handles, frozen declarations and narrow native queries | Another job needs a specific fact these cannot supply. |
| [Override one overlapping play](../n4/wg/sdk-harness/received-artwork.md#direct-one-blink) | Direct the placement or edit a known play | An independent revision repeatedly needs duplicate actions or extra windows to protect another play. |
| [Shared Rust builder or generated authoring API](../n4/wg/sdk-harness/authoring-core.md#decision-and-reversal) | Native builders and shared conformance cases | Recurring disagreement over ownership or recovery survives sharing a smaller operation. |
| [PyO3, WASM, workers and persistent caches](../n4/wg/sdk-harness/runtime.md#cost-of-asking) | Direct sampling, a prepared take and explicit acceptance | A measured production workload misses its budget. Compare transports on that workload and verify invalidation. |
| [Optional JSX](../n4/wg/sdk-harness/ergonomics.md#six-decisions) | Direct calls and local Python functions | Revisions beat both ordinary Python approaches while preserving error locations, order and handle identity. |
| [Pose grids #198](https://github.com/gridaco/nothing/issues/198) | Ordinary drives and targets | A clean PyPI install supports an [unrelated coordinated edit](../ncf/rfcs/parameter-grids/README.md#when-to-resume). Then insert a column in a hand-edited scene. |
| [Mesh repair #201](https://github.com/gridaco/nothing/issues/201) | Artist selection and reviewed corrections | An installed SDK and CLI support preview, project validation and atomic saves that reject stale edits. Replay the [source-only handoff](../n4/wg/rfcs/0015-mesh-point-attachment.md#when-to-resume) including missing parts and ambiguous contacts. |

## External dependencies

These questions belong to the named project. Link the owning issue here
when one is filed. Only a change to the SDK's own obligations needs an SDK task.

| Owner | Decision or regression |
| --- | --- |
| N4 host | [Retain accepted media](../n4/wg/todos/editor.md#live-project-reload-and-damage-tracking) after a rejected replacement. Check an uncached frame as well as the parked one. Test [cancellation racing acceptance](../n4/wg/sdk-harness/domain-ledger.md#d64) and [range retries across revisions](../n4/wg/sdk-harness/domain-ledger.md#d63) separately. |
| NCF and readers | Settle [trim when a contour closes](../n4/wg/sdk-harness/api-review.md#when-the-contour-closes) and [compound stroke alignment](../n4/wg/todos/ncf.md#work-after-the-authoring-cutover) before tightening either writer. |
| N4 audio | Decide whether [rig-driven gain](parity/capabilities.md#native-limits-and-obligations) can be evaluated at every sample. Ordinary gain keys already work within the audio profile. |
| NCF | Keep [typed placement inputs](../ncf/rfcs/placement-inputs/README.md) deferred until a recipient needs new copy without the generator **and** future changes from the shared drawing. |
| NCF text | Revisit [layout-driven animation](../ncf/rfcs/text-animator.md) if motion must survive edits to the copy or line width. Establish how graphemes map to shaped glyphs. |
| NCF and evaluator | A [live track matte](../n4/wg/sdk-harness/domain-ledger.md#d23) needs ownership, clock and cycle rules. A [reflected performance](https://github.com/gridaco/nothing/issues/202) first needs a comparison with ordinary shared actions. |
| Renderer | [Programmable paint and effects](../n4/wg/rfcs/0016-programmable-rendering.md) must define sampling, coverage and scoped backdrop reads. [Rasterizer migration #154](https://github.com/gridaco/nothing/issues/154) is a separate decision. |

## Out of scope

- Keep construction logic in the authoring language. A second public scene
  hierarchy, executable NCF, unrestricted descendant overrides and desktop UI
  parity are outside the authoring SDK.
- Keep film-specific recipes with their authors. The [promotion review](../n4/wg/sdk-harness/promotion-review.md#decisions-by-job)
  distinguishes nine optional helper trials from adopted operations. It
  retires the proposed bake iterator, compulsory trim-and-tip pairing,
  automatic match-cut verdict and second decoder clock.
- The [seven unresolved relationships](../n4/wg/sdk-harness/foundation.md#seven-open-relationships)
  are research questions. To propose a shared operation, bring a reproducible
  edit, the strongest existing alternative and an independent check using
  the [six design questions](../n4/wg/sdk-harness/design.md#six-decisions-for-every-proposal).
