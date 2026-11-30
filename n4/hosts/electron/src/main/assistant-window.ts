import { app, BrowserWindow } from 'electron';
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { bindAssistant } from '../assistant/ipc.ts';
import { defaultAssistantAgent, isAssistantAgent, type AssistantAgent } from '../assistant/types.ts';
import { followAppearance, windowBackground } from './appearance.ts';

export class AssistantWindow {
  private child?: BrowserWindow;
  private readonly preferencePath = join(app.getPath('userData'), 'assistant-agent');
  private preferred = this.readAgent();

  get preferredAgent() { return this.preferred; }

  private readAgent() {
    try {
      const saved = readFileSync(this.preferencePath, 'utf8').trim();
      if (isAssistantAgent(saved)) return saved;
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== 'ENOENT') console.warn('Could not read the assistant preference.', error);
    }
    return defaultAssistantAgent;
  }

  private chooseAgent(parent: BrowserWindow, agent: AssistantAgent) {
    if (agent === this.preferred) return;
    this.preferred = agent;
    try {
      mkdirSync(app.getPath('userData'), { recursive: true });
      const temporary = `${this.preferencePath}.${process.pid}.tmp`;
      writeFileSync(temporary, `${agent}\n`, { mode: 0o600 });
      renameSync(temporary, this.preferencePath);
    } catch (error) {
      console.warn('Could not save the assistant preference.', error);
    }
    if (!parent.isDestroyed()) parent.webContents.send('n4.viewer.assistantAgentChanged', agent);
  }

  async open(parent: BrowserWindow, directory: string) {
    if (this.child && !this.child.isDestroyed()) {
      if (this.child.isMinimized()) this.child.restore();
      if (this.child.isVisible()) this.child.focus();
      return;
    }

    // Native child ordering keeps the chat above its editor at the normal app window level.
    const window = new BrowserWindow({
      parent, show: false, title: 'Assistant',
      width: 420, height: 620, minWidth: 280, minHeight: 320,
      backgroundColor: windowBackground(),
      webPreferences: {
        preload: join(__dirname, 'assistant-preload.cjs'),
        contextIsolation: true,
        sandbox: true,
        nodeIntegration: false,
      },
    });
    this.child = window;
    followAppearance(window);

    const url = pathToFileURL(join(__dirname, 'assistant.html')).href;
    const contents = window.webContents;
    contents.setWindowOpenHandler(() => ({ action: 'deny' }));
    contents.on('will-navigate', (event, destination) => {
      if (destination !== url) event.preventDefault();
    });
    const stop = bindAssistant(contents, url, directory, {
      preferredAgent: () => this.preferredAgent,
      chooseAgent: agent => this.chooseAgent(parent, agent),
    });
    window.once('closed', () => {
      stop();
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

  dispose() {
    this.child?.destroy();
  }
}
