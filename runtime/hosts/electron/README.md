# Nothing Electron host

The desktop demo assembles the [editor kit](../../web/editor-kit/README.md) and owns the application windows, dialogs, shortcuts, timeline track list, and transport controls. The track list reads the same row layout and scroll position as the SDK plot. The Rust [sidecar](../sidecar/) supplies frames, sound, selection, HUD geometry and edit commands.

## Run the harness

Install the [native prerequisites](../../engine/README.md#build-and-run) and Node 24. From `runtime/`, install the workspace's pinned pnpm and launch the viewer.

```sh
npm install --global "$(node -p 'require("./package.json").packageManager')"
pnpm --version
just editor examples/route-card --frame=24
```

Run `just editor` without a path to see the welcome screen. Choose **Open Project**, **New Project**, or a recent film. Open a timeline folder or a standalone `.nothing` scene. New projects start at frame 0. You can also pass a path directly. If the path is an empty folder, confirm **Create Project** to initialize it.

`just editor` builds and uses a release sidecar by default. To use a debug build for engine development, pass its executable path through `NOTHING_HOST_BIN`.

```sh
host_bin=$(just host-bin debug) &&
  NOTHING_HOST_BIN="$host_bin" just editor examples/route-card --frame=24
```

`just host-bin` defaults to `debug` and prints the absolute `nothing-host` path from Cargo. It also builds the matching `nothing` CLI alongside the sidecar. With `NOTHING_HOST_BIN` set, `just editor` still builds the Electron assets and uses the supplied sidecar. Reuse the same path in another viewer to compare both on the same executable.

Set `NOTHING_HOST_BIN` to override the worker. Project commands and assistant sessions use `NOTHING_BIN` when set, or the `nothing` CLI beside the worker.

The starter opens at the first frame of a short editable film. Its cover for Recent Projects samples the base scene. [Starter film](../../templates/blank/README.md) · [Build handoff notes](../../templates/blank/alpha.txt)

If the version check fails with `ENOEXEC` while switching pnpm versions on macOS, check `command -v pnpm`. Put the directory containing the pinned npm installation ahead of any older pnpm on `PATH`, then verify the version again before running `just editor`.

| Task | Controls |
| --- | --- |
| Review a cut | Drag the ruler or playhead to scrub. Hover across the paused timeline to skim. Pinch over the timeline to zoom. Space plays from the skimmed or parked frame. Enter a time in the timer to jump to it, or open Timeline properties to use frames, view the active duration, or find a marker. Double-click a composition to open its preview tab. Switch tabs to change the editing scope, or press Escape to return to the parent timeline. |
| Repeat the film | Open **Timeline properties** beside the timecode and enable **Loop Playback**. Turn it off during playback to stop at the end of the current pass. |
| Hear the cut while skimming | Move over the paused timeline to hear short excerpts of the timeline mix. Move away to stop the sound. |
| Inspect the picture | Choose Fit or 100% from the Inspector zoom menu. Pinch or use Command/Control-wheel to zoom around the pointer. Wheel or middle-drag to pan. Shift+1 or Shift+Z fits the pane and Shift+0 shows one screen pixel per picture pixel. |
| Browse media | Skim a browser entry to preview its source. Drop an entry on the timeline to place it. |
| Check the mix | The stereo master meter beside the timeline shows left and right sample peaks in dBFS during playback and timeline skimming. It measures before monitor attenuation and holds each peak for one second. |
| Export | Click **Export**, choose a folder and filename, and follow progress or cancel in the export window. The sidecar exports the accepted revision to H.264/AAC MP4. Confirm **Replace** to replace an existing MP4 after the new export succeeds. To reuse the saved video, choose **Add to Media**, then drag it from Media onto the timeline. |

An export outside the project is copied into `assets/` when you choose
**Add to Media**. A file already in a folder the Media pane can see is
available at its saved path. [Export paths and optional ignore rules](../../format/spec/project-format.md#exports-and-reuse)

## Import a profile

The desktop harness stores its own data in the `Nothing` directory under
Electron's application data folder. To carry state forward, quit both
versions and select your own trusted earlier profile before the first
launch. On macOS look under `~/Library/Application Support`. The
[archived main process](../../../archive/cutover.md) records the exact
previous directory name. From `runtime/` run

```sh
node hosts/electron/import-profile.mjs "/absolute/path/to/previous/profile"
```

The [importer](import-profile.mjs) creates a sibling `Nothing` directory.
It never merges into an existing profile. Keep both directories if you
already used the new editor, and move the new directory to a backup
location before choosing to import. The previous profile stays untouched.

The transfer includes recent project paths, shader decisions for those
project locations, the Assistant agent, chat IDs, drafts, attachment paths
and local storage for the timeline height. Import only your own profile
because it can authorize shaders. Project files, agent login and remote
transcripts stay where they are. Open the same project and check its
draft and shader preference. Reopen the editor to verify the timeline size.
A new preference wins over an imported one. Ambiguous older sizes are ignored.

## Recent project covers

Recent Projects uses the optional Nothing cover convention. The welcome window
renders frame zero when a recent card comes into view. An animated cover
loops silently under the pointer at up to 12 pictures per second. A cover
no longer than one preview interval steps through its frames so a short loop
can be seen. Move away to see frame zero again. With reduced motion enabled,
the cover stays on frame zero.
A card without a usable first frame shows the project icon, and so does a
cover whose [shaders may not run](#projects-with-shaders). If a later
frame fails, the card returns to its first frame. Reopen the welcome window
to pick up changes to the cover.
[Project cover convention](../../format/spec/project-format.md#optional-project-cover)

To try it, open `examples/route-card` and `examples/hinge-study` once each,
then start `just editor` without a path.

## Try the editor

The harness saves edits as you make them. Open a scratch copy to try the controls.

```sh
trial=$(mktemp -d)
cp -R examples/route-card "$trial/film"
just editor "$trial/film" --frame=24
```

Click inside the rounded map plate near its upper-left edge. Its outline identifies the selected artwork. Change its width in the inspector, then try **Edit → Undo** and **Edit → Redo**. Notifications report save failures and file conflicts. Use **File → Save** to retry a failed save.

| Edit | Gesture |
| --- | --- |
| Skim the timeline | Hover over the timeline to preview. Hold Command on macOS or Ctrl on Windows and Linux to temporarily invert hover snapping. |
| Select artwork | Click a shape in the picture to inspect the authored scene element. |
| Change a value | Use the inspector for supported geometry and opacity fields. Edit other paint, animation and text properties in the `.nothing` source. |
| Move or trim a clip | Drag an overlay along its lane or onto another overlay lane. Drag audio between audio lanes. An occupied destination shows a blocked cursor. Drag a Video 1 shot to reorder it, keeping existing gaps in sequence. Drag a shared cut to roll it. A shot edge ripples by default. Option/Alt trims it in place. |
| Mark a cue or a range | Press M to add a marker and park the playhead at the skimmed frame. With no active skim, M and **Add Marker** use the parked frame. The selected clip takes priority if it covers that frame. Otherwise the topmost enabled clip at the frame gets the marker, regardless of the pointer row. A gap across all eligible tracks gets a ruler marker. The skimmer and clip edits snap to visible marker points and range edges. Double-click to add a note or edit its timing. Drag to move it, Option/Alt-drag a point to give it a range, or drag the range's right edge to resize it. Click to jump to a marker. Double-click a projected cue to open its timeline. |
| Insert or remove | A media drop on Video 1 inserts at the nearest cut. Option overwrites. Delete closes up a selected shot and Shift-Delete leaves a gap. Start with `--editing=tracks` to default to overwrite, in-place trim and gap deletion. |

Editing a shared scene updates both uses of the route. Trimming one placement edits only that timeline row. [Editor contract](../../spec/editor-session.md) · [NCF editor gaps](../../wg/todos/ncf.md)

## Live project reload

In the scratch film, change the arrow's upper paint in `route.nothing` from `#F9DE6680` to `#F5B8FF80` in another editor and save. Compare the first and second uses at frames 24 and 76. A malformed edit reports a diagnostic and the previous accepted revision stays available.

Run `just watch-project /path/to/film 24` in another terminal for the same events as JSON. Use **File → Reload Project from Disk** to retry a candidate. [Host protocol](../../spec/host-protocol.md#live-project-reload)

When a requested font family is missing, click the missing-font count in the
toolbar to see its authored locations and the substitute used for each base text
or span. To restore the intended face, install it locally or repair the project’s
`ncf-fonts.json` if it uses pinned fonts. Reload the project to check again.
The count disappears once every family resolves.

## Projects with shaders

A [shader](../../../ncf/spec/filters.md#shaders) is a program that comes with a project, so the harness asks before it runs one. The question names the files and comes once for each project, while it opens. A film's answer counts for all scenes in its folder. A scene without a film has its own, because the files beside it can come from anybody. **Don't Run** opens the project all the same. Only the pictures that need a shader are missing, and a message names the menu that changes the answer. The same question comes when the first shader is linked while the project is open.

The answer is kept in the app's local data on this computer, never in the project. Change it with **File → Run This Project's Shaders**. Turning it on asks once more and takes effect in the open project. Turning it off opens the project again. Recent project covers never ask. They run shaders only for a project that already has a yes. The assistant's `nothing` commands need their own `--allow-shaders`.

Edit a shader file while the project is open, and the picture follows. A mistake shows a message with the file and the line, and the last good picture stays until the file is mended. [Consent in the host protocol](../../spec/host-protocol.md#shaders-need-consent)

## Try the Assistant

With a film open, click the agent icon in the toolbar. The icon starts on **Codex** and follows your last agent choice. The Assistant stays above the viewer while the editor and inspector are available. Closing the Assistant window hides it. Click the toolbar icon to return.

Use **Back** to see the project's chats and **New chat** to start another one. Archive a chat to set it aside, or restore it from the archived list. **Delete** asks the agent to delete the session and removes the chat from the project list after confirmation.

Nothing saves each chat's adapter, ACP session ID, draft, and list metadata in local app data. It loads the transcript from the agent when you reopen a saved chat. If the agent confirms the session is gone, the list marks it unavailable.

Choose **Codex** or **Claude Code** in the composer before sending the first message. Install and sign in to your chosen CLI locally. Before connecting to an agent, Nothing checks `PATH` and common macOS install locations when the Assistant opens, and disables unavailable agents in the picker.

| Agent | CLI sign-in | CLI path override |
| --- | --- | --- |
| Codex | `codex login` | `CODEX_PATH` |
| Claude Code | `claude auth login` | `CLAUDE_CODE_EXECUTABLE` |

Nothing ships both ACP adapters and runs them with Electron's embedded Node. The adapter uses your installed CLI and its sign-in. The app uses the film directory as the ACP working directory.

New chats prefer **Auto review** for Codex and **Auto** for Claude Code. If Claude Code does not offer Auto, Nothing selects **Accept edits** when available. The agent's permission rules still apply, and any approval requests it sends to Nothing appear in the chat.

Open **Models** in the composer before or between prompts. The picker shows the active model and choices reported by the agent. A new chat starts with the agent's default. Expand a tool group in the transcript to see the individual calls, or open **Thinking** to see the reasoning streamed by the agent.

Drop files or folders anywhere in the Assistant window to add them to the current draft. A drop on the chat list opens the most recently viewed available chat, or starts a new one. You can remove references before sending. Nothing sends local paths as ACP resource links, so the agent can open them under its usual permissions.

While the agent is replying, the composer shows **Stop** until you type a message or attach a file. Press `Enter` or click the send arrow to queue the draft. Queued messages go in order after the current turn. Use **Steer** on a queued message to send it into the active turn when the adapter supports steering. If the turn ends first, the message keeps its place in the queue.

**Stop** cancels the current turn and pauses pending messages. Use **Resume** to continue or remove individual messages from the queue. Each chat keeps its own queue when you switch chats or hide Assistant. Closing the project or quitting the app clears pending messages.

### Comment from the editor

Right-click a preview layer or point, timeline clip, or media item and choose **Comment to Assistant**. Press `Enter` to send the note and its context attachment to the project's most recently viewed active chat. The comment queues when that chat is busy, including while the chat list is visible or the Assistant window is hidden. Use `Shift+Enter` for a new line. Press `C` to switch to the comment cursor, then click a target or drag a rectangle in the preview. Press `V` or `Esc` to return to the normal cursor.

The comment composer shares a host overlay with the point marker or dashed region. Preview marks follow pan and zoom on the captured frame and clear when the comment is sent or dismissed. Preview comments may include a small frame image or region crop when the agent supports images. The clip and media attachments tell the agent where to look. For more detail the agent can run the Nothing CLI, which `just editor` builds and supplies through `NOTHING_BIN`.

## Develop the host

From `runtime/`, `just host-build` builds the native sidecar and bundles main, preload and renderer. `just editor` watches the Electron and editor-kit source directories and reloads the open windows after a successful UI build. Reloading keeps the project open and resets transient UI state. Relaunch `just editor` to apply Electron main-process changes. `pnpm start` launches without automatic reload.

The Electron package uses [shadcn/ui](https://ui.shadcn.com/docs) with Base UI Mira Neutral. Its `components.json` points to the generated components and global stylesheet. From `runtime/`, add components with `pnpm --filter nothing-viewer-harness exec shadcn add <component>`. Keep app wiring outside `src/renderer/ui`.

The viewer and welcome stylesheets import `src/styles/globals.css`. Electron loads Inter Variable from its packaged font stylesheet and follows macOS or the system appearance by setting the generated theme's `dark` class. Static HTML controls use the shared Mira classes. The editor kit receives its palette through the host stylesheet.

Source-video posters and media-pane skims use a separate native worker on the film’s frame clock. Timeline pictures and edit commands use the editing session, so bringing a source decoder online leaves its command queue available.

The build copies the pinned Codex ACP entry point and bundles the pinned Claude ACP entry point into `dist/assistant-adapters` with their notices. The macOS packager includes this directory. For adapter development, `NOTHING_CODEX_ACP` and `NOTHING_CLAUDE_ACP` accept an absolute path to an alternate executable.

## What to run when changing the host

`just host-test` runs TypeScript checks, Node interaction tests, the [question about shaders](test/shader-consents.test.ts) and [what a refused one says](test/failure-message.test.ts), sidecar-to-CLI pixel comparisons, edit commands and live reload. Use `just test-invalidation` for placement and marker cache retention.

Run `just electron-editor-test` from a macOS desktop session to build the host and run the editing and HUD window checks. After a build, run an individual check with Electron, for example `pnpm exec electron hosts/electron/test/electron-ncf.cjs`.

| Area | Electron checks |
| --- | --- |
| Project startup | [Create and reopen](test/electron-project-init.cjs) covers welcome-screen actions, recent projects across launches, and direct-path startup. |
| Picture and timeline editing | [NCF editing](test/electron-ncf.cjs) drives selection, property editing, move, live resize, autosave, undo, and placement trimming. It holds a picture response to verify the HUD can repaint without it. |
| HUD continuity | [HUD continuity](test/electron-hud-continuity.cjs) delays native HUD responses during window resize, seek, and deselection. |
| Inspector keys | [NCF key controls](test/electron-keys.cjs) toggle a scalar track from the inspector, update the active key, and check the parked frame and saved source through undo. |
| Canvas text | [NCF text editing](test/electron-text-edit.cjs) edits wrapped copy through the keyboard and IME relay, checks that draft pictures and text chrome agree, and verifies exact save and undo bytes. |
| Interaction performance | [Signal Atlas replay](test/electron-transform-latency.cjs) measures pointer-to-picture and pointer-to-HUD latency during 60 Hz move or resize input. Run it using the build profile and fixture commands in the [performance guide](../../docs/performance.md#measure-a-transform). |

The [test inventory](../../engine/tests/README.md) lists the current suites.

To check runtime packaging on macOS, create a fresh bundle and open the example through its packaged native tools.
The bundle includes `nothing-host` and includes `nothing` when the CLI is available at packaging time. The app also honors `NOTHING_HOST_BIN` at launch.

```sh
bundle="$(mktemp -d)/Nothing.app"
pnpm run package "$bundle"
node hosts/electron/test/packaged.mjs "$bundle" examples/route-card 24
```
