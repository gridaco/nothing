import { BrowserWindow, dialog } from 'electron';
import { refusedShaders } from '@nothing/host-kit/client';
import type { bindViewer, ExportDestination } from '@nothing/host-kit/electron-main';
import type { ExportStatus } from '@nothing/host-kit/types';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as wait } from 'node:timers/promises';
import { shaderRefusal } from '../lib/shader-words.ts';
import { followAppearance, windowBackground } from './appearance.ts';

/** The same job, which names the menu if a shader may not run. */
function withRefusal(job: ExportStatus): ExportStatus {
  if (job.state !== 'failed') return job;
  const refused = refusedShaders(job.diagnostics?.map(({ diagnostic }) => diagnostic));
  // The menu belongs to the project's own window.
  return refused.length ? { ...job, error: shaderRefusal(refused, 'close this window and choose') } : job;
}

export class ExportWindow {
  private child?: BrowserWindow;
  private closing = false;

  async open(parent: BrowserWindow, viewer: ReturnType<typeof bindViewer>) {
    if (this.child && !this.child.isDestroyed()) {
      this.child.focus();
      return;
    }
    const window = new BrowserWindow({
      parent, modal: true, show: false, title: 'Export Video',
      width: 480, height: 330, useContentSize: true,
      resizable: false, minimizable: false, maximizable: false,
      backgroundColor: windowBackground(),
      webPreferences: {
        preload: join(__dirname, 'export-preload.cjs'),
        contextIsolation: true,
        sandbox: true,
        nodeIntegration: false,
      },
    });
    this.child = window;
    followAppearance(window);
    this.closing = false;
    const url = pathToFileURL(join(__dirname, 'export.html')).href;
    const contents = window.webContents;
    let startedExport = false;
    let canAddToMedia = false;
    contents.setWindowOpenHandler(() => ({ action: 'deny' }));
    contents.on('will-navigate', (event, destination) => {
      if (destination !== url) event.preventDefault();
    });
    function handle(
      channel: string,
      action: (...args: unknown[]) => unknown,
    ) {
      contents.ipc.handle('nothing.export.' + channel, (event, ...args: unknown[]) => {
        if (!event.senderFrame || event.senderFrame !== contents.mainFrame ||
            event.senderFrame.url !== url || (channel !== 'start' && args.length !== 0)) {
          throw new Error('Invalid export window request');
        }
        return action(...args);
      });
    }
    handle('inspect', async () => {
      const project = await viewer.inspectForExport();
      const { revision, size, snapshot } = project;
      canAddToMedia = project.editable === true;
      return { revision, size, name: snapshot.name, duration: snapshot.duration, fps: snapshot.fps, canAddToMedia };
    });
    handle('start', async (...args) => {
      const [revision, renderPolicy] = args;
      if (args.length !== 2 || typeof revision !== 'number' || !Number.isSafeInteger(revision) || revision < 0 ||
          (renderPolicy !== 'bestEffort' && renderPolicy !== 'strict')) {
        throw new Error('Invalid export window request');
      }
      if (this.closing) throw new Error('Export window is closing');
      startedExport = false;
      const job = await viewer.startExport(revision, renderPolicy);
      startedExport = job !== null;
      return job && withRefusal(job);
    });
    handle('status', () => withRefusal(viewer.exportStatus()));
    handle('cancel', () => viewer.cancelExport());
    handle('addToMedia', () => {
      const job = viewer.exportStatus();
      if (!canAddToMedia || !startedExport || job.state !== 'completed' || this.closing || parent.isDestroyed()) {
        throw new Error('There is no completed export to add to Media.');
      }
      startedExport = false;
      parent.webContents.send('nothing.viewer.addExportToMedia', job.path);
    });
    handle('close', () => { setImmediate(() => { if (!window.isDestroyed()) window.close(); }); });
    let readyToClose = false;
    window.on('close', event => {
      if (readyToClose) return;
      event.preventDefault();
      if (this.closing) return;
      this.closing = true;
      void (async () => {
        const status = await viewer.cancelExport();
        if (status.state === 'running' || status.state === 'cancelling') {
          while (['running', 'cancelling'].includes(viewer.exportStatus().state)) await wait(50);
        }
      })().catch(console.error).finally(() => {
        readyToClose = true;
        if (!window.isDestroyed()) window.close();
      });
    });
    window.once('closed', () => {
      if (this.child === window) this.child = undefined;
    });
    window.once('ready-to-show', () => window.show());
    try {
      await window.loadURL(url);
    } catch (error) {
      if (window.isDestroyed()) return;
      window.destroy();
      throw error;
    }
  }

  async chooseDestination(suggestedName: string): Promise<ExportDestination | null> {
    const owner = this.child;
    if (!owner || owner.isDestroyed() || this.closing) return null;
    const result = await dialog.showSaveDialog(owner, {
      title: 'Export video',
      defaultPath: suggestedName,
      buttonLabel: 'Export',
      filters: [{ name: 'MP4 video', extensions: ['mp4'] }],
      properties: ['createDirectory', 'showOverwriteConfirmation'],
    });
    if (result.canceled || !result.filePath || owner !== this.child || this.closing) return null;
    return { path: result.filePath, replaceExisting: true };
  }

  dispose() {
    this.child?.destroy();
  }
}
