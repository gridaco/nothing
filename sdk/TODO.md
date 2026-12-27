# SDK decisions and backlog

Start here for work on the Python and TypeScript authoring SDKs. Use the
[capability matrix](parity/capabilities.md) for what each writer covers and
[semantic checks](parity/semantics.md) for what survives an edit and playback.
The [decision ledger](../runtime/wg/sdk-harness/domain-ledger.md) holds the evidence
behind individual tools. Give each question an owner and a way to decide
it. Link filed work to the owning issue. When a decision
lands, update the evidence and remove the resolved item from this list.

## Active

**Published.** Version 0.9.10 shipped both writers on
[npm](https://www.npmjs.com/package/libnothing) and
[PyPI](https://pypi.org/project/libnothing/) on 20 December 2026. The
[SDK manual](https://nothing.graphics/docs/sdk) is part of the website. Start with the [checkout checks](README.md#verify-a-checkout)
and [support boundary](../runtime/wg/sdk-harness/alpha-readiness.md#internal-alpha-contract).

Keep language-native builders. Authors revise live handles on their owning
scene and freeze independent takes. Preserve exact clocks, reject an invalid
edit without losing the last good state and allow a retry. Test shared edits
against independent expectations in both languages. Python covers the wider
authoring profile. TypeScript covers the declared subset. Nothing owns evaluated
pictures, playback and the live editor.

- [ ] **SDK maintainers** review new public operations, experimental labels and
  reader builds before the next release. Recheck the
  [migration and rollback](../runtime/wg/sdk-harness/alpha-readiness.md#upgrade-and-rollback) on the
  exact candidate.
- [ ] **Release maintainers** qualify the next release from one clean revision on Apple Silicon macOS,
  Linux x64 glibc and Windows x64. Compare [installed packages and receipts](../runtime/RELEASING.md#build-a-candidate)
  across all three hosts. Verify the [opt-in alpha policy](../runtime/RELEASING.md#channel-selection-and-retries)
  keeps stable installs on `latest`. The [release workflow](../.github/workflows/release.yml)
  already includes the Python publish job requested in [#199](https://github.com/gridaco/nothing/issues/199).
  Verify its approval and [current tag protections](../runtime/RELEASING.md#publish-with-github-actions).
  Use the [current imports](README.md#locate-the-native-runtime) when testing migration.
  Simulate retrying a partial upload with the original archives.
  The [local rehearsal](../runtime/wg/sdk-harness/alpha-readiness.md#prerelease-rehearsal)
  used a real native package only on macOS. Publication needs separate authorization.

- [ ] **The format owner** ratifies the author's own [shader](../ncf/spec/filters.md#shaders)
  or changes it. They reviewed it on 2026-12-27. The rules of the file and the
  two calls stay provisional until then, so check a change against the
  [paired test](parity/test_shaders.py).

**Optional personal trial.** Direct a fresh agent through a creative brief
and one revision. Give it the job without suggesting tool names. Have a second
agent record its search terms, first choice, wrong turns and recovery.
This and the [artist handoff](../runtime/wg/sdk-harness/artist-handoff.md) are optional.

## Open decisions

Each question below has a working answer for the alpha. Require the
stated evidence before expanding the API. None blocks qualification.

| Question | Who decides and what would settle it |
| --- | --- |
| Which operation should TypeScript gain next? | Its shader brought the filter and one still camera. `blur` and the shadows on a group are the next step, because they stand in the same filter. A designer who drew eight shaders moved one of them to Python for a blur before it. Curves for keys follow, which the same designer replaced by a key on every second frame. Then come keys and cuts for the camera, handles for shapes, paths and rotation. Otherwise keep the [shared profile](parity/README.md) fixed until a second caller needs a concrete edit outside it. Check both writers against the intended result, including refusal and retry. |
| Should the place of a text move the points of its shader? | In both writers, `at` moves a circle or a rectangle as a whole, but a text gets it as `x` and `y` of its geometry. So a shader on `scene.text(..., at=...)` counts from the zero of the scene, and stays there when the text moves. Until this is decided, a group with a place of its own takes both along. Moving the shape instead changes the saved bytes of every text, so compare pictures, keyed positions and line boxes in both languages first. |
| Can a recipient isolate one use of a shared drawing? | Use a sibling copy when the recipient owns the edit. Compare a reviewed edit while both parent and child change. Preserve other uses and detect stale edits. [Received artwork](../runtime/wg/sdk-harness/received-artwork.md) |
| Does another production need a numerical pose? | Compare pictures for now. Nothing has a [two-placement test](../runtime/wg/sdk-harness/native-evaluation.md#six-decisions) for different histories and cold seeks. A second production must identify the occurrence and stage, and show why checking the picture is insufficient. |
| Can a loop keep another editor's cues? | Keep loop assembly local. The editor must distinguish a source cue from a ruler cue after a split, slip and crop. Compare the next edit even when the first pictures match. [Lobby loop](../runtime/wg/sdk-harness/promotion-review.md#one-frame-changes-the-meaning) |

## Deferred

| Idea | Keep using | Reopen when |
| --- | --- | --- |
| [Live Python cursor](../runtime/wg/rfcs/0017-scripted-edits.md) | Saved edits or a change applied by the owning editor | An unsaved target, revision or undo history cannot survive that handoff. |
| [General scene traversal](../runtime/wg/sdk-harness/shared-sdk.md#which-document-is-being-inspected) | Retained handles, frozen declarations and narrow native queries | Another job needs a specific fact these cannot supply. |
| [Override one overlapping play](../runtime/wg/sdk-harness/received-artwork.md#direct-one-blink) | Direct the placement or edit a known play | An independent revision repeatedly needs duplicate actions or extra windows to protect another play. |
| [Shared Rust builder or generated authoring API](../runtime/wg/sdk-harness/authoring-core.md#decision-and-reversal) | Native builders and shared conformance cases | Recurring disagreement over ownership or recovery survives sharing a smaller operation. |
| [PyO3, WASM, workers and persistent caches](../runtime/wg/sdk-harness/runtime.md#cost-of-asking) | Direct sampling, a prepared take and explicit acceptance | A measured production workload misses its budget. Compare transports on that workload and verify invalidation. |
| [Optional JSX](../runtime/wg/sdk-harness/ergonomics.md#six-decisions) | Direct calls and local Python functions | Revisions beat both ordinary Python approaches while preserving error locations, order and handle identity. |
| [Pose grids #198](https://github.com/gridaco/nothing/issues/198) | Ordinary drives and targets | A clean PyPI install supports an [unrelated coordinated edit](../ncf/rfcs/parameter-grids/README.md#when-to-resume). Then insert a column in a hand-edited scene. |
| [Mesh repair #201](https://github.com/gridaco/nothing/issues/201) | Artist selection and reviewed corrections | An installed SDK and CLI support preview, project validation and atomic saves that reject stale edits. Replay the [source-only handoff](../runtime/wg/rfcs/0015-mesh-point-attachment.md#when-to-resume) including missing parts and ambiguous contacts. |

## External dependencies

These questions belong to the named project. Link the owning issue here
when one is filed. Only a change to the SDK's own obligations needs an SDK task.

| Owner | Decision or regression |
| --- | --- |
| Nothing host | [Retain accepted movies #205](https://github.com/gridaco/nothing/issues/205). Stage a replacement at a new path until an uncached seek survives a rejected overwrite. Test [cancellation racing acceptance](../runtime/wg/sdk-harness/domain-ledger.md#d64) and [range retries across revisions](../runtime/wg/sdk-harness/domain-ledger.md#d63) separately. |
| NCF and readers | Keep [trim across a closure change #206](https://github.com/gridaco/nothing/issues/206) and [compound stroke alignment #207](https://github.com/gridaco/nothing/issues/207) open. Run the [reader comparisons](python/harness/test_contour_edits.py) before changing either writer. |
| Nothing audio | Use ordinary gain keys. Keep [rig-driven gain](parity/capabilities.md#native-limits-and-obligations) with [audio qualification](../runtime/wg/todos/ncf.md#work-after-the-authoring-cutover) until a received rig needs the gain to follow per-placement input changes. |
| NCF | Keep [typed placement inputs](../ncf/rfcs/placement-inputs/README.md) deferred until a recipient needs new copy without the generator **and** future changes from the shared drawing. |
| NCF text | Revisit [layout-driven animation](../ncf/rfcs/text-animator.md) if motion must survive edits to the copy or line width. Establish how graphemes map to shaped glyphs. |
| NCF and evaluator | A [live track matte](../runtime/wg/sdk-harness/domain-ledger.md#d23) needs ownership, clock and cycle rules. A [reflected performance](https://github.com/gridaco/nothing/issues/202) first needs a comparison with ordinary shared actions. |

## Out of scope

- Keep construction logic in the authoring language. A second public scene
  hierarchy, executable NCF, unrestricted descendant overrides and desktop UI
  parity are outside the authoring SDK.
- Keep film-specific recipes with their authors. The [promotion review](../runtime/wg/sdk-harness/promotion-review.md#decisions-by-job)
  distinguishes nine optional helper trials from adopted operations. It
  retires the proposed bake iterator, compulsory trim-and-tip pairing,
  automatic match-cut verdict and second decoder clock.
- The [seven unresolved relationships](../runtime/wg/sdk-harness/foundation.md#seven-open-relationships)
  are research questions. To propose a shared operation, bring a reproducible
  edit, the strongest existing alternative and an independent check using
  the [six design questions](../runtime/wg/sdk-harness/design.md#six-decisions-for-every-proposal).
