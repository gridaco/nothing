# Editor scene updates

A transform starts with resolved geometry in picture pixels. The HUD provides the handle, constraints and motion. The editor resolves authored layer addresses and each layer's local clock, then reads the motion back into typed value edits. Nudge, inspector edits, transform release and undo use the same authored values and the same revision acceptance path. [HUD contracts](../../hud/README.md) · [Session contract](../../../spec/editor-session.md)

## Accepted edits

Write the touched artwork into a private draft with the format's source-preserving editor. Decode each changed definition once and verify that it differs only in the targeted pose fields. Apply those poses to all runtime occurrences and compute revision damage. Reuse the accepted dependency observations and check the saved inputs around preparation. Time ranges, resource dependencies and layer addresses come from the accepted revision.

The running transport stages the exact parked picture and checks the input observations again before adopting a transform revision. Resource reuse follows the validated candidate and its damage. The existing full candidate path covers edits that change render resources and the shape of the project. An unsuccessful candidate leaves the accepted picture, revision and undo stack intact. Saving is separate from accepting the edit and retains the session's existing conflict and retry rules.

## Selection in history

The session records selection at the action boundary. Pointer previews can change the HUD during a press or marquee. Capture the selection before the press and record the final result on release. If the press becomes a document edit, use those before and after selections on the document entry. Restore the press selection on cancellation.

History tracks ordered target references and their scope. Keep a selection-only replay on the state and HUD path. A document entry restores its selection after the candidate is accepted, using the addresses for that side of the edit. Apply the same rule to undo and redo so a moved placement or a restored layer resolves against the correct revision.

The session chooses what to record and the history module owns stack ordering and branching. A new selection step preserves document redo, and a new document edit clears it. Bookmarks share the authored source bytes for their captured revision. An external reload retains a target only when its owning indexes and source still match the bookmark. This check prevents a reused address from selecting a different object until authored IDs are available. A selection bookmark is best-effort context for a document entry. [Session contract](../../../spec/editor-session.md#undo-and-redo)

## Held transforms

Keep the press-time revision, frame, targets and authored values for the gesture. Project each tentative edit onto the active runtime occurrences and sample them with the normal compositor. Preserve local key timing, dependent text anchors, masks, blend order and the placements that share artwork. Keep the pose adapter next to the editor and check it against the regular XML writer and reader whenever transform semantics change.

Keep the maximum distance from the press for threshold crossing. A host can replace pending move and marquee samples with the latest position and modifiers. Rotation and resize keep their ordered samples through angle wrapping and temporarily invalid scales. The editor keeps one picture render in flight and remembers the newest pending pose. Pictures can skip intermediate sequences. An active gesture can present a completed picture while its newest pose waits. A new gesture, cancellation or release invalidates the old gesture's pictures.

During the hold, ordinary render requests, exports, thumbnails, document inspection and history use the accepted revision. The private render temporarily applies pose fields on the worker and restores them after sampling, including after errors. Resource caches can reuse their content keys. The accepted composed-frame cache takes only accepted pictures.

The inspector overlays per-layer typed values from the gesture response on its accepted property list. The editor samples a keyed edit at the layer's held local frame. The same source values drive the picture. This readout needs neither another property request nor a finished picture. Keep timeline keys on the accepted revision and carry the terminal values through the inspector's handoff to the new property list.

Release applies the exact terminal pointer sample and commits once. The host holds the last tentative picture through the transition and keeps the last accepted picture for cancel or failure. In an autosaving session, a compatible external reload can reapply the tentative values atomically. If release detects the external save first, it performs the same rebase. Use deterministic picture and history checks to qualify changes, and the timed traces to find remaining renderer or presentation work. [Transport](../transport/artwork.rs) · [Performance harness](../../../docs/performance.md)

## Held text

The editor owns the draft string, grapheme selection, local undo and IME replacement range. The format adapter checks whether the target has writable plain copy and accepts one final `Copy` edit. Keep the buffer and edit commands independent of XML and host input events. [Text session](text_edit/mod.rs) · [Buffer](text_edit/buffer.rs)

Entry selects the full copy. The presenter recognizes completed taps in screen coordinates and sends their normalized count. The session resolves that count against the shaped layout at the displayed sequence. A drag extends a range and breaks the tap sequence.

The session can recognize a text-edit gesture and refuse entry when the resolved label has spans. Return the rejection in the interaction reply with the current editor state. Keep it out of session state and history so a later state read cannot replay it. The host chooses how to present the message. [Interaction reply contract](../../../spec/editor-session.md#control-api) · [Span editing backlog](../../../wg/todos/editor.md#text-editing)

Build the draft glyph runs and editing geometry from the same Skia paragraph with the accepted font. Treat UTF-16 positions as a layout or input boundary and keep internal positions on UTF-8 grapheme boundaries. Preserve directional edges and affinity at wraps. A provisional shape can show a missing-glyph mark during IME composition. Acceptance still checks the pinned font's coverage. [Layout](../render/text/edit.rs)

Advance the picture sequence only when the display string changes. Use the same bounded render worker as held transforms. Its typed override updates the active runtime placements and resolves dependent text anchors with the accepted layout rule. The worker restores the project after the render, including on error, and removes temporary text resources. Caret and selection movement reuse the layout and blinking belongs to the presenter. The presenter pairs geometry with the corresponding picture sequence. [Runtime override](../project/text_patch.rs) · [Host protocol](../../../spec/host-protocol.md)

Rebind a draft after an external reload only if the accepted edit target was retained and its starting copy still matches. A detached draft stays available to copy and its commit is refused. Continue to use the accepted project for ordinary renders, previews for other consumers, and writeback until a validated text edit finishes.
