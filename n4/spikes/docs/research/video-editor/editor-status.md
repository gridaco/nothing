# Where the editor stands

Recorded November 30, 2026, at commit `b597692` on the `spikes` branch. A session that picks this work up starts here. This page says what is built, what waits for the owner, and what was found and left. The plan itself, with every item, is in [the milestones](toolings.md#editing-milestones).

## Pick it up

- **Read first:** [the milestones](toolings.md#editing-milestones), [the editor session](../../../rfcs/0008-editor-session.md) and [the authoring model](../../../rfcs/0012-authoring-model.md).
- **Build:** `just host-build` builds the sidecar and the Electron harness. `just viewer spikes/examples/signal-atlas --frame=42` opens a film in it.
- **Test the engine:** from `spikes/engine`, with `LIBRARY_PATH="$(sdl2-config --prefix)/lib"` set as the justfile sets it, run `cargo test --locked --features host-audio,native-decode`. Without the path the link step fails on SDL2.
- **Test the host:** `just host-test`. Then from `spikes/host`, after `pnpm run build`, run each `pnpm exec electron test/electron-<name>.cjs`: autosave, keys, properties, transform, remove, media, editor, slide, inspector, export and theme.
- **Before a commit:** `cargo fmt --all --check` in `spikes/engine`, and `python3 scripts/check-assets.py` at the root. The link check fails on a new file until it is staged.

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
| [E1](toolings.md#e1--move-turn-and-scale-a-layer-in-the-picture--built) · Move, turn and scale a layer | Built | `d07bc67` |
| [E2](toolings.md#e2--bring-media-in-by-browsing-and-dropping--built) · Bring media in | Built | `38e0363` |
| [E3](toolings.md#e3--see-and-change-any-value-of-a-layer--a-first-slice-is-built) · See and change a value | First slice: nine values | `ccc0893` |
| [E4](toolings.md#e4--animate-a-value-and-shape-its-easing--a-first-slice-is-built) · Animate a value | First slice: position and rotation | `6b3cc8d` |
| [E5](toolings.md#e5--delete-duplicate-copy-and-add--delete-is-built) · Delete, duplicate, copy and add | Delete only | `38e0363` |
| [E8](toolings.md#e8--work-beside-an-agent-without-losing-work--a-first-slice-is-built) · Work beside an agent | First slice: write as it goes | `b597692` |
| [E6](toolings.md#e6--give-a-clip-its-own-look-and-level), [E7](toolings.md#e7--use-a-composition-like-any-clip-and-open-it), [E9](toolings.md#e9--edit-a-long-film) | Not started | |

The window's light and dark schemes and the wave drawn in decibels came from another session and are in `6b3cc8d`.

## What comes next

The owner has a proposal for the first change of format and has held it back until these slices were done. Reading it and reworking the editor with it is the next task. The owner brings the materials.

[The six steps](toolings.md#editing-milestones) say what remains after that. Step 2, the format change, is the large one: an id, a property under a row and an opacity each need a place in a file, so E5, E6 and E7 cannot be finished before it.

The format change also has to carry the public examples. There are seven under [spikes/examples](../../../examples/README.md): Signal Atlas, Field Unit and five short films added on November 30, 2026, each showing one idea. All are written in today's format. Convert every one with the format, render its poster frame again and compare it with the checked-in `poster.jpg`. `just examples-check` validates them all, and CI runs the same check.

What the slices already ask of the format:

- An id on a layer and a row. Today a layer is found by its place among its siblings, and after an outside edit by its kind and its name.
- An edit for everything that can be taken back. A value cleared to its default exists. A layer put back where one was removed does not.
- Rows changed by edits, as values are. The editor still writes the text of an index itself.
- Opacity as a value, alpha on every colour, a version in every file, one kind of key and one clock rule.

## Waiting for the owner's word

Questions that were asked and have no answer yet:

- [ ] **Does the proposal change the index and how files divide a film, or only how artwork is written?** If only artwork, E5 and E7 can be sliced before it.
- [ ] **The order of the slices that remain.** Proposed: the format proposal, then E5, E7 and E6.
- [ ] **How a value is put back to its default.** A double click, as in Resolve, or a menu. The edit exists and nothing in the inspector asks for it.
- [ ] **How long a write waits.** Built for now: at once.
- [ ] **What an undo does to a value an agent has changed since.** Built for now: it makes the earlier value again.
- [ ] **What stands in for "revert to saved",** now that nothing is saved by hand.
- [ ] **Whether an agent's change is one step a person can take back.**
- [ ] **Whether the editor ever deletes a file.** An undone drop leaves the artwork file it created.
- [ ] **What a person will expect that no milestone holds.** A transition, the speed of a clip, typing a text in the picture with its font and size, snapping, changing several things at once, editing a mask or an effect, and cut, copy and paste. [The list](toolings.md#editing-milestones)

Choices that were made while building, each after the editors named, which the owner has not yet confirmed. Each list is under "Decided while building" in its milestone.

- **E2:** a drop on the picture adds a clip and never a layer to the artwork under the pointer. A drag onto V1 goes in at the nearest cut. An import copies into `assets/`. A still lasts five seconds.
- **E3:** a number is dragged on itself and clicked to type. The inspector is at the right of the viewer. Setting a value writes it, also where it equals the default.
- **E4:** one button adds a key at the playhead and takes away the one under it, and Option-click takes every key away. A new key takes the easing of the key before it. A key moved onto another replaces it. The three eases are the curves CSS gives those names.
- **E8:** a write happens at once. An undo makes the earlier value again, whoever wrote the one it replaces. A session that keeps a draft is behind `--manual-save`.
- **The look, from the other session:** the two schemes are written in CSS, and shadcn/ui was not taken up, because it needs React and the kit is plain TypeScript that draws to a canvas.

Earlier open decisions about the preview, the outline, picking and tracks are under [the editor session tasks](toolings.md#editor-session-tasks).

## Left undone in each slice

Every item is under "Short of the plan" in its milestone. The ones a person meets first:

- **E3:** the outline and the picture do not lead while a number is dragged, which breaks the rule that a gesture is drawn at once. Several selected layers show no values. A clip shows no values. The inspector lists nine values of the many a layer has.
- **E4:** no graph to shape a curve. A scale takes no keys. A position keyed on each axis apart, or by `<motion>`, is read and left alone. A key is dragged at the film level and not inside an opened clip.
- **E5:** only delete is built. There is no duplicate, copy, paste, split, slip, or adding a title or a shape, so a film cannot be started from an empty folder.
- **E8:** history for rows, a removed layer and dropped media does not outlast a change from outside. A drag on the timeline that is in the hand then is dropped. A handle gesture ends, with its move kept. Nothing says which layer or value changed outside.

## Found along the way and not fixed

- [ ] **A thin layer cannot be held by its middle.** A press on a layer a few pixels tall holds a side and scales it. The 5 px rule of Signal Atlas shows it.
- [ ] **A transparent layer's thumbnail is solid black.** The overlay clip of Signal Atlas shows a black strip on the timeline, which stands out in the light scheme. Found by the other session.
- [ ] **A typed value was lost once in the Electron tests.** One run of the keys and inspector tests did not set a typed value, and the field had lost the keyboard. More than ten later runs passed. Another Electron window taking focus would cause it. Not confirmed.
- [ ] **The transform and keys Electron tests each failed once on a stale revision.** They passed on the next run. Found by the other session, which says it predates its change.
- [ ] **The tests print "stale revision" and "seek superseded" to the log while they pass.** A test asks the editor for its state while an edit is on its way, and asks again.
- [ ] **An edit that meets a file changed and not yet read in is refused.** The person makes it again. The window is a fraction of a second.
- [ ] **A notice has no look of its own.** The harness shows a dropped edit in the status line at a level its stylesheet does not style.
- [ ] **A host cannot ask the kit for a session that keeps a draft.** The sidecar takes `--manual-save` and the kit has no option for it.

## Not run and not measured

- The Python SDK tests have not been run since E2. Nothing in E3, E4 or E8 changed the format or the SDK.
- `electron-scrub.cjs` has not been run. It needs a recorded SDL report.
- No step of E3, E4 or E8 has been timed. Each edit still rereads the whole film, and each finished edit now also writes a file. This joins E9.
- A handle gesture across a change from outside is tested headless and not in Electron. A drag on the timeline across one is not tested at all.
