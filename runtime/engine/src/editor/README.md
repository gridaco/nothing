# Editor scene updates

A transform starts with resolved geometry in picture pixels. The HUD provides the handle, constraints and motion. The editor resolves authored layer addresses and each layer's local clock, then reads the motion back into typed value edits. Nudge, inspector edits, transform release and undo use the same authored values and the same revision acceptance path. [HUD contracts](../../hud/README.md) · [Session contract](../../../spec/editor-session.md)

## Accepted edits

The editor writes changed NCF attributes with the format's source-preserving
editor. The normal project candidate reads the draft and computes revision
damage. The running transport validates the parked picture and checks disk
inputs before adopting the revision. A rejected candidate leaves the accepted
picture and undo stack intact. Saving follows the session's conflict and retry
rules.

## Selection in history

The session records selection at the action boundary. Pointer previews can change the HUD during a press or marquee. Capture the selection before the press and record the final result on release. If the press becomes a document edit, use those before and after selections on the document entry. Restore the press selection on cancellation.

History tracks ordered target references and their scope. Keep a selection-only replay on the state and HUD path. A document entry restores its selection after the candidate is accepted, using the addresses for that side of the edit. Apply the same rule to undo and redo so a moved placement or a restored layer resolves against the correct revision.

The session chooses what to record and the history module owns stack ordering and branching. A new selection step preserves document redo, and a new document edit clears it. Bookmarks share the authored source bytes for their captured revision. An external reload retains a target only when its owning indexes and source still match the bookmark. This check prevents a reused address from selecting a different object until authored IDs are available. A selection bookmark is best-effort context for a document entry. [Session contract](../../../spec/editor-session.md#undo-and-redo)

## Held transforms

Keep the press-time revision, frame, targets and authored values for the gesture. Keep typed scalar pose changes keyed by the accepted file and node. The normal compositor and the HUD sample the same private patch. The worker reuses the accepted scene and decoded resources and reuses untouched scenes and the leading drawables preceding the first edited owner at the held time. Release writes the final scalar values into the authored document. Animated fields keep their keys and current base values.

Keep the maximum distance from the press for threshold crossing. A host can replace pending move and marquee samples with the latest position and modifiers. Rotation and resize keep their ordered samples through angle wrapping and temporarily invalid scales. The editor keeps one picture render in flight and remembers the newest pending pose. Pictures can skip intermediate sequences. An active gesture can present a completed picture while its newest pose waits. A new gesture, cancellation or release invalidates the old gesture's pictures.

During the hold, ordinary render requests, exports, thumbnails, document inspection and history use the accepted revision. The private render passes the patch through sampled pose evaluation. It keeps the accepted scene and its source buffers available to other requests. The accepted composed-frame cache takes only accepted pictures.

The HUD renders the sampled geometry with fixed-size chrome at the requested view. Its independent response identifies the exact gesture and pose. The inspector overlays per-layer typed values from the gesture response on its accepted property list. The same draft source drives the picture and the returned values. This readout needs neither another property request nor a finished picture. Keep timeline keys on the accepted revision and carry the terminal values through the inspector's handoff to the new property list.

Release applies the exact terminal pointer sample and commits once. The host holds the last tentative picture through the transition and keeps the last accepted picture for cancel or failure. An accepted external reload cancels a tentative transform. If release detects a disk change first, the normal revision transaction reports it. Use deterministic picture and history checks to qualify changes, and the timed traces to find remaining renderer or presentation work. [Transport](../transport/artwork.rs) · [Performance harness](../../../docs/performance.md)

## Held text

The session owns the literal draft string, grapheme selection, local undo
and IME replacement range. The shaper that describes the text of a frame
also supplies visual lines, glyph cluster positions and the sampled scene
transform. The session uses those positions for screen clicks, wrap
affinity, selection and caret movement.
[Text session](text_edit/mod.rs) · [NCF layout](../render/ncf/text/edit.rs)

The same bounded worker renders private text and transform patches against
the accepted scene. Text draft pictures and caret geometry share a sequence.
Caret-only changes reuse the picture. A provisional IME picture can show
missing-glyph placeholders while the accepted render validates the final
copy against the bound font. Release saves the literal text range as one
undoable edit. [Preview mailbox](preview.rs) · [Host protocol](../../../spec/host-protocol.md)

A reload can rebind the buffer when the same occurrence still samples the
same source bytes. An incompatible source leaves the draft available for
copying and prevents it from overwriting the new source.
