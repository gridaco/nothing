# Set up MP4 export in an N4 host

N4 exports H.264 video and AAC audio in an MP4 file. An application embedding the
npm runtime supplies the absolute path to an FFmpeg executable with `libx264`
and `aac` encoders. Use matching versions of `@nothing-sdk/n4` and
`@nothing-sdk/n4-editor` that support `ffmpegPath`.

## Install FFmpeg

Use the installation method your application or system supports. These commands
install FFmpeg and print its executable path.

**macOS arm64**

```sh
brew install ffmpeg
command -v ffmpeg
```

**Linux x64 GNU** (Ubuntu example)

```sh
sudo apt install ffmpeg
command -v ffmpeg
```

**Windows x64** (PowerShell with WinGet)

```powershell
winget install --exact --id Gyan.FFmpeg
```

Open a new PowerShell window after installation, then run:

```powershell
(Get-Command ffmpeg -CommandType Application).Source
```

To check another build, run its executable with `-hide_banner -encoders` and
look for the exact encoder names `libx264` and `aac`. Some builds can decode
H.264 and AAC and offer a different set of encoders. Choose a build with both
required encoders. [FFmpeg downloads](https://ffmpeg.org/download.html)

## Configure the host

Save the executable path in the host application's settings. Pass it from the
Electron main process when binding a project. A setup button in the host can
install FFmpeg through the host's chosen provider, locate the executable and
save the same setting. A headless host passes `ffmpegPath` in the options to
`NativeSession.open`.

```ts
import { resolveRuntime } from '@nothing-sdk/n4';
import { bindViewer } from '@nothing-sdk/n4-editor/electron-main';

const { executable } = resolveRuntime();
const viewer = bindViewer(window.webContents, {
  executable,
  project,
  rendererURL,
  editor: true,
  ffmpegPath,
  chooseExportDestination,
});
```

Omit `ffmpegPath` to use the runtime for editing and playback while the host
sets up export. Reopen the viewer binding after changing the path. A failed
export with the `export_ffmpeg_unavailable` diagnostic can prompt the host to
open its setup flow. After configuration, export a short film with audio and
play the resulting MP4 to check the picture and sound.

The native package's `mpeg4Export` flag describes export with its bundled
tools. With `ffmpegPath` configured, the host can offer MP4 export even when
that flag is `false`.

## Try the N4 Electron harness

Set `N4_EXPORT_FFMPEG` to the absolute path before launching the
[Electron harness](../hosts/electron/README.md#run-the-harness). On macOS or
Linux, run this from `n4/`:

```sh
N4_EXPORT_FFMPEG="$(command -v ffmpeg)" just editor examples/route-card
```

In PowerShell, set `$env:N4_EXPORT_FFMPEG` to the path printed by `Get-Command`
before starting the harness. In the viewer, choose **Export**, select a
destination, and follow the export progress. If you confirm replacement, the
host replaces the existing MP4 after export succeeds. Cancelling preserves it.
