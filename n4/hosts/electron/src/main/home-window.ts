import { BrowserWindow, dialog, type IpcMainInvokeEvent } from 'electron';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { followAppearance, windowBackground } from './appearance.ts';
import type { RecentProjects } from './recent-projects.ts';

export type ProjectIntent = 'open' | 'create' | 'recent';

export async function openHome(
  recent: RecentProjects,
  openProject: (path: string, home: BrowserWindow, intent: ProjectIntent) => Promise<void>,
) {
  const home = new BrowserWindow({
    title: 'N4 Editor', width: 680, height: 500, minWidth: 380, minHeight: 340,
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
    try {
      await action();
    } finally {
      opening = false;
    }
  }

  async function pick(intent: 'open' | 'create') {
    const create = intent === 'create';
    const selection = await dialog.showOpenDialog(home, {
      title: create ? 'Choose a Folder for the New N4 Project' : 'Open an N4 Project',
      buttonLabel: create ? 'Create Project' : 'Open Project',
      properties: create ? ['openDirectory', 'createDirectory'] : ['openDirectory', 'openFile'],
    });
    if (!selection.canceled && !home.isDestroyed()) await openProject(selection.filePaths[0], home, intent);
  }

  contents.ipc.handle('n4.home.recent', event => {
    checkOrigin(event);
    return recent.list();
  });
  contents.ipc.handle('n4.home.open', event => choose(event, () => pick('open')));
  contents.ipc.handle('n4.home.create', event => choose(event, () => pick('create')));
  contents.ipc.handle('n4.home.openRecent', (event, path: unknown) => choose(event, async () => {
    const project = recent.list().find(project => project.path === path);
    if (!project) throw new Error('This project is no longer at its saved location.');
    await openProject(project.path, home, 'recent');
  }));

  await home.loadURL(url);
  if (!home.isDestroyed()) home.show();
}
