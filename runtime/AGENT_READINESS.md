# Agent readiness

Use this record to check whether an agent can finish a film task through public entry points. The [agent guide](llms.txt) explains how to use the current tools.

| Workflow | Evidence |
| --- | --- |
| Start a film with local authoring guidance | `nothing init` creates the bundled [starter film](templates/blank/README.md) with editable artwork and animation, a cover, project instructions, and the [Nothing film skill](skills/nothing-film/SKILL.md). The [initializer tests](engine/tests/project_init.rs) verify the generated files through the CLI and host. |
| Copy a project and find the frames to review | The [editable example catalog](examples/README.md) provides source edits and review frames for attachments, paint stacks, and camera cuts. |
| Edit a gesture in a finished character film | The [character gallery](examples/gallery.md) lets an author retime Wren’s wave or reverse Arcade’s head turn. The [film check](tools/character-films.py) applies each edit to a copy. Run it with `--render` on Metal with FFmpeg to compare the cover, the changed frame and an unchanged frame. |
| Build a character and change one performance | The [Pip tutorial](docs/character-motion.md) includes the shared scene, a wrapper and a timeline. Run `python3 tools/check-character-guide.py` from `runtime/` after building the CLI. Add `--render` on Metal to compare six frame pairs, including the unchanged first copy and the independent blink. [Verifier](tools/check-character-guide.py) |
| Paint a shape and bend the same image | The [authoring guide](llms.txt#paint-a-shape-or-bend-an-image) distinguishes crop from texture coordinates. The [shared cases](../ncf/conformance/still-images/README.md) test all five families through both readers. [Run the checks](docs/tests.md#still-images) |
| Author and verify an optional project cover | Edit the generated `thumbnail.nothing` or add one beside an existing project entry point. Pass the cover path to `nothing check` and `nothing render`. `just host-test` checks cover discovery and renders frame zero with the main scene offline. `just electron-editor-test` checks the starter poster, hover playback, and frame-zero restoration. [Cover contract](format/spec/project-format.md#optional-project-cover) · [Headless cover test](web/editor-kit/test/scene-render-native.mjs) · [Electron cover test](hosts/electron/test/electron-home-previews.cjs) |
| Validate authored files before rendering | The CLI reports project errors. [Format tests](format/tests/) exercise authored input and [Python editor tests](../sdk/python/parity/test_authoring.py) exercise validated writes. |
| Inspect and revise a live edit | The [headless editor](spec/editor-session.md) exposes selection, geometry, history, and saving. [NCF tests](engine/tests/ncf_cutover.rs) drive the session. |
| Review exact frames and deliver a movie | The [engine guide](engine/README.md#build-and-run) shows frame rendering and MP4 export. [NCF tests](engine/tests/ncf_cutover.rs) compare live pictures with encoder inputs. |

Track proposed agent workflows in the [working-group backlog](wg/todos/README.md) and add evidence here once a public entry point supports them.
