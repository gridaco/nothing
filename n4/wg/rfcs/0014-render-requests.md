# RFC 0014 — Render requests across project sessions

**Status: approved.** This RFC defines an engine contract for hosts that request pictures. The [render request specification](../../spec/render-requests.md) describes current support.

**Output-resolution amendment approved, 2026-12-04.** The fitted size governs final composition and readback. The editor uses native sampling at 100% device-pixel zoom and above.

A host should be able to ask for a picture of one document while another document is playing or being edited. A batch caller needs each accepted sample. A viewer seeking to a new time can release its interest in the previous sample. Both use the same picture evaluation.

## Ownership

An **engine instance** owns render resources and admission of work. One process can create multiple instances. An instance can serve multiple independent project sessions. A host can keep an instance warm or dedicate one to export. Backend selection belongs to the instance. An unsupported explicit selection produces a diagnostic. Backend selection carries no implied change in sampling precision.

A **session** provides the context for opening and resolving a project and its sources. A **snapshot** identifies a renderable source within an accepted session revision. Its identity includes the session, since revision numbers can repeat across sessions. Two windows may request different times from the same snapshot. Windows, playheads, hover behavior and process lifetime belong to the host.

## Request and result

1. Obtain a snapshot of the intended source, resolved in project context. Sampling a source directly uses its own clock. Sampling the containing composition uses its clock and evaluates its placements. These are distinct pictures even when both refer to the same artwork.
2. Submit the snapshot, an exact sample time and output bounds. Project frame numbers denote frame boundaries at the project's rational rate. Preserve the authored viewport and aspect ratio when fitting the picture inside the bounds. The result reports its actual pixel dimensions. Unsupported samples or dimensions produce a diagnostic. The source format owns interpolation, compositing and media-frame selection.
3. Admission returns either a request identity or a refusal. Capacity exhaustion is distinguishable from invalid input and is retryable. An accepted request completes exactly once with a picture, failure or cancellation. Completion identifies the request and sampled revision. A caller may submit independent requests before awaiting any result. Results may arrive in any order.

A successful picture must use the accepted revision's inputs, including referenced artwork, media and resolved fonts. A later edit or file replacement cannot silently supply newer pixels. If the engine cannot read the pinned input it reports failure. A caller can retain a delivered picture across subsequent requests.

## Output resolution

The **authored viewport** determines what is in the picture. The **output raster** determines how many pixels sample that picture. Native requests use the source's native raster. Fitted requests map the entire authored viewport into the largest raster that fits the caller's physical pixel bounds at the authored aspect ratio, rounding the dependent dimension to the nearest pixel with a minimum of one. For example, a 1920 × 1080 composition fitted inside 320 × 240 produces a 320 × 180 picture. The host owns the spare space around it.

The engine uses the resolved raster as the final composition target. On a path returning pixels to the host, readback covers that raster. This lets a small preview avoid composing and transferring an entire native frame. Individual inputs can have independent resolution requirements, such as decoded footage or a cached spatial render. Fixed costs such as opening a document can still dominate a small request.

Changing bounds preserves sample time, camera framing, geometry, text layout, mask coverage in scene coordinates, and the authored extent of strokes and filters. For example, a 12-unit stroke at one-sixth scale spans two output pixels before antialiasing. Edge coverage, texture sampling and filter discretization can vary with raster resolution. Picture caches distinguish resolutions whenever reusing an entry would change the requested sampling.

A viewer supplies its presentation size in device pixels. Its document coordinates remain those of the authored viewport for editing, picking and HUD alignment. Changing the presentation size can request another picture at the current time. It carries no document edit or seek. Each consumer owns its size, including a concurrent export.

## Replacement, lifetime and load

Exact requests are independent. A caller can opt into latest-only delivery within a stream it owns. An accepted replacement supersedes older outstanding requests in that stream. A refused replacement leaves the previous request eligible to complete. A superseded request receives a cancellation outcome. Another stream or an exact request for the same source retains its own outcome.

Cancellation and completion have one winner. A completed outcome is final. Closing a stream settles its outstanding requests. Closing a session ends admission for it and cancels its outstanding work. Closing an instance applies that rule to its sessions. Work in other sessions survives a sibling session closing.

The engine bounds admitted work and undelivered pictures. A slow consumer or a batch producer must encounter backpressure. A host can submit an interactive request independently of a batch finishing. Scheduling order, worker count, GPU sharing, and simultaneous physical execution are implementation choices. Responsiveness under contention requires measurement on the target device.

## Acceptance cases

| Scenario | Required observation |
| --- | --- |
| Submit A and B from distinct sessions at the same numeric revision. Edit A before delivery. | Each result identifies its originating request. A successful A picture matches the earlier revision, including linked assets. |
| Render the same scene directly and through two slipped placements. | Each sample follows its requested clock. Resizing the output preserves the framing. |
| Scrub viewer B while viewer C and a batch request the same snapshot. | Only outstanding requests in B's replacement stream are superseded. Every accepted request receives one outcome. |
| Saturate capacity, retry after draining, and race cancellation against delivery. | Refusal is observable, accepted work stays bounded, and each accepted request settles once. |
| Close a session with queued and running work. Repeat with two instances in one process. | Other sessions continue. Released resources can serve subsequent opens. |

### Output-resolution acceptance cases

| Scenario | Required observation |
| --- | --- |
| Render the 1920 × 1080 example above on a cache miss. | The final target and readback extent are 320 × 180. The picture contains the full composition. A byte count at the host alone cannot establish the target size. |
| Render one frozen sample at native and fitted sizes. Include wrapped text, a mask, and source and backdrop blur. | Line breaks, mask landmarks, and the visible extent of each effect correspond in authored space within sampling tolerance. Native renders reproduce their established pixels. |
| Resize a viewer during playback or a tentative edit while another consumer renders native. | The viewer presents the current size and keeps its clock and HUD registration. A late picture for the former size cannot replace one for the new size. The other consumer receives its requested raster. |

The [host protocol](../../spec/host-protocol.md) owns transport and presentation. The [editor session](../../spec/editor-session.md) owns edits and revision transitions. A cover, CLI frame export and editor viewer can each consume the picture contract.
