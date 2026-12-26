# Editor HUD interaction design

`nothing-editor-hud` is a private Rust crate under `engine/hud/`. `EditorSession` supplies its inputs and applies the resulting intents. [Editor integration](../src/editor/viewport.rs) · [Editor session contract](../../spec/editor-session.md)

## Boundary

`nothing-engine` depends on `nothing-editor-hud` as a local Cargo library. Keep the HUD crate on the Rust standard library so layout and routing tests can build on their own. The crate boundary lets Cargo enforce the dependency direction and gives the interaction tests a build that needs only the Rust toolchain.

| Owner | Responsibility |
| --- | --- |
| `nothing-editor-hud` | Define picture-space primitives and transform geometry. Resolve control marks, hit regions, pointer intent, resize constraints, snapping, and distance geometry from supplied values. |
| `EditorSession` | Sample the scene at the displayed revision and frame. Resolve selection identity, transform capabilities, and neighboring geometry. Apply one resolved gesture to its edit targets and own transactions, history, and writeback. |
| Engine HUD painter | Paint the accepted outline and control marks into the existing view-clipped tile. [Painter](../src/editor/hud.rs) That happens on [a graphics device of its own](../src/render/interface.rs), so a tile doesn't wait for a picture of the film. |
| Presenter | Capture input, supply view and pointer data, and give immediate marquee and drag feedback. Present the latest accepted HUD and picture. [Electron viewer](../../web/editor-kit/src/view/viewer.ts) |

Pass resolved geometry, capabilities, and hit facts as values or borrowed inputs. Ask the session for a scene pick only when the interaction needs one. Keep layer references, scene traversal, revision validation, and authored edits in the session. The HUD may retain the facts a pending press needs. Selection itself has one owner.

## Adapting authored elements

The adapter supplies what the sampled element can show and what the editor can edit. Use the element's model and evaluated pose to produce these facts. Keep the saved syntax and element names at the engine boundary.

- **An outline.** Supply a clipped boundary and optional detail strokes with their clipping polygon. A line of text becomes a segment. A vector contour becomes a path with a painter-supplied representation. The HUD decides which strokes receive selection or hover emphasis and falls back to the boundary when a cue has no details. The engine adapter projects Nothing's sampled marks and keeps their `layerGeometry` wire representation. [Primitives](src/primitives.rs) · [Outline adapter](../src/editor/geometry/outline.rs)
- **A transform box.** Supply local bounds, the full affine into picture space, and capabilities for move, rotation, and resizing on each local axis. The same box determines control geometry and the held and opposite anchors. An element that can only move still gets a move body. An element with read-only geometry still gets an outline. Advertise a capability once the editor can apply it at the sampled frame and include it in the existing history transaction. [Transform controls](src/controls.rs) · [Nothing edit adapter](../src/editor/handles.rs)
- **A shared transform.** Present a selection as one box with the capabilities common to all effective members. Capture its picture-space box at press time and apply one affine to every effective member through that member's sampled parent. The shared box follows the accepted affine during the drag. The selection returns to its current picture-space envelope at rest. Reuse the ordinary box model for a shared box. [Nothing edit adapter](../src/editor/handles.rs)
- **A scene hit.** Keep painted coverage, masks, hierarchy, and revision-scoped identity in the engine. Pass resolved hit facts to the HUD for gesture decisions. Box and stroke primitives describe feedback, so a new element's scene coverage uses the native picker. [Viewport integration](../src/editor/viewport.rs)
- **A size meter.** Pass sampled quads in local corner order, projected into picture pixels. The HUD measures one oriented box or the picture-space envelope of several. It supplies the bottom-facing edge midpoint, outward normal, and readable angle. The painter applies the view and draws a fixed-size label. [Size meter geometry](src/size_meter.rs)
- **Alignment and spacing cues.** Supply the frame rectangle, visible neighbor bounds, and moving bounds as picture-space values. Resolve neighbors once per gesture and remove every branch affected by the edit, including another occurrence of the same authored branch. The snap index is built once and queries its sorted coordinates when a sample moves. Option-hover measurements are a separate read-only operation on visible bounds. [Snap targets](src/snap.rs) · [Resize geometry](src/scale.rs) · [Spacing geometry](src/measurement.rs)

When adding an element, first exercise its existing outline and eligible controls. Add an outline adapter rule for a cue that needs another stroke. Add a HUD control model when the element introduces a distinct manipulation, such as moving an individual vertex. Cover format sampling and writeback in the engine tests. Cover combinations of primitives and capabilities in the crate tests.

## Interaction doctrine

**Draw for legibility and hit-test for reach.** Give each control its own visual and hit geometry. A corner can pair a small visible knob with a larger target. Edge and rotation regions can be virtual. Decorative marks have no hit effect. Use one layout to determine control availability for painting, pointer hits, and cursor feedback.

The native painter uses Grida's selection blue for the single outline stroke, the white grips' borders, and the size meter. Hover and detail marks use the lighter blue. Keep these paint choices in the painter and the reach rules in the HUD crate. [Nothing painter](../src/editor/hud.rs) · [Grida HUD defaults](https://github.com/gridaco/grida/blob/ebef91948c302f8d5b7687e7fbce05a9f6bdfabd/packages/grida-canvas-hud/surface/style.ts)

**Resolve overlaps by explicit priority.** Pick the winning control deterministically, with a defined tie rule. Keep the move body reachable when corners crowd small selections. Give each edge usable room along its own axis on narrow selections. Let corners yield as space shrinks, and hide resize and rotation controls at tiny sizes while preserving an eligible move body. Keep hit results independent of paint order.

**Use one meaning for a press.** Resolve a control hit first, with a scene pick as the fallback. Act on an unambiguous press immediately. Defer a press whose tap and drag mean different things until release or threshold crossing. Capture the target and relevant modifiers at press time, and distinguish them from constraints that can change during the drag. A selected-body tap can narrow or toggle the selection. A drag can preserve the selection and start a move when the edit is supported. Cancellation drops pending intent or asks the session to restore an active edit.

**Keep scene targeting explicit.** Use the same scene target resolution for hover and tap. Keep hierarchy, coverage, masks, wipes, footage fallback, and marquee membership in the editor integration. A live marquee recomputes from its gesture-start selection and sampled scope. Each preview is transient selection state.

**Define a control by what it edits.** Keep its gesture, priority, cursor, and intent together. When controls can target the same geometry, specify which wins and test the overlap. Introduce a separate control model when it has distinct edit behavior. Use style values for visual variation.

**Keep the edit binding replaceable.** A selected occurrence is an evaluated target. Its authored address, local clock, and writable values are responsibilities of the engine adapter. Today the adapter drops a descendant when its selected ancestor already moves it in the same occurrence. It withholds a shared transform when separate effective members overlap in the same authored branch or any effective member is unavailable. It prepares all value changes from the press-time draft, validates the candidate revision, and records one history step. If paths, clocks, animation, or the write model change, adapt this mapping and its transaction tests. The HUD's bounds, hit rules, and guide geometry still describe the same gesture.

## Coordinates and transport

- Measure pointer reach and drag thresholds in logical screen pixels, which are CSS pixels in Electron. Use the full sampled affine and its inverse for transformed control geometry. A picture-space axis-aligned bounding box loses the local axes of a rotated or skewed layer.
- Keep edit anchors and deltas in the existing picture or layer coordinates. For HUD tiles, `view.scale / view.density` gives logical pixels per picture pixel. Pointer commands already express its reciprocal as `pixel`. The painter uses device pixels to rasterize the result. [View and pointer units](../../spec/editor-session.md#the-view-an-outline-is-drawn-for)
- Start a gesture against the displayed revision and frame. Preserve the first threshold crossing, event order, and final position when coalescing motion. The session owns revision changes produced by the edit. Preserve the session's reload and cancellation semantics while late sidecar replies are in flight. [Writeback and reload](../../spec/editor-session.md#writing-as-it-goes-beside-another-writer)
- Take the same accepted affine and HUD version as the layer edit. A presenter may move the last outline while a new step is pending. Keep guides tied to the picture and refresh them on HUD-only changes. Modifier-only changes can send the last point again.
- A snap guide carries the aligned picture-space anchors from the winning match. For resize, the moving anchor is the held point. Project those points into the view and draw the crosses at a fixed screen size.
- The hit test supplies the cursor's control and projected direction. During a drag, use the held control and the transform already used to preview the box. Cursor artwork and the fixed pointer hotspot belong to the presenter, so updating the cursor needs no HUD tile request. [Electron cursor renderer](../../web/editor-kit/src/view/transform-cursor.ts)
- Keep the latest accepted raster while a new view is pending. Pin its CSS dimensions to its original device density and reproject it with the current view. Replace the backing store only after a usable tile arrives. During a seek or edit, the presenter can show the same selection for up to 150 ms while asking for the displayed picture's HUD. Input still goes through the session's current-frame picking. Clear on an incompatible subject, a current empty response, playback, or expiry. [HUD presenter](../../web/editor-kit/src/view/editor-hud.ts)

## Text editing

Text mode consumes a caret segment, selection quads and preedit segments from the editor's text layout. The editor resolves the text target and maps its layout into picture space. The presenter projects those marks to the viewport, keeps stroke widths in screen pixels, and uses the same caret for platform IME placement. The text session, authored copy and platform event ordering stay outside the HUD crate. [Text session contract](../../spec/editor-session.md#editing-plain-text)

## Failure modes to review

| Pattern | Failure |
| --- | --- |
| Hit-testing painted pixels, draw bounds, or DOM nodes | A style or layering change alters what the user can grab. |
| Fixed corner-first priority at every size | Corner targets can consume the entire move body at low zoom. |
| Duplicating target resolution in the presenter | Hover, cursor, and press disagree when the view or accepted picture changes. |
| Teaching the HUD authored tags or property names | A format change forces edits to layout, routing, and presentation for the same behavior. |
| Applying selection changes on every press | A press can discard the selection before the user starts a drag. |
| Coalescing across threshold crossing or release | A drag that crosses the threshold and returns can turn into a tap, or the last position can be lost. |
| Fitting a new transform envelope on every pointer sample | A shared rotation moves its own anchors and resizes the control box while it turns. |
| Applying per-member corrections or writing members as separate edits | Group spacing drifts and undo or reload can leave the gesture partly applied. |
| Computing snapping twice or moving a guide with the speculative outline | Guides no longer identify the alignment the edit actually used. |
| Clearing the HUD before its replacement arrives | Resize and scrub can alternate between outline and blank, even when selection stays the same. |
| Passing a scene snapshot or serialized commands into the HUD crate | Pointer traffic incurs copies, and the crate starts carrying document and host concerns. |

## Interaction coverage

1. **Handle arbitration.** The layout supplies predictable reach for move, corner resize, edge resize, and rotation at comfortable, narrow, and tiny projected sizes. [Controls](src/controls.rs)
2. **Pointer intent.** The decision table covers handles, selected bodies, other content, and empty space. The session routes normalized pointer input and exposes direct edit commands to scripted callers. Keep regressions for threshold crossing, release, cancellation, and one undo entry for a completed edit. [Pointer decisions](src/intent.rs)
3. **Scene selection.** Group focus and drill-down follow artwork occurrences. Live additive marquee and shared transforms both use gesture-start baselines. [Selection policy](../src/editor/selection.rs)
4. **Precision edits.** Pointer drags snap on their active axes, and keyboard nudges apply exact picture-space deltas. The resize math retains its anchor under reflection, skew, Option-center resize, and Shift aspect lock. Spacing labels and guide strokes stay decorative. [Snap math](src/snap.rs) · [Resize math](src/scale.rs) · [Spacing math](src/measurement.rs)

Name Rust tests for observable behavior. Check visible marks and hit results independently, then check their agreement on availability. Exercise overlap, full affine projection, zoom, display density, and pointer sequences without opening a document. Run `cargo test --locked -p nothing-editor-hud`. Add session and CLI cases for frame, revision, and edit semantics. Use the Electron harness for capture, cursor, and feedback while sidecar work is pending. [Nothing test guide](../../docs/tests.md) · [Electron harness](../../hosts/electron/README.md#what-to-run-when-changing-the-host)

The crate is statically linked into the engine. Use direct calls, small values or borrows, and bounded storage for the fixed transform controls. Keep the existing image and command transport. Cross-crate code generation can affect inlining, so verify the first slice in a release build. Compare layout and hit cost and input-to-HUD latency with the same pointer replay, project, view, and device. Record median and tail timings along with the resolved controls. [Performance guide](../../docs/performance.md)

## Grida references

- [HUD architecture, render and hit separation, and UX test doctrine](https://github.com/gridaco/grida/blob/ebef91948c302f8d5b7687e7fbce05a9f6bdfabd/packages/grida-canvas-hud/README.md)
- [Small-content control priority and reachable move body](https://github.com/gridaco/grida/blob/ebef91948c302f8d5b7687e7fbce05a9f6bdfabd/test/canvas-hud-priority-small-content.md)
- [Selection intent decision tree](../../../docs/wg/canvas/ux-surface/selection-intent.md) and [selection scenarios](../../../docs/wg/canvas/ux-surface/selection.md)
- [SVG group targeting](https://github.com/gridaco/grida/blob/ebef91948c302f8d5b7687e7fbce05a9f6bdfabd/packages/grida-svg-editor/docs/group-first-targeting.md) and [marquee policy](https://github.com/gridaco/grida/blob/ebef91948c302f8d5b7687e7fbce05a9f6bdfabd/packages/grida-svg-editor/docs/marquee-selection.md)
