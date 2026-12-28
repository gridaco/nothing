import { app, BrowserWindow } from 'electron';
import { mkdirSync, readFileSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { AssistantChatStore } from '../assistant/chat-store.ts';
import { bindAssistant } from '../assistant/ipc.ts';
import { defaultAssistantAgent, isAssistantAgent, type AssistantAgent } from '../assistant/types.ts';
import { followAppearance, windowBackground } from './appearance.ts';

export class AssistantWindow {
  private child?: BrowserWindow;
  private assistant?: ReturnType<typeof bindAssistant>;
  private loading?: Promise<void>;
  private reveal = false;
  private readonly store: AssistantChatStore;
  private readonly directory: string;
  private readonly cliExecutable?: string;
  private readonly preferencePath = join(app.getPath('userData'), 'assistant-agent');
  private preferred = this.readAgent();

  constructor(directory: string, cliExecutable?: string) {
    this.directory = directory;
    this.cliExecutable = cliExecutable;
    this.store = new AssistantChatStore(app.getPath('userData'), directory);
  }

  get preferredAgent() { return this.preferred; }
  get hasChat() { return this.assistant?.hasPrimary() ?? !!this.store.load().primaryId; }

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
    if (!parent.isDestroyed()) parent.webContents.send('nothing.viewer.assistantAgentChanged', agent);
  }

  async open(parent: BrowserWindow, show = true) {
    if (show) this.reveal = true;
    const child = this.child;
    if (child && !child.isDestroyed()) {
      await this.loading;
      if (!show || !this.reveal || child.isDestroyed()) return;
      const wasVisible = child.isVisible();
      if (child.isMinimized()) child.restore();
      if (!wasVisible) {
        child.show();
        this.assistant?.refreshAgents();
      }
      child.focus();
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
    const assistant = bindAssistant(contents, url, this.directory, {
      preferredAgent: () => this.preferredAgent,
      chooseAgent: agent => this.chooseAgent(parent, agent),
    }, this.store, this.cliExecutable);
    this.assistant = assistant;
    // Closing the window keeps the project's transcript and ACP connection alive.
    window.on('close', event => {
      event.preventDefault();
      this.reveal = false;
      window.hide();
    });
    const quit = () => window.destroy();
    app.once('before-quit', quit);
    window.once('closed', () => {
      app.off('before-quit', quit);
      assistant.stop();
      if (this.child === window) {
        this.child = undefined;
        this.assistant = undefined;
        this.reveal = false;
      }
    });
    window.once('ready-to-show', () => { if (this.reveal) window.show(); });
    const loading = window.loadURL(url);
    this.loading = loading;
    try {
      await loading;
    } catch (error) {
      if (window.isDestroyed()) return;
      window.destroy();
      throw error;
    } finally {
      if (this.loading === loading) this.loading = undefined;
    }
  }

  async sendComment(parent: BrowserWindow, comment: unknown) {
    if (!this.hasChat) throw new Error('Open a chat in Assistant to send a comment.');
    await this.open(parent, false);
    if (!this.assistant) throw new Error('The Assistant closed before receiving the comment.');
    await this.assistant.sendComment(comment);
  }

  dispose() {
    this.child?.destroy();
  }
}
