# Editor scene updates

A transform starts with resolved geometry in picture pixels. The HUD provides the handle, constraints and motion. The editor resolves authored layer addresses and each layer's local clock, then reads the motion back into typed value edits. Nudge, inspector edits, transform release and undo use the same authored values and the same revision acceptance path. [HUD contracts](../../hud/README.md) · [Session contract](../../../spec/editor-session.md)

## Accepted edits

Write the touched artwork into a private draft with the format's source-preserving editor. Decode each changed definition once and verify that it differs only in the targeted pose fields. Apply those poses to all runtime occurrences and compute revision damage. Reuse the accepted dependency observations and check the saved inputs around preparation. Time ranges, resource dependencies and layer addresses come from the accepted revision.

The running transport stages the exact parked picture and checks the input observations again before adopting a transform revision. Resource reuse follows the validated candidate and its damage. The existing full candidate path covers edits that change render resources and the shape of the project. An unsuccessful candidate leaves the accepted picture, revision and undo stack intact. Saving is separate from accepting the edit and retains the session's existing conflict and retry rules.

## Held transforms

Keep the press-time revision, frame, targets and authored values for the gesture. Project each tentative edit onto the active runtime occurrences and sample them with the normal compositor. Preserve local key timing, dependent text anchors, masks, blend order and the placements that share artwork. Keep the pose adapter next to the editor and check it against the regular XML writer and reader whenever transform semantics change.

Keep the maximum distance from the press for threshold crossing. A host can replace pending move and marquee samples with the latest position and modifiers. Rotation and resize keep their ordered samples through angle wrapping and temporarily invalid scales. The editor keeps one picture render in flight and remembers the newest pending pose. Pictures can skip intermediate sequences. An active gesture can present a completed picture while its newest pose waits. A new gesture, cancellation or release invalidates the old gesture's pictures.

During the hold, ordinary render requests, exports, thumbnails, document inspection and history use the accepted revision. The private render temporarily applies pose fields on the worker and restores them after sampling, including after errors. Resource caches can reuse their content keys. The accepted composed-frame cache takes only accepted pictures.

The inspector overlays per-layer typed values from the gesture response on its accepted property list. The editor samples a keyed edit at the layer's held local frame. The same source values drive the picture. This readout needs neither another property request nor a finished picture. Keep timeline keys on the accepted revision and carry the terminal values through the inspector's handoff to the new property list.

Release applies the exact terminal pointer sample and commits once. The host holds the last tentative picture through the transition and keeps the last accepted picture for cancel or failure. In an autosaving session, a compatible external reload can reapply the tentative values atomically. If release detects the external save first, it performs the same rebase. Use deterministic picture and history checks to qualify changes, and the timed traces to find remaining renderer or presentation work. [Transport](../transport/artwork.rs) · [Performance harness](../../../docs/performance.md)
