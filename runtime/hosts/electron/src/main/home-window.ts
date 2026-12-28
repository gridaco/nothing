import { renderFailureReply } from '@nothing/host-kit/client';
import { BrowserWindow, dialog, type IpcMainInvokeEvent } from 'electron';
import { randomUUID } from 'node:crypto';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { followAppearance, windowBackground } from './appearance.ts';
import { HomePreview } from './home-preview.ts';
import type { RecentProjects } from './recent-projects.ts';
import type { ShaderConsents } from './shader-consents.ts';

export type ProjectIntent = 'open' | 'create' | 'recent';

export async function openHome(
  executable: string,
  recent: RecentProjects,
  consents: ShaderConsents,
  openProject: (path: string, home: BrowserWindow, intent: ProjectIntent) => Promise<void>,
) {
  const home = new BrowserWindow({
    title: 'Nothing', width: 680, height: 500, minWidth: 380, minHeight: 340,
    show: false,
    backgroundColor: windowBackground(),
    webPreferences: {
      preload: join(__dirname, 'home-preload.cjs'),
      contextIsolation: true, sandbox: true, nodeIntegration: false,
    },
  });
  followAppearance(home);
  const url = pathToFileURL(join(__dirname, 'home.html')).href;
  const contents = home.webContents;
  let previews = new HomePreview(executable, consents);
  const recentIds = new Map<string, string>();
  home.once('closed', () => previews.close());
  contents.once('render-process-gone', () => previews.close());
  contents.setWindowOpenHandler(() => ({ action: 'deny' }));
  contents.session.setPermissionRequestHandler((_contents, _permission, answer) => answer(false));
  contents.on('will-navigate', (event, destination) => {
    if (destination !== url) event.preventDefault();
  });

  function checkOrigin(event: IpcMainInvokeEvent) {
    if (!event.senderFrame || event.senderFrame !== contents.mainFrame || event.senderFrame.url !== url) {
      throw new Error('Unknown editor home origin');
    }
  }

  let opening = false;
  async function choose(event: IpcMainInvokeEvent, action: () => Promise<void>) {
    checkOrigin(event);
    if (opening) return;
    opening = true;
    previews.close();
    try {
      await action();
    } finally {
      if (!home.isDestroyed()) previews = new HomePreview(executable, consents);
      opening = false;
    }
  }

  async function pick(intent: 'open' | 'create') {
    const create = intent === 'create';
    const selection = await dialog.showOpenDialog(home, {
      title: create ? 'Choose a Folder for the New Nothing Project' : 'Open a Nothing Project',
      buttonLabel: create ? 'Create Project' : 'Open Project',
      properties: create ? ['openDirectory', 'createDirectory'] : ['openDirectory', 'openFile'],
    });
    if (!selection.canceled && !home.isDestroyed()) await openProject(selection.filePaths[0], home, intent);
  }

  contents.ipc.handle('nothing.home.recent', async event => {
    checkOrigin(event);
    return (await recent.list(executable)).map(project => {
      let id = recentIds.get(project.path);
      if (!id) {
        id = randomUUID();
        recentIds.set(project.path, id);
      }
      return { ...project, id };
    });
  });
  function recentPath(id: unknown) {
    if (typeof id !== 'string') throw new Error('Invalid recent project ID');
    const project = recent.paths().find(path => recentIds.get(path) === id);
    if (!project) throw new Error('This project is no longer at its saved location.');
    return project;
  }

  contents.ipc.handle('nothing.home.open', event => choose(event, () => pick('open')));
  contents.ipc.handle('nothing.home.create', event => choose(event, () => pick('create')));
  contents.ipc.handle('nothing.home.openRecent', (event, id: unknown) => choose(event, async () => {
    await openProject(recentPath(id), home, 'recent');
  }));
  contents.ipc.handle('nothing.home.preview.open', (event, id: string) => {
    checkOrigin(event);
    return renderFailureReply(async () => {
      const path = recentPath(id);
      return opening ? 0 : previews.open(id, path);
    });
  });
  contents.ipc.handle('nothing.home.preview.frame', (event, id: unknown, tick: unknown) => {
    checkOrigin(event);
    if (typeof id !== 'string' || typeof tick !== 'number' || !Number.isSafeInteger(tick) ||
        tick < 0 || tick > 0xffffffff) throw new Error('Invalid cover frame request');
    if (opening) return null;
    return renderFailureReply(() => previews.frame(id, tick));
  });
  contents.ipc.handle('nothing.home.preview.cancel', (event, id: unknown) => {
    checkOrigin(event);
    if (typeof id !== 'string') throw new Error('Invalid cover cancellation');
    return previews.cancel(id);
  });

  await home.loadURL(url);
  if (!home.isDestroyed()) home.show();
}
