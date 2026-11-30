# Editor HUD interaction design

`n4-editor-hud` is a private Rust crate under `engine/hud/`. `EditorSession` supplies its inputs and applies the resulting intents. [Editor integration](../src/editor/viewport.rs) · [Editor session contract](../../spec/editor-session.md)

## Boundary

`n4-engine` depends on `n4-editor-hud` as a local Cargo library. Keep the HUD crate on the Rust standard library so layout and routing tests can build on their own. The crate boundary lets Cargo enforce the dependency direction and gives the interaction tests a build that needs only the Rust toolchain.

| Owner | Responsibility |
| --- | --- |
| `n4-editor-hud` | Define picture-space primitives and transform geometry. Build viewport control marks and hit regions from geometry and capabilities. Resolve control priority and cursor. Classify normalized pointer events and return typed intents. |
| `EditorSession` | Sample scene geometry and coverage at the displayed revision and frame. Resolve scene targets and own selection, transform transactions, history, and writeback. Apply the HUD's intents through those existing edit paths. |
| Engine HUD painter | Paint the accepted outline and control marks into the existing view-clipped Skia tile. [Painter](../src/editor/hud.rs) |
| Presenter | Capture input, supply view and pointer data, and give immediate marquee and drag feedback. Present the latest accepted HUD and picture. [Electron viewer](../../web/editor-kit/src/view/viewer.ts) |

Pass resolved geometry, capabilities, and hit facts as values or borrowed inputs. Ask the session for a scene pick only when the interaction needs one. Keep layer references, scene traversal, revision validation, and authored edits in the session. The HUD may retain the facts a pending press needs. Selection itself has one owner.

## Adapting authored elements

The adapter supplies what the sampled element can show and what the editor can edit. Use the element's model and evaluated pose to produce these facts. Keep the saved syntax and element names at the engine boundary.

- **An outline.** Supply a clipped boundary and optional detail strokes with their clipping polygon. A line of text becomes a segment. A vector contour becomes a path with a painter-supplied representation. The HUD decides which strokes receive selection or hover emphasis and falls back to the boundary when a cue has no details. The engine adapter projects N4's sampled marks and keeps their `layerGeometry` wire representation. [Primitives](src/primitives.rs) · [Outline adapter](../src/editor/geometry/outline.rs)
- **A transform box.** Supply local bounds, the full affine into picture space, and capabilities for move, rotation, and resizing on each local axis. The same box determines control geometry and the held and opposite anchors. An element that can only move still gets a move body. An element with read-only geometry still gets an outline. Advertise a capability once the editor can apply it at the sampled frame and include it in the existing history transaction. [Transform controls](src/controls.rs) · [N4 edit adapter](../src/editor/handles.rs)
- **A scene hit.** Keep painted coverage, masks, hierarchy, and revision-scoped identity in the engine. Pass resolved hit facts to the HUD for gesture decisions. Box and stroke primitives describe feedback, so a new element's scene coverage uses the native picker. [Viewport integration](../src/editor/viewport.rs)

When adding an element, first exercise its existing outline and eligible controls. Add an outline adapter rule for a cue that needs another stroke. Add a HUD control model when the element introduces a distinct manipulation, such as moving an individual vertex. Cover format sampling and writeback in the engine tests. Cover combinations of primitives and capabilities in the crate tests.

## Interaction doctrine

**Draw for legibility and hit-test for reach.** Give each control its own visual and hit geometry. A corner can pair a small visible knob with a larger target. Edge and rotation regions can be virtual. Decorative marks have no hit effect. Use one layout to determine control availability for painting, pointer hits, and cursor feedback.

**Resolve overlaps by explicit priority.** Pick the winning control deterministically, with a defined tie rule. Keep the move body reachable when corners crowd small selections. Give each edge usable room along its own axis on narrow selections. Let corners yield as space shrinks, and hide resize and rotation controls at tiny sizes while preserving an eligible move body. Keep hit results independent of paint order.

**Use one meaning for a press.** Resolve a control hit first, with a scene pick as the fallback. Act on an unambiguous press immediately. Defer a press whose tap and drag mean different things until release or threshold crossing. Capture the target and relevant modifiers at press time, and distinguish them from constraints that can change during the drag. A selected-body tap can narrow or toggle the selection. A drag can preserve the selection and start a move when the edit is supported. Cancellation drops pending intent or asks the session to restore an active edit.

**Keep scene targeting explicit.** Use the same scene target resolution for hover and tap. Keep hierarchy, coverage, masks, wipes, footage fallback, and marquee membership in the editor integration. A live marquee recomputes from its gesture-start selection and sampled scope. Each preview is transient selection state.

**Define a control by what it edits.** Keep its gesture, priority, cursor, and intent together. When controls can target the same geometry, specify which wins and test the overlap. Introduce a separate control model when it has distinct edit behavior. Use style values for visual variation.

## Coordinates and transport

- Measure pointer reach and drag thresholds in logical screen pixels, which are CSS pixels in Electron. Use the full sampled affine and its inverse for transformed control geometry. A picture-space axis-aligned bounding box loses the local axes of a rotated or skewed layer.
- Keep edit anchors and deltas in the existing picture or layer coordinates. For HUD tiles, `view.scale / view.density` gives logical pixels per picture pixel. Pointer commands already express its reciprocal as `pixel`. The painter uses device pixels to rasterize the result. [View and pointer units](../../spec/editor-session.md#the-view-an-outline-is-drawn-for)
- Start a gesture against the displayed revision and frame. Preserve the first threshold crossing, event order, and final position when coalescing motion. The session owns revision changes produced by the edit. Preserve the session's reload and cancellation semantics while late sidecar replies are in flight. [Writeback and reload](../../spec/editor-session.md#writing-as-it-goes-beside-another-writer)

## Failure modes to review

| Pattern | Failure |
| --- | --- |
| Hit-testing painted pixels, draw bounds, or DOM nodes | A style or layering change alters what the user can grab. |
| Fixed corner-first priority at every size | Corner targets can consume the entire move body at low zoom. |
| Duplicating target resolution in the presenter | Hover, cursor, and press disagree when the view or accepted picture changes. |
| Teaching the HUD authored tags or property names | A format change forces edits to layout, routing, and presentation for the same behavior. |
| Applying selection changes on every press | A press can discard the selection before the user starts a drag. |
| Coalescing across threshold crossing or release | A drag that crosses the threshold and returns can turn into a tap, or the last position can be lost. |
| Passing a scene snapshot or serialized commands into the HUD crate | Pointer traffic incurs copies, and the crate starts carrying document and host concerns. |

## Interaction coverage

1. **Handle arbitration.** The layout supplies predictable reach for move, corner resize, edge resize, and rotation at comfortable, narrow, and tiny projected sizes. [Controls](src/controls.rs)
2. **Pointer intent.** The decision table covers handles, selected bodies, other content, and empty space. The session routes normalized pointer input and exposes direct edit commands to scripted callers. Keep regressions for threshold crossing, release, cancellation, and one undo entry for a completed edit. [Pointer decisions](src/intent.rs)
3. **Scene selection.** Group focus and drill-down follow artwork occurrences, and live additive marquee uses a gesture-start baseline. Multi-layer transform transactions need their own design because several placed occurrences can refer to the same authored layer. [Selection policy](../src/editor/selection.rs)

Name Rust tests for observable behavior. Check visible marks and hit results independently, then check their agreement on availability. Exercise overlap, full affine projection, zoom, display density, and pointer sequences without opening a document. Run `cargo test --locked -p n4-editor-hud`. Add session and CLI cases for frame, revision, and edit semantics. Use the Electron harness for capture, cursor, and feedback while sidecar work is pending. [N4 test guide](../../docs/tests.md) · [Electron harness](../../hosts/electron/README.md#what-to-run-when-changing-the-host)

The crate is statically linked into the engine. Use direct calls, small values or borrows, and bounded storage for the fixed transform controls. Keep the existing image and command transport. Cross-crate code generation can affect inlining, so verify the first slice in a release build. Compare layout and hit cost and input-to-HUD latency with the same pointer replay, project, view, and device. Record median and tail timings along with the resolved controls. [Performance guide](../../docs/performance.md)

## Grida references

- [HUD architecture, render and hit separation, and UX test doctrine](https://github.com/gridaco/grida/blob/ebef91948c302f8d5b7687e7fbce05a9f6bdfabd/packages/grida-canvas-hud/README.md)
- [Small-content control priority and reachable move body](https://github.com/gridaco/grida/blob/ebef91948c302f8d5b7687e7fbce05a9f6bdfabd/test/canvas-hud-priority-small-content.md)
- [Selection intent decision tree](https://github.com/gridaco/nothing/blob/589defb8ec67e8df1c25775e0ae213663e3e0231/docs/wg/canvas/ux-surface/selection-intent.md) and [selection scenarios](https://github.com/gridaco/nothing/blob/589defb8ec67e8df1c25775e0ae213663e3e0231/docs/wg/canvas/ux-surface/selection.md)
- [SVG group targeting](https://github.com/gridaco/grida/blob/ebef91948c302f8d5b7687e7fbce05a9f6bdfabd/packages/grida-svg-editor/docs/group-first-targeting.md) and [marquee policy](https://github.com/gridaco/grida/blob/ebef91948c302f8d5b7687e7fbce05a9f6bdfabd/packages/grida-svg-editor/docs/marquee-selection.md)
