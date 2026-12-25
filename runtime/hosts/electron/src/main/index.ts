import { app, BrowserWindow, dialog, type IpcMainInvokeEvent, type MessageBoxOptions } from 'electron';
import { execFile } from 'node:child_process';
import { resolve, join, dirname, basename, extname, delimiter } from 'node:path';
import { accessSync, constants, existsSync, readdirSync, statSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { promisify } from 'node:util';
import { bindViewer } from '@nothing/host-kit/electron-main';
import { AssistantWindow } from './assistant-window.ts';
import { ExportWindow } from './export-window.ts';
import { followAppearance, windowBackground } from './appearance.ts';
import { watchEditorUI } from './dev-reload.ts';
import { openHome, type ProjectIntent } from './home-window.ts';
import { bindViewerMenu, installApplicationMenu } from './menu.ts';
import { runtimeExecutable } from './native-executables.ts';
import { RecentProjects } from './recent-projects.ts';
import { ProjectShaderConsent, ShaderConsents } from './shader-consents.ts';

// Preserve the profile selected by previous harness versions.
app.setName('N4 Viewer');
const profile = app.getPath('userData');
app.setName('Nothing');
app.setPath('userData', profile);
app.on('window-all-closed', () => app.quit());
void app.whenReady().then(async () => {
  installApplicationMenu();
  const args = process.argv.slice(process.defaultApp ? 2 : 1);
  const nativeDirectory = app.isPackaged
    ? join(process.resourcesPath, 'native')
    : resolve(__dirname, '../../../target/debug');
  const executable = process.env.NOTHING_HOST_BIN ?? runtimeExecutable(nativeDirectory, 'nothing-host');
  if (app.isPackaged) {
    // Native media commands resolve to the tools shipped with this harness.
    process.env.PATH = [dirname(executable), process.env.PATH].filter(Boolean).join(delimiter);
  }
  const recent = new RecentProjects(app.getPath('userData'));
  const consents = new ShaderConsents(app.getPath('userData'));
  const launch = { args, executable, recent, consents };
  const project = args.find(a => !a.startsWith('--'));
  if (project) {
    if (!await openProject(project, launch)) app.quit();
  } else {
    await openHome(executable, recent, consents, async (path, home, intent) => {
      await openProject(path, { ...launch, home, intent });
    });
  }
  if (!app.isPackaged && args.includes('--watch-ui')) watchEditorUI(resolve(__dirname, '../../..'));
}).catch(error => { console.error(error); app.exit(1); });

async function openProject(project: string, {
  args, executable, recent, consents, home, intent = 'open',
}: {
  args: string[];
  executable: string;
  recent: RecentProjects;
  consents: ShaderConsents;
  home?: BrowserWindow;
  intent?: ProjectIntent;
}) {
  const projectPath = resolve(project);
  const projectStats = statSync(projectPath, { throwIfNoEntry: false });
  const isDirectory = projectStats?.isDirectory() ?? false;
  const standalone = projectStats?.isFile() && extname(projectPath) === '.nothing';
  const index = projectStats?.isFile() && basename(projectPath) === 'composition.timeline';
  const directory = standalone || index ? dirname(projectPath) : projectPath;
  const existingFilm = standalone || index || (isDirectory && existsSync(join(projectPath, 'composition.timeline')));
  const createFilm = intent !== 'recent' && isDirectory && !existingFilm &&
    readdirSync(projectPath).every(name => ['.DS_Store', '.git', '.ignore', '.gitignore'].includes(name));
  if (intent === 'create' && !createFilm) throw new Error('Choose an empty folder for the new project.');
  if (!existingFilm && !createFilm) throw new Error('Choose a Nothing film folder or a .nothing scene.');
  if (createFilm) {
    if (intent !== 'create') {
      const options: MessageBoxOptions = {
        type: 'question',
        message: 'Create a Nothing project in this folder?',
        detail: projectPath,
        buttons: ['Create Project', 'Cancel'],
        defaultId: 0,
        cancelId: 1,
        noLink: true,
      };
      const choice = await (home ? dialog.showMessageBox(home, options) : dialog.showMessageBox(options));
      if (choice.response !== 0) return false;
    }
    if (home?.isDestroyed()) return false;
    try {
      await promisify(execFile)(executable, ['--init', projectPath]);
    } catch (error) {
      if (!home) dialog.showErrorBox('Could Not Create Project', error instanceof Error ? error.message : String(error));
      throw error;
    }
  }
  if (home?.isDestroyed()) return false;
  const insetTitleBar = process.platform === 'darwin';
  const url = pathToFileURL(join(__dirname, 'index.html'));
  const start = args.find(a => /^--frame=\d+$/.test(a));
  if (createFilm) url.searchParams.set('frame', '0');
  else if (start) url.searchParams.set('frame', start.slice(8));
  if (standalone) url.searchParams.set('standalone', '1');
  if (args.includes('--measure-transform-preview')) url.searchParams.set('measureTransformPreview', '1');
  // --editing=tracks trims an edge alone, as Premiere and Resolve do. The default ripples.
  const editing = args.find(a => /^--editing=(magnetic|tracks)$/.test(a));
  if (editing) url.searchParams.set('editing', editing.slice(10));
  if (insetTitleBar) url.searchParams.set('insetTitleBar', '1');
  const win = new BrowserWindow({
    title: 'Nothing', width: 1160, height: 820, minWidth: 600, minHeight: 460,
    show: !home,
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
  const assistantWindow = new AssistantWindow(directory, assistantCommand(executable));
  const disposeChildWindows = () => {
    exportWindow.dispose();
    assistantWindow.dispose();
  };
  // The chat stays with the open project when the editor document reloads.
  contents.on('did-navigate', (_event, destination) => {
    exportWindow.dispose();
    if (destination !== url.href) assistantWindow.dispose();
  });
  contents.on('render-process-gone', () => exportWindow.dispose());
  win.once('closed', disposeChildWindows);
  const shaders = new ProjectShaderConsent(projectPath, consents, question => {
    if (!win.isVisible()) win.show();
    return dialog.showMessageBox(win, question);
  });
  const viewer = bindViewer(contents, {
    executable,
    project: projectPath,
    editor: true,
    rendererURL: url.href,
    shaders,
    chooseExportDestination: name => exportWindow.chooseDestination(name),
  });
  const startup = home && Promise.withResolvers<{ kind: 'ready' | 'cancelled' } | { kind: 'failed'; error: string }>();
  let closing = false;
  let canClose = false;
  const closePendingEditor = () => { if (!win.isDestroyed()) win.close(); };
  home?.once('closed', closePendingEditor);
  win.once('closed', () => startup?.resolve({ kind: 'cancelled' }));
  contents.once('render-process-gone', () => {
    if (!closing) startup?.resolve({ kind: 'failed', error: 'The editor stopped while opening the project.' });
  });
  if (home) win.once('ready-to-show', () => {
    if (!closing && !home.isDestroyed()) win.show();
  });
  bindViewerMenu(win, {
    get allowed() { return shaders.allowed; },
    async toggle() {
      if (shaders.allowed) {
        shaders.withdraw();
        // Only a session that never had consent runs none of them.
        contents.reload();
      } else if (await shaders.askAgain()) {
        // A project that isn't open now reads the answer when it opens.
        await viewer.allowShaders().catch(() => {});
      }
    },
  }, event => !closing && !!event.senderFrame &&
    event.senderFrame === contents.mainFrame && event.senderFrame.url === url.href);
  let initialized = false;
  contents.ipc.on('n4.viewer.initialized', (event, error: unknown) => {
    if (initialized || closing || !event.senderFrame || event.senderFrame !== contents.mainFrame ||
        event.senderFrame.url !== url.href || (error !== undefined && typeof error !== 'string')) return;
    initialized = true;
    if (error === undefined) {
      recent.record(standalone ? projectPath : directory);
      startup?.resolve({ kind: 'ready' });
    } else {
      startup?.resolve({ kind: 'failed', error });
    }
  });
  contents.ipc.handle('n4.viewer.openExport', event => {
    if (closing || !event.senderFrame || event.senderFrame !== contents.mainFrame ||
        event.senderFrame.url !== url.href) throw new Error('Unknown export launcher');
    return exportWindow.open(win, viewer);
  });
  function checkAssistantLauncher(event: IpcMainInvokeEvent) {
    if (closing || !event.senderFrame || event.senderFrame !== contents.mainFrame ||
        event.senderFrame.url !== url.href) throw new Error('Unknown assistant launcher');
  }
  contents.ipc.handle('n4.viewer.assistantAgent', event => {
    checkAssistantLauncher(event);
    return assistantWindow.preferredAgent;
  });
  contents.ipc.handle('n4.viewer.openAssistant', event => {
    checkAssistantLauncher(event);
    return assistantWindow.open(win);
  });
  contents.ipc.handle('n4.viewer.hasAssistantChat', event => {
    checkAssistantLauncher(event);
    return assistantWindow.hasChat;
  });
  contents.ipc.handle('n4.viewer.assistantComment', (event, comment: unknown) => {
    checkAssistantLauncher(event);
    return assistantWindow.sendComment(win, comment);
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
  try {
    await win.loadURL(url.href);
    if (home && startup) {
      const result = await startup.promise;
      if (home.isDestroyed()) return false;
      if (result.kind === 'failed') throw new Error(result.error);
      if (result.kind === 'cancelled' || closing || win.isDestroyed()) {
        home.focus();
        return false;
      }
      home.off('closed', closePendingEditor);
      if (!win.isVisible()) win.show();
      home.close();
    }
    return true;
  } catch (error) {
    const cancelled = closing || win.isDestroyed();
    closePendingEditor();
    if (home && !home.isDestroyed()) home.focus();
    if (cancelled || home?.isDestroyed()) return false;
    throw error;
  } finally {
    home?.off('closed', closePendingEditor);
  }
}

function assistantCommand(host: string) {
  const executable = process.env.NOTHING_BIN || runtimeExecutable(dirname(host), 'nothing');
  try {
    accessSync(executable, constants.X_OK);
    if (statSync(executable).isFile()) return resolve(executable);
  } catch {
    // The agent can still resolve a runtime command from its PATH.
  }
}
