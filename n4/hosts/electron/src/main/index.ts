import { app, BrowserWindow, dialog, type IpcMainInvokeEvent } from 'electron';
import { execFile } from 'node:child_process';
import { resolve, join, dirname, basename } from 'node:path';
import { existsSync, readdirSync, statSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { promisify } from 'node:util';
import { bindViewer } from '@n4/host-kit/electron-main';
import { AssistantWindow } from './assistant-window.ts';
import { ExportWindow } from './export-window.ts';
import { followAppearance, windowBackground } from './appearance.ts';

app.setName('N4 Viewer');
app.on('window-all-closed', () => app.quit());
void app.whenReady().then(async () => {
  const args = process.argv.slice(process.defaultApp ? 2 : 1);
  let project = args.find(a => !a.startsWith('--'));
  if (!project) {
    const choice = await dialog.showOpenDialog({
      title: 'Open or Create an N4 Project', properties: ['openDirectory', 'createDirectory'],
    });
    if (choice.canceled) { app.quit(); return; }
    project = choice.filePaths[0];
  }
  const projectPath = resolve(project);
  const executable = process.env.N4_HOST_BIN ?? (app.isPackaged ?
    join(process.resourcesPath, 'native', 'n4-host') : resolve(__dirname, '../../../target/debug/n4-host'));
  if (app.isPackaged) {
    // Native media commands resolve to the tools shipped with this harness.
    process.env.PATH = [dirname(executable), process.env.PATH].filter(Boolean).join(':');
  }
  // A film is a composition folder. A single JSON fixture opens for viewing only.
  const isDirectory = statSync(projectPath, { throwIfNoEntry: false })?.isDirectory() ?? false;
  const directory = !isDirectory && basename(projectPath) === 'composition.n4' ? dirname(projectPath) : projectPath;
  const existingFilm = directory !== projectPath || existsSync(join(projectPath, 'composition.n4'));
  const createFilm = isDirectory && !existingFilm &&
    readdirSync(projectPath).every(name => name === '.DS_Store' || name === '.git');
  if (createFilm) {
    const choice = await dialog.showMessageBox({
      type: 'question',
      message: 'Create an N4 project in this folder?',
      detail: projectPath,
      buttons: ['Create Project', 'Cancel'],
      defaultId: 0,
      cancelId: 1,
      noLink: true,
    });
    if (choice.response !== 0) { app.quit(); return; }
    try {
      await promisify(execFile)(executable, ['--init', projectPath]);
    } catch (error) {
      dialog.showErrorBox('Could Not Create N4 Project', error instanceof Error ? error.message : String(error));
      throw error;
    }
  }
  const editor = existingFilm || createFilm;
  const insetTitleBar = process.platform === 'darwin';
  const url = pathToFileURL(join(__dirname, 'index.html'));
  const start = args.find(a => /^--frame=\d+$/.test(a));
  if (createFilm) url.searchParams.set('frame', '0');
  else if (start) url.searchParams.set('frame', start.slice(8));
  if (args.includes('--measure-transform-preview')) url.searchParams.set('measureTransformPreview', '1');
  // --editing=tracks trims an edge alone, as Premiere and Resolve do. The default ripples.
  const editing = args.find(a => /^--editing=(magnetic|tracks)$/.test(a));
  if (editing) url.searchParams.set('editing', editing.slice(10));
  if (insetTitleBar) url.searchParams.set('insetTitleBar', '1');
  const win = new BrowserWindow({
    title: 'N4 Viewer', width: 1160, height: 820, minWidth: 600, minHeight: 460,
    backgroundColor: windowBackground(),
    ...(insetTitleBar && { titleBarStyle: 'hiddenInset', trafficLightPosition: { x: 14, y: 14 } }),
    webPreferences: { preload: join(__dirname, 'preload.cjs'), contextIsolation: true, sandbox: true, nodeIntegration: false },
  });
  followAppearance(win);
  const contents = win.webContents;
  contents.setWindowOpenHandler(() => ({ action: 'deny' }));
  contents.on('will-navigate', (event, destination) => { if (destination !== url.href) event.preventDefault(); });
  contents.session.setPermissionRequestHandler((_wc, _permission, answer) => answer(false));
  const exportWindow = new ExportWindow();
  const assistantWindow = new AssistantWindow();
  const disposeChildWindows = () => {
    exportWindow.dispose();
    assistantWindow.dispose();
  };
  contents.on('did-navigate', disposeChildWindows);
  contents.on('render-process-gone', disposeChildWindows);
  const viewer = bindViewer(contents, {
    executable,
    project: projectPath,
    editor,
    rendererURL: url.href,
    chooseExportPath: name => exportWindow.choosePath(name),
  });
  let closing = false;
  let canClose = false;
  contents.ipc.handle('n4.viewer.openExport', event => {
    if (closing || !event.senderFrame || event.senderFrame !== contents.mainFrame ||
        event.senderFrame.url !== url.href) throw new Error('Unknown export launcher');
    return exportWindow.open(win, viewer);
  });
  function checkAssistantLauncher(event: IpcMainInvokeEvent) {
    if (!editor || closing || !event.senderFrame || event.senderFrame !== contents.mainFrame ||
        event.senderFrame.url !== url.href) throw new Error('Unknown assistant launcher');
  }
  contents.ipc.handle('n4.viewer.assistantAgent', event => {
    checkAssistantLauncher(event);
    return assistantWindow.preferredAgent;
  });
  contents.ipc.handle('n4.viewer.openAssistant', event => {
    checkAssistantLauncher(event);
    return assistantWindow.open(win, directory);
  });
  win.on('close', event => {
    if (canClose) return;
    event.preventDefault();
    if (closing) return;
    closing = true;
    disposeChildWindows();
    void viewer({ closingWindow: true }).catch(console.error).finally(() => {
      canClose = true;
      if (!win.isDestroyed()) win.close();
    });
  });
  await win.loadURL(url.href);
}).catch(error => { console.error(error); app.exit(1); });
