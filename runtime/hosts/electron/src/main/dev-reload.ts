import { app, BrowserWindow } from 'electron';
import { execFile, type ChildProcess } from 'node:child_process';
import { watch } from 'node:fs';
import { join } from 'node:path';

export function watchEditorUI(workspace: string) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let build: ChildProcess | undefined;
  let pending = false;
  let stopped = false;

  function schedule() {
    pending = true;
    if (build) return;
    clearTimeout(timer);
    timer = setTimeout(rebuild, 120);
  }

  function rebuild() {
    pending = false;
    build = execFile('node', ['hosts/electron/build.mjs'], { cwd: workspace }, (error, stdout, stderr) => {
      build = undefined;
      if (stopped) return;
      if (error) console.error('Editor UI build failed:', stderr || stdout || error.message);
      if (pending) {
        schedule();
        return;
      }
      if (error) return;
      for (const window of BrowserWindow.getAllWindows()) window.webContents.reloadIgnoringCache();
    });
  }

  const watchers = ['hosts/electron/src', 'web/editor-kit/src'].map(path => {
    const watcher = watch(join(workspace, path), { recursive: true }, schedule);
    watcher.on('error', error => console.error(`Could not watch ${path}:`, error.message));
    return watcher;
  });
  app.once('will-quit', () => {
    stopped = true;
    clearTimeout(timer);
    for (const watcher of watchers) watcher.close();
    build?.kill();
  });
}
