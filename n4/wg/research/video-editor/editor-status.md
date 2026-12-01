# Where the editor stands

Historical handoff from November 30, 2026, at commit `b597692` on the `spikes` branch. For current behavior and verification, use the [editor contract](../../../spec/editor-session.md) and [regression guide](../../../docs/tests.md). The [editor backlog](../../todos/editor.md) tracks the remaining work, open decisions, and harness follow-ups.

## Pick it up

See the [Electron guide](../../../hosts/electron/README.md) for current build and window test commands. The [authoring model proposal](../../rfcs/0012-authoring-model.md) gives the context for the first slices.

How the owner has asked for this to be built:

- Mirror the editors that came before: Final Cut Pro, Premiere and Resolve for editing, and Figma for the canvas. Weigh them alike. Name the one a choice follows.
- Keep the editor core apart from the host. The core decides what an action means. The host draws it and reports input.
- A gesture is drawn by the host at once, and never waits for the engine.
- Build what has no trade-off. Record a question of policy as an open decision, and do not settle it by building.
- Each milestone from E3 on is a thin slice on today's format. The seam is built whole and the breadth is kept narrow, because the format is about to change.
- Commit and push only when asked.

## What is built

| | State | Commit |
| --- | --- | --- |
| [E1](../../todos/editor.md#e1--move-turn-and-scale-a-layer-in-the-picture--built) · Move, turn and scale a layer | Built | `d07bc67` |
| [E2](../../todos/editor.md#e2--bring-media-in-by-browsing-and-dropping--built) · Bring media in | Built | `38e0363` |
| [E3](../../todos/editor.md#e3--see-and-change-any-value-of-a-layer--a-first-slice-is-built) · See and change a value | First slice: nine values | `ccc0893` |
| [E4](../../todos/editor.md#e4--animate-a-value-and-shape-its-easing--a-first-slice-is-built) · Animate a value | First slice: position and rotation | `6b3cc8d` |
| [E5](../../todos/editor.md#e5--delete-duplicate-copy-and-add--delete-is-built) · Delete, duplicate, copy and add | Delete only | `38e0363` |
| [E8](../../todos/editor.md#e8--work-beside-an-agent-without-losing-work--a-first-slice-is-built) · Work beside an agent | First slice: write as it goes | `b597692` |
| [E6](../../todos/editor.md#e6--give-a-clip-its-own-look-and-level), [E7](../../todos/editor.md#e7--use-a-composition-like-any-clip-and-open-it), [E9](../../todos/editor.md#e9--edit-a-long-film) | Not started | |

The window's light and dark schemes and the wave drawn in decibels came from another session and are in `6b3cc8d`.

## Decisions made during the first slices

Choices that were made while building, each after the editors named, which the owner has not yet confirmed. Each list is under "Decided while building" in its milestone.

- **E2:** a drop on the picture adds a clip and never a layer to the artwork under the pointer. A drag onto V1 goes in at the nearest cut. An import copies into `assets/`. A still lasts five seconds.
- **E3:** a number is dragged on itself and clicked to type. The inspector is at the right of the viewer. Setting a value writes it, also where it equals the default.
- **E4:** one button adds a key at the playhead and takes away the one under it, and Option-click takes every key away. A new key takes the easing of the key before it. A key moved onto another replaces it. The three eases are the curves CSS gives those names.
- **E8:** a write happens at once. An undo makes the earlier value again, whoever wrote the one it replaces. A session that keeps a draft is behind `--manual-save`.
- **The look, from the other session:** the two schemes are written in CSS, and shadcn/ui was not taken up, because it needs React and the kit is plain TypeScript that draws to a canvas.

## Not run and not measured

- The Python SDK tests have not been run since E2. Nothing in E3, E4 or E8 changed the format or the SDK.
- `electron-scrub.cjs` has not been run. It needs a recorded SDL report.
- No step of E3, E4 or E8 has been timed. Each edit still rereads the whole film, and each finished edit now also writes a file. This joins E9.
- A handle gesture across a change from outside is tested headless and not in Electron. A drag on the timeline across one is not tested at all.
