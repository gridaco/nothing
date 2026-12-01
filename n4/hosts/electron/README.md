# N4 Electron host

The desktop demo assembles the [editor kit](../../web/editor-kit/README.md) and owns the application windows, dialogs and shortcuts. The Rust [sidecar](../sidecar/) supplies frames, sound, selection, HUD geometry and edit commands.

## Run the harness

Install the [native prerequisites](../../engine/README.md#build-and-run) and Node 24. From the repository root, install the workspace's pinned pnpm and launch the viewer.

```sh
npm install --global "$(node -p 'require("./package.json").packageManager')"
pnpm --version
just editor examples/signal-atlas --frame=42
```

Run `just editor` without a path to see the welcome screen. Choose **Open Project**, **New Project**, or a recent film. New projects start at frame 0. You can also pass a path directly. If the path is an empty folder, confirm **Create Project** to initialize it.

The starter includes [alpha notes](../../templates/blank/alpha.txt) for checking films after a rebuild and migrating them case by case.

If the version check fails with `ENOEXEC` while switching pnpm versions on macOS, check `command -v pnpm`. Put the directory containing the pinned npm installation ahead of any older pnpm on `PATH`, then verify the version again before running `just editor`.

| Task | Controls |
| --- | --- |
| Review a cut | Drag the ruler or playhead to scrub. Hover across the paused timeline to skim. Space plays from the skimmed or parked frame. Double-click a placement to enter its timeline and press Escape to return. |
| Inspect the picture | Choose Fit or 100% from the zoom menu. Pinch or use Command/Control-wheel to zoom around the pointer. Wheel or middle-drag to pan. Shift+1 or Shift+Z fits the pane and Shift+0 shows one screen pixel per picture pixel. |
| Browse media | Skim a browser entry to preview its source. Drop an entry on the timeline to place a clip, or drop a movie or image on the picture to position a layer. Dropping an external file also copies it into the project's `assets` folder. |
| Export | Click **Export**, choose a new filename, and follow progress or cancel in the export window. The sidecar exports the accepted revision to H.264/AAC MP4. |

## Try the editor

The harness saves edits as you make them. Open a scratch copy to try the controls.

```sh
trial=$(mktemp -d)
cp -R examples/signal-atlas "$trial/film"
just editor "$trial/film" --frame=42
```

Click the orange status light at the upper left. Its outline and the Video 2 selection identify the same placement. Toggle Video 2, then try **Undo** and **Redo**. The save indicator reports the write result and lets you retry a failed write. The bottom status bar clears short-lived messages after six seconds, then shows any unresolved save failure or file conflict again.

| Edit | Gesture |
| --- | --- |
| Select layers | Click artwork to select its layer or group. Double-click to step into a group. Command/Control-click goes straight to the layer. Shift-click adds or removes a layer from the selection. |
| Select an area | Drag from empty space or Command/Control-drag across artwork. The selection follows the rectangle as you drag. Shift adds layers to the starting selection. Escape restores it. |
| Transform a selection | Drag the selection to move, a handle to scale, or just outside a corner to rotate. Eligible layers in a multi-selection share one transform box. At low zoom, small layers stay movable when their handles hide. Alignment guides show when movement or scaling snaps. Shift constrains the gesture and Option/Alt scales around the center. Escape cancels a drag and Undo restores a completed drag in one step. |
| Position layers precisely | Click the picture or Tab to the preview to focus it. Use an arrow key to nudge one picture pixel, or Shift plus an arrow to nudge ten. Tab shows the keyboard focus ring. Hold Option/Alt over another layer or the frame to measure spacing. |
| Change a value | Use the inspector to type text, set a fill, choose a blend or drag a numeric field. The key button adds or removes a position or rotation key at the playhead. Choose easing between keys, then drag a timeline key to retime it. |
| Edit text in the picture | Double-click a plain text layer, or focus the picture and press Enter with the layer selected. The inspector hides Copy while the canvas can edit it at the playhead. Entry selects all text. Repeated clicks cycle through the caret, word, visual line and all text. Drag to select a range. Enter starts a new line. Escape, Command/Control-Enter and clicking away commit one edit. The active input method handles its candidate keys while composing. |
| Move or trim a clip | Drag an overlay or sound along its lane. Drag a Video 1 shot to reorder it. Drag a shared cut to roll it. A shot edge ripples by default. Option/Alt trims it in place. |
| Mark a cue or a range | Click **+ Marker** or press M to mark the playhead. If the playhead is over the selected clip, the marker goes on that clip. Otherwise it goes on the ruler. Double-click to add a note or edit its timing. Drag to move it, Option/Alt-drag a point to give it a range, or drag the range's right edge to resize it. Click to jump to a marker. Double-click a projected cue to open its timeline. |
| Insert or remove | A media drop on Video 1 inserts at the nearest cut. Option overwrites. Delete closes up a selected shot and Shift-Delete leaves a gap. Start with `--editing=tracks` to default to overwrite, in-place trim and gap deletion. |

A nested edit updates every use of that composition. Drag editing inside a trimmed use requires the full composition timeline. The [editor contract](../../spec/editor-session.md) defines what each edit writes and what Undo restores.

## Live project reload

In the scratch film, change the background in `survey.xml` from `#eeebde` to `#dedccd` in another editor and save. Both survey placements update at the parked frame. A whitespace-only save preserves the thumbnails. A malformed edit reports a diagnostic and the previous accepted revision stays available.

Run `just watch-project /path/to/film 42` in another terminal for the same events as JSON. Use **Reload** to retry a candidate. [Host protocol](../../spec/host-protocol.md#live-project-reload)

## Try the Assistant

With a film open, click the agent icon in the toolbar. The icon starts on **Codex** and follows your last agent choice. The Assistant stays above the viewer while the editor and inspector are available. Closing the Assistant window hides it. Click the toolbar icon to return.

Use **Back** to see the project's chats and **New chat** to start another one. Archive a chat to set it aside, or restore it from the archived list. **Delete** asks the agent to delete the session and removes the chat from the project list after confirmation.

N4 saves each chat's adapter, ACP session ID, draft, and list metadata in local app data. It loads the transcript from the agent when you reopen a saved chat. If the agent confirms the session is gone, the list marks it unavailable.

Choose **Codex** or **Claude Code** in the composer before sending the first message. Install and sign in to your chosen CLI locally. Before connecting to an agent, N4 checks `PATH` and common macOS install locations when the Assistant opens, and disables unavailable agents in the picker.

| Agent | CLI sign-in | CLI path override |
| --- | --- | --- |
| Codex | `codex login` | `CODEX_PATH` |
| Claude Code | `claude auth login` | `CLAUDE_CODE_EXECUTABLE` |

N4 ships both ACP adapters and runs them with Electron's embedded Node. The adapter uses your installed CLI and its sign-in. The app uses the film directory as the ACP working directory.

New chats prefer **Auto review** for Codex and **Auto** for Claude Code. If Claude Code does not offer Auto, N4 selects **Accept edits** when available. The agent's permission rules still apply, and any approval requests it sends to N4 appear in the chat.

Open **Models** in the composer before or between prompts. The picker shows the active model and choices reported by the agent. A new chat starts with the agent's default. Expand a tool group in the transcript to see the individual calls, or open **Thinking** to see the reasoning streamed by the agent.

Drop files or folders anywhere in the Assistant window to add them to the current draft. A drop on the chat list opens the most recently viewed available chat, or starts a new one. You can remove references before sending. N4 sends local paths as ACP resource links, so the agent can open them under its usual permissions.

While the agent is replying, the composer shows **Stop** until you type a message or attach a file. Press `Enter` or click the send arrow to queue the draft. Queued messages go in order after the current turn. Use **Steer** on a queued message to send it into the active turn when the adapter supports steering. If the turn ends first, the message keeps its place in the queue.

**Stop** cancels the current turn and pauses pending messages. Use **Resume** to continue or remove individual messages from the queue. Each chat keeps its own queue when you switch chats or hide Assistant. Closing the project or quitting the app clears pending messages.

### Comment from the editor

Right-click a preview layer or point, timeline clip, or media item and choose **Comment to Assistant**. Press `Enter` to send the note and its context attachment to the project's most recently viewed active chat. The comment queues when that chat is busy, including while the chat list is visible or the Assistant window is hidden. Use `Shift+Enter` for a new line. Press `C` to switch to the comment cursor, then click a target or drag a rectangle in the preview. Press `V` or `Esc` to return to the normal cursor.

The comment composer shares a host overlay with the point marker or dashed region. Preview marks follow pan and zoom on the captured frame and clear when the comment is sent or dismissed. Preview comments may include a small frame image or region crop when the agent supports images. The clip and media attachments tell the agent where to look. For more detail the agent can run the N4 CLI, which `just editor` builds and supplies through `N4_BIN`.

## Develop the host

From the repository root, `just host-build` builds the native sidecar and bundles main, preload and renderer. For UI edits, run `pnpm run watch` and, in another terminal, `pnpm start examples/signal-atlas`. Reload the window after renderer changes and relaunch Electron after main or preload changes.

The viewer and Export windows share the [Mira theme](src/renderer/mira.css) from shadcn preset `b1D0dv73`. Use its `ui-button` and `ui-native-select` classes with native HTML controls. The Electron build bundles Inter Variable and its license with the window assets. The editor kit receives its palette through the host stylesheet.

The build copies the pinned Codex ACP entry point and bundles the pinned Claude ACP entry point into `dist/assistant-adapters` with their notices. The macOS packager includes this directory. For adapter development, `N4_CODEX_ACP` and `N4_CLAUDE_ACP` accept an absolute path to an alternate executable.

## What to run when changing the host

`just host-test` runs TypeScript checks, Node interaction tests, sidecar-to-CLI pixel comparisons, edit commands and live reload. Use `just test-invalidation` for shared graphics, audio and camera damage. With the OpenUSD SDK installed, `N4_TEST_OPENUSD=1 just host-test` also checks Field Unit.

For window behavior, run `just host-build` first. From the repository root, run the matching script with Electron, for example `pnpm exec electron hosts/electron/test/electron-media.cjs`.

| Area | Electron checks |
| --- | --- |
| Project startup | [Create and reopen](test/electron-project-init.cjs) covers welcome-screen actions, recent projects across launches, and direct-path startup. |
| Focus, selection, timeline gestures | [Inspector](test/electron-inspector.cjs), [editor input](test/electron-editor.cjs), [clip moves and trims](test/electron-slide.cjs), [delete](test/electron-remove.cjs), [timeline markers](test/electron-markers.cjs) |
| Picture and properties | [Transform handles](test/electron-transform.cjs), [HUD continuity](test/electron-hud-continuity.cjs), [property fields](test/electron-properties.cjs), [keyframes](test/electron-keys.cjs), [canvas text and CJK composition](test/electron-text-edit.cjs) |
| Media, save and window integration | [Media pane](test/electron-media.cjs), [external edits and autosave](test/electron-autosave.cjs), [export dialog](test/electron-export.cjs), [system appearance](test/electron-theme.cjs) |
| Assistant | [Chat and ACP smoke test](test/electron-assistant.cjs) uses local test adapters for chat management, transcript replay, file and folder drops, queueing, steering, and editor comment routing. |
| Embedding and performance | `node web/editor-kit/test/parent-consumer.mjs` checks mounting and disposal. The [performance guide](../../docs/performance.md) covers paired SDL and Electron scrub trials. |

The transform check inspects the picture canvas while a handle is held, holds back a commit reply, and delivers a late preview after Escape.

Run `just fixtures-ready` to generate the CJK test font before running the canvas text check. The test drives Chromium composition and checks the picture, HUD, history and saved copy. For macOS IME placement, also try a Korean or Japanese input source on a text layer whose project font covers the script. Start composing over a selection, move between candidates, and accept or cancel the composition. The candidate window should stay near the caret as the view pans or zooms.

To check runtime packaging on macOS, create a fresh bundle and open the example through its packaged native tools.

```sh
bundle="$(mktemp -d)/N4 Viewer.app"
pnpm run package "$bundle"
node hosts/electron/test/packaged.mjs "$bundle" examples/signal-atlas 42
```
