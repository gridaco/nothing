# Can a script revise the cut I have open?

**17 December 2026 · Evidence for [RFC 0017](../rfcs/0017-scripted-edits.md).**
A script can already try an edit, sample the result and undo it in its
own session. Writing the same bytes from outside an artist's session
can leave that artist with a different history.

The [M10E follow-up](received-artwork.md#isolate-the-return) compares
editing one return on saved copies with rebuilding the cut. It also
tests a new use appearing after a color preview.

## Same file, different undo

A Python driver used the existing release CLI on macOS with Metal.
Each comparison used a temporary copy of [Route Card](../../examples/route-card/README.md).
The driver sent [editor commands](../../spec/editor-session.md#control-api)
over standard input, paired replies by ID, handled change notifications
separately and checked for refusals. No editor window, SDK extension or
authoring script was involved.

1. Open the copy with `nothing editor` in its default autosave mode. Inspect
   the placements. Both uses resolve to `route.nothing`. Through the
   second use, set the polyline's third point from `308,211` to
   `308,164`. Check the file, a clean draft and an available undo.
2. Set the upper arrow paint from `#F9DE6680` to `#F5B8FF80`, again
   through the second use. Run once in the same session and once from
   a second session opened **after** the first write. In the second
   run wait for the original session's `stateChanged` notification.
3. Compare the complete drawing bytes, sampled geometry and undo
   availability in the original session.

| Who wrote the color? | Original session after both writes | What the artist can undo there |
| --- | --- | --- |
| Original session | Revision 2, clean, arrow x = 422.125 | Undo the paint, then undo the bend. Each restored the exact previous bytes. |
| Second session | Revision 2, clean, arrow x = 422.125 | No step remained. The writer had its own undo for the paint. |

Both results matched the original drawing with exactly those two
substitutions. There was no race or stale write. The
[external reload rule](../../spec/editor-session.md#writing-as-it-goes-beside-another-writer)
drops steps that restore file snapshots. Marker history has different
rules. This control used two native sessions, **not** a desktop
integration test or a request from a production artist.

## Two drafts of one file

Repeat from the original in `nothing editor --manual-save`. Move the bend
in A, leave it unsaved, then open B on the same directory. In B change
only the paint. Read the arrow origin from `layerGeometry` in each
session. The coordinates below are the translation in `localToComposition`,
rounded to three decimals.

| Reader | Revision | Film frame 30, first use | Film frame 60, second use |
| --- | ---: | --- | --- |
| B on open | 0 | (438.041, 205.203) | (438.041, 205.203) |
| A after the bend | 1 | (422.125, 206.911) | (422.125, 206.911) |
| B after the paint | 1 | (438.041, 205.203) | (438.041, 205.203) |
| A after its undo | 2 | (438.041, 205.203) | (438.041, 205.203) |

The saved inputs stayed unchanged. A revision number has meaning
[within one session](../../spec/editor-session.md#addressing-and-state).
The selected use directed the lookup. Both uses still shared the
drawing.

**Reproduction details.** In the [timeline](../../examples/route-card/composition.timeline)
the placements start at 8 and 52, with in-points 0 and 14. Both
samples are 22/24 seconds into the drawing, or 27.5 frames at 30 fps.
At frame 52 the original second use instead returned (314.388, 211).
Querying 30, 60, 52 and 30 left the playhead at zero and selection
empty. The arrow layer is `[0,4]`. The `setNcfAttribute` element paths
for `points` and `color` are `[0,0]` and `[0,4,1,1,0]` in this fixture.

In a separate manual-save run, after changing the paint at revision 0,
a geometry read with the old revision returned `staleRevision`.
Undo, redo, save and reopen preserved exactly the intended substitution.
The other original files were unchanged. A lock file remained beside
the drawing.

## What the alternatives cover

- [Stellar Parallax](stellar-parallax.md) and [PIP!](pip.md#the-handoff)
  both supplied source for revision. Neither production tested an
  artist requiring the original editor's history.
- The existing [Python project editor](../../../sdk/python/README.md#edit-a-saved-shot-with-nothing)
  guards a saved file. In [Wren](film-animation.md#select-the-second-wave)
  a local action lookup plus that editor matched the intended result
  after a structural change. The fixed address still validated while
  editing the wrong action.
- The [JS host kit](../../web/editor-kit/README.md) already separates
  inspecting a project from mounting a preview. An
  [Assistant comment](../../hosts/electron/README.md#comment-from-the-editor)
  can carry a target to another process. Neither opening a second
  session nor receiving a target gives the recipient the first
  session's history.

## What this says about bindings

[Ring 0](../ring-0.md#r01) describes what an edit must preserve.
[Ring 1](../ring-1.md#p07) distinguishes inspection from
[revision](../ring-1.md#p12). Neither decides where code runs.
A Python recipe can choose which cuts to protect. The native evaluator
determines placed geometry. The session owns its history. These jobs
remain distinct if they share a process.

[PyO3](https://pyo3.rs/main/building-and-distribution.html) can expose
Rust to Python in process. Importing a module does not connect it to
another process's draft. The [earlier runtime comparison](runtime.md#cost-of-asking)
used `ctypes`, with no editor or PyO3 benchmark. A batch of 48 warm
angle queries took 0.21 ms by either route. Six warm 1080p pictures
took 26.8 ms through a worker and 13.4 ms in process. A reason to move
one operation needs evidence from that operation. See the
[language boundary precedents](../research/video-editor/scripted-graphics-precedents.md#python-and-native-code)
and [SDK review questions](design.md#six-decisions-for-every-proposal).
