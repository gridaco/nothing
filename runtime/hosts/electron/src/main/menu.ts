import { app, BrowserWindow, Menu, type IpcMainEvent, type MenuItemConstructorOptions } from 'electron';

export type ViewerMenuAction = 'save' | 'reopen' | 'rename' | 'undo' | 'redo';
export type ViewerMenuState = Record<ViewerMenuAction, boolean>;

/** Whether the shaders of an open project run, and how the person changes that. */
export interface ShaderMenuItem {
  readonly allowed: boolean;
  toggle(): Promise<void>;
}

const viewers = new Map<BrowserWindow, ViewerMenuState>();
const shaders = new Map<BrowserWindow, ShaderMenuItem>();
const actions = ['save', 'reopen', 'rename', 'undo', 'redo'] as const;

function updateMenu(win: BrowserWindow | null) {
  const state = win && viewers.get(win);
  const menu = Menu.getApplicationMenu();
  for (const action of actions) {
    const item = menu?.getMenuItemById(action);
    if (item) item.enabled = state?.[action] ?? (!!win && (action === 'undo' || action === 'redo'));
  }
  const item = menu?.getMenuItemById('shaders');
  const project = win && shaders.get(win);
  if (item) {
    item.enabled = !!project;
    item.checked = !!project?.allowed;
  }
}

export function installApplicationMenu() {
  const mac = process.platform === 'darwin';
  const command = (id: ViewerMenuAction, label: string, accelerator?: string): MenuItemConstructorOptions => ({
    id, label, accelerator, enabled: false,
    click(_item, win) {
      if (!(win instanceof BrowserWindow) || win.isDestroyed()) return;
      const state = viewers.get(win);
      if (state) {
        if (state[id]) win.webContents.send('nothing.viewer.menuAction', id);
      } else if (id === 'undo' || id === 'redo') {
        win.webContents[id]();
      }
    },
  });
  Menu.setApplicationMenu(Menu.buildFromTemplate([
    ...(mac ? [{ role: 'appMenu' as const }] : []),
    { label: 'File', submenu: [
      command('save', 'Save', 'CommandOrControl+S'),
      command('rename', 'Rename Project…'),
      command('reopen', 'Reload Project from Disk', 'CommandOrControl+R'),
      { type: 'separator' },
      {
        id: 'shaders', label: 'Run This Project’s Shaders', type: 'checkbox', enabled: false,
        click(_item, win) {
          if (!(win instanceof BrowserWindow)) return;
          // The mark follows the answer, and not the click.
          const update = () => updateMenu(BrowserWindow.getFocusedWindow());
          update();
          void shaders.get(win)?.toggle().catch(console.error).finally(update);
        },
      },
      { type: 'separator' },
      { role: mac ? 'close' : 'quit' },
    ] },
    { label: 'Edit', submenu: [
      command('undo', 'Undo', 'CommandOrControl+Z'),
      command('redo', 'Redo', mac ? 'CommandOrControl+Shift+Z' : 'CommandOrControl+Y'),
      { type: 'separator' },
      { role: 'cut' }, { role: 'copy' }, { role: 'paste' }, { role: 'selectAll' },
    ] },
    { label: 'View', submenu: [
      { role: 'forceReload' }, { role: 'toggleDevTools' }, { type: 'separator' },
      { role: 'resetZoom' }, { role: 'zoomIn' }, { role: 'zoomOut' }, { type: 'separator' },
      { role: 'togglefullscreen' },
    ] },
    { role: 'windowMenu' },
  ]));
  app.on('browser-window-focus', (_event, win) => updateMenu(win));
}

export function bindViewerMenu(win: BrowserWindow, shaderItem: ShaderMenuItem, accept: (event: IpcMainEvent) => boolean) {
  const contents = win.webContents;
  shaders.set(win, shaderItem);
  const reset = () => {
    viewers.set(win, { save: false, reopen: false, rename: false, undo: false, redo: false });
    if (win.isFocused()) updateMenu(win);
  };
  reset();
  contents.on('did-navigate', reset);
  contents.on('render-process-gone', reset);
  win.once('closed', () => {
    viewers.delete(win);
    shaders.delete(win);
    updateMenu(BrowserWindow.getFocusedWindow());
  });
  contents.ipc.on('nothing.viewer.menuState', (event, state: ViewerMenuState | undefined) => {
    if (!accept(event) || !state || !actions.every(action => typeof state[action] === 'boolean')) return;
    viewers.set(win, state);
    if (win.isFocused()) updateMenu(win);
  });
  contents.on('before-input-event', (_event, input) => {
    // Let the renderer deliver history shortcuts to the focused text editor first.
    contents.setIgnoreMenuShortcuts((input.control || input.meta) && !input.alt &&
      (input.code === 'KeyZ' || input.code === 'KeyY'));
  });
}
