import {
  client, methods, ndJsonStream, PROTOCOL_VERSION, RequestError,
  type AgentCapabilities, type ClientConnection, type RequestPermissionRequest, type RequestPermissionResponse, type SessionNotification,
  type ContentBlock, type PromptCapabilities, type SessionConfigOption, type StopReason,
} from '@agentclientprotocol/sdk';
import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { accessSync, constants, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, isAbsolute, join } from 'node:path';
import { Readable, Writable } from 'node:stream';
import type { AssistantChatMessage, AssistantChatPart, AssistantChatTool } from './chat-state.ts';
import { readEditorComment } from './editor-comment.ts';
import { fileReferenceFromURI, fileReferenceURI } from './file-reference.ts';
import type { AssistantAgent, AssistantAvailability, AssistantEvent, AssistantFileReference, AssistantModels, EditorComment } from './types.ts';

const agents = {
  codex: { name: 'Codex', adapter: 'codex-acp', adapterEnv: 'NOTHING_CODEX_ACP', cli: 'codex', cliEnv: 'CODEX_PATH', login: 'codex login', permissionModes: ['agent'] },
  claude: { name: 'Claude Code', adapter: 'claude-agent-acp', adapterEnv: 'NOTHING_CLAUDE_ACP', cli: 'claude', cliEnv: 'CLAUDE_CODE_EXECUTABLE', login: 'claude auth login', permissionModes: ['auto', 'acceptEdits'] },
} as const;

const cancelled = { outcome: { outcome: 'cancelled' } } as const satisfies RequestPermissionResponse;

interface PendingPermission {
  options: Set<string>;
  complete(outcome: RequestPermissionResponse): void;
}

interface RunningSession {
  child: ChildProcess;
  connection: ClientConnection;
  agent: AssistantAgent;
  sessionId?: string;
  promptCapabilities?: PromptCapabilities;
  canDelete?: boolean;
  canSteer?: boolean;
  replay?: { sessionId: string; transcript: SessionReplay; didReceive(): void };
  modelConfig?: { id: string; models: AssistantModels };
  configuring?: boolean;
  prompting: boolean;
  cancellation?: NodeJS.Timeout;
  permissions: Map<string, PendingPermission>;
}

function accessibleFile(path: string, mode: number) {
  try {
    accessSync(path, mode);
    return statSync(path).isFile();
  } catch {
    return false;
  }
}

function executableOverride(variable: string) {
  const configured = process.env[variable];
  if (configured) {
    if (!isAbsolute(configured) || !accessibleFile(configured, constants.X_OK)) {
      throw new Error(`${variable} does not point to an executable at an absolute path.`);
    }
  }
  return configured;
}

function searchDirectories() {
  // A window launched from Finder may not inherit a terminal's PATH.
  const paths = (process.env.PATH ?? '').split(delimiter);
  if (process.platform === 'darwin') {
    const home = homedir();
    paths.push(join(home, '.local/bin'), join(home, 'Library/pnpm'), join(home, '.volta/bin'),
      join(home, '.npm-global/bin'), '/opt/homebrew/bin', '/usr/local/bin', '/usr/bin', '/bin');
  }
  return [...new Set(paths.filter(isAbsolute))];
}

function resolveAgent(agent: AssistantAgent, paths: string[]) {
  const { name, cli, cliEnv, adapterEnv } = agents[agent];
  const file = process.platform === 'win32' ? `${cli}.exe` : cli;
  const cliPath = executableOverride(cliEnv)
    ?? paths.map(path => join(path, file)).find(path => accessibleFile(path, constants.X_OK));
  if (!cliPath) throw new Error(`Install the ${name} CLI, then refresh.`);

  const override = executableOverride(adapterEnv);
  if (override) return { command: override, args: [], cliPath, useEmbeddedNode: false };

  const adapter = join(__dirname, 'assistant-adapters', `${agent}.mjs`);
  if (!accessibleFile(adapter, constants.R_OK)) throw new Error(`Nothing's ${name} adapter is missing from this build.`);
  return { command: process.execPath, args: [adapter], cliPath, useEmbeddedNode: true };
}

export function availableAgents(): AssistantAvailability[] {
  const paths = searchDirectories();
  return (['codex', 'claude'] as const).map(agent => {
    try {
      resolveAgent(agent, paths);
      return { agent, available: true };
    } catch (error) {
      return { agent, available: false, reason: error instanceof Error ? error.message : String(error) };
    }
  });
}

function launch(agent: AssistantAgent, cwd: string, cliExecutable?: string) {
  const paths = searchDirectories();
  const { command, args, cliPath, useEmbeddedNode } = resolveAgent(agent, paths);
  const env: NodeJS.ProcessEnv = { ...process.env, PATH: paths.join(delimiter), [agents[agent].cliEnv]: cliPath };
  if (cliExecutable) env.NOTHING_BIN ||= cliExecutable;
  if (useEmbeddedNode) env.ELECTRON_RUN_AS_NODE = '1';
  return spawn(command, args, {
    cwd,
    env,
    stdio: ['pipe', 'pipe', 'ignore'],
    detached: process.platform !== 'win32',
    windowsHide: true,
  });
}

function sessionError(agent: AssistantAgent, error: unknown) {
  if (error instanceof RequestError && error.code === -32000) {
    return new Error(`Sign in with ${agents[agent].login} in a terminal, then try again.`);
  }
  return error;
}

export class MissingAssistantSessionError extends Error {
  constructor(sessionId: string, cause: unknown) {
    super('This chat is no longer available from the agent.', { cause });
    this.name = 'MissingAssistantSessionError';
    this.sessionId = sessionId;
  }

  readonly sessionId: string;
}

function missingSession(error: unknown, sessionId: string) {
  if (!(error instanceof RequestError)) return false;
  const data = error.data;
  if (error.code === -32002) {
    if (data && typeof data === 'object' && 'sessionId' in data) return data.sessionId === sessionId;
    return error.message === 'Session not found' || error.message === `Session not found: ${sessionId}` ||
      error.message === `Session ${sessionId} not found`;
  }
  // Older Codex app-server versions pass their thread lookup errors through ACP.
  return error.message.includes(`no rollout found for thread id ${sessionId}`) ||
    error.message.includes(`no rollout found for thread id: ${sessionId}`) ||
    error.message.includes(`thread not found: ${sessionId}`);
}

const editorContextURI = 'nothing-context://editor/comment';
const editorContextTextPrefix = 'Nothing editor context captured with this comment\n';

// Adapters store the emitting client's name in the envelope. Decode the
// versioned payload on replay without rewriting the agent's transcript.
const contextURI = /^[a-z][a-z0-9+.-]*-context:\/\/editor\/comment$/;
const contextHeader = /^[A-Za-z][A-Za-z0-9.-]* editor context captured with this comment\n/;
const contextWrapper = /^(?:(\S+)\s*)?<context ref="([^"]+)">\s*([\s\S]*?)\s*<\/context>$/;

function promptContent(text: string, comment: EditorComment | undefined, attachments: AssistantFileReference[],
  capabilities: PromptCapabilities | undefined): ContentBlock[] {
  const prompt: ContentBlock[] = text ? [{ type: 'text', text }] : [];
  for (const attachment of attachments) {
    prompt.push({ type: 'resource_link', name: attachment.name, uri: fileReferenceURI(attachment) });
  }
  if (comment) {
    const context = JSON.stringify(comment.context);
    if (capabilities?.embeddedContext) {
      prompt.push({ type: 'resource', resource: { uri: editorContextURI, mimeType: 'application/json', text: context } });
    } else {
      prompt.push({ type: 'text', text: editorContextTextPrefix + context });
    }
    if (comment.image && capabilities?.image) prompt.push({ type: 'image', ...comment.image });
  }
  return prompt;
}

function replayEditorContext(json: string, uri?: string): AssistantChatPart | undefined {
  try {
    const { context } = readEditorComment({ text: 'Editor context', context: JSON.parse(json) });
    return { type: 'data', name: 'nothing-editor-context', data: context, uri };
  } catch {
    return undefined;
  }
}

function replayAttachment(name: string, uri?: string | null): AssistantChatPart {
  return { type: 'data', name: 'acp-attachment', data: {
    name, uri: uri && !uri.startsWith('data:') ? uri : undefined,
  } };
}

function replayFileReference(uri: string): AssistantChatPart | undefined {
  const data = fileReferenceFromURI(uri);
  if (data) return { type: 'data', name: 'nothing-file-reference', data };
}

function replayPart(content: ContentBlock, role: AssistantChatMessage['role'], thought: boolean): AssistantChatPart | undefined {
  switch (content.type) {
    case 'text': {
      const { text } = content;
      if (role === 'user') {
        const wrapped = contextWrapper.exec(text.trim());
        if (wrapped && contextURI.test(wrapped[2]) && (!wrapped[1] || wrapped[1] === wrapped[2]))
          return replayEditorContext(wrapped[3], wrapped[2]) ?? { type: 'text', text };
        const prefix = contextHeader.exec(text);
        if (prefix) return replayEditorContext(text.slice(prefix[0].length)) ?? { type: 'text', text };
        // The bundled adapters can replay ACP resource links as text mentions.
        const file = /^\[@[\s\S]*\]\((file:\/\/[^)\r\n]+)\)$/.exec(text.trim());
        const attachment = file && replayFileReference(file[1]);
        if (attachment) return attachment;
        const media = /^\[@(image|audio)\]\(([\s\S]*)\)$/.exec(text.trim());
        if (media) return replayAttachment(media[1] === 'image' ? 'Image' : 'Audio', media[2]);
      }
      return text ? { type: thought ? 'reasoning' : 'text', text } : undefined;
    }
    case 'resource': {
      const { resource } = content;
      if ('text' in resource) {
        if (role === 'user' && contextURI.test(resource.uri)) {
          const context = replayEditorContext(resource.text, resource.uri);
          if (context) return context;
        }
        return { type: 'text', text: resource.text };
      }
      return replayAttachment(resource.uri.startsWith('data:') ? 'File' : resource.uri, resource.uri);
    }
    case 'resource_link':
      return (role === 'user' ? replayFileReference(content.uri) : undefined) ??
        replayAttachment(content.title ?? content.name, content.uri);
    case 'image':
      return replayAttachment('Image', content.uri);
    case 'audio':
      return replayAttachment('Audio');
  }
}

export class SessionReplay {
  private readonly messages: AssistantChatMessage[] = [];
  private readonly byId = new Map<string, AssistantChatMessage>();
  private readonly tools = new Map<string, AssistantChatTool>();

  private message(role: AssistantChatMessage['role'], messageId?: string | null) {
    const key = messageId == null ? undefined : `${role}:${messageId}`;
    const previous = key ? this.byId.get(key) : this.messages.at(-1);
    if (previous?.role === role) return previous;
    const message: AssistantChatMessage = { id: key ?? randomUUID(), role, content: [] };
    this.messages.push(message);
    if (key) this.byId.set(key, message);
    return message;
  }

  update(update: SessionNotification['update']) {
    switch (update.sessionUpdate) {
      case 'user_message_chunk':
      case 'agent_message_chunk':
      case 'agent_thought_chunk': {
        const role = update.sessionUpdate === 'user_message_chunk' ? 'user' : 'assistant';
        const part = replayPart(update.content, role, update.sessionUpdate === 'agent_thought_chunk');
        if (!part) return;
        const { content } = this.message(role, update.messageId);
        const previous = content.at(-1);
        if (part.type === 'text' && previous?.type === 'text' || part.type === 'reasoning' && previous?.type === 'reasoning')
          previous.text += part.text;
        else content.push(part);
        break;
      }
      case 'tool_call':
      case 'tool_call_update': {
        const { toolCallId: id, title, kind, status } = update;
        const previous = this.tools.get(id);
        if (previous) {
          previous.title = title ?? previous.title;
          previous.kind = kind ?? previous.kind;
          previous.status = status ?? previous.status;
          return;
        }
        const tool: AssistantChatTool = { type: 'tool', id, title: title ?? undefined, kind: kind ?? undefined,
          status: status ?? undefined };
        this.tools.set(id, tool);
        const { content } = this.message('assistant');
        const last = content.at(-1);
        if (last?.type === 'data' && last.name === 'acp-tools') last.data.push(tool);
        else content.push({ type: 'data', name: 'acp-tools', data: [tool] });
        break;
      }
    }
  }

  finish() {
    for (const tool of this.tools.values())
      if (tool.status !== 'completed' && tool.status !== 'failed') tool.interrupted = true;
    // A few adapters replay the resource URI separately from its decoded block.
    for (const message of this.messages) {
      if (message.role !== 'user') continue;
      const uris = message.content.flatMap(part =>
        part.type === 'data' && part.name === 'nothing-editor-context' && part.uri ? [part.uri] : []);
      if (!uris.length) continue;
      message.content = message.content.flatMap<AssistantChatPart>(part => {
        if (part.type !== 'text') return [part];
        for (const uri of uris) {
          if (part.text.trim() === uri) return [];
          const marker = `\n${uri}`;
          if (part.text.endsWith(marker)) return [{ ...part, text: part.text.slice(0, -marker.length).trimEnd() }];
        }
        return [part];
      });
    }
    return this.messages;
  }
}

export class AssistantSession {
  private readonly cwd: string;
  private readonly emit: (event: AssistantEvent) => void;
  private readonly cliExecutable?: string;
  private running?: RunningSession;

  constructor(cwd: string, emit: (event: AssistantEvent) => void, cliExecutable?: string) {
    this.cwd = cwd;
    this.emit = emit;
    this.cliExecutable = cliExecutable;
  }

  private connect(agent: AssistantAgent): RunningSession {
    this.dispose();
    const child = launch(agent, this.cwd, this.cliExecutable);
    const stream = ndJsonStream(
      Writable.toWeb(child.stdin),
      Readable.toWeb(child.stdout) as ReadableStream<Uint8Array>,
    );
    const connection = client({ name: 'nothing-viewer' })
      .onNotification(methods.client.session.update, ({ params }) => this.update(child, params))
      .onRequest(methods.client.session.requestPermission, ({ params, signal }) => this.permission(child, params, signal))
      .connect(stream);
    const running: RunningSession = { child, connection, agent, prompting: false, permissions: new Map() };
    this.running = running;
    const name = agents[agent].adapter;
    child.once('error', error => connection.close(error));
    child.once('exit', (code, signal) => {
      connection.close(new Error(`${name} exited (${signal ?? code}).`));
    });
    void connection.closed.then(() => {
      if (this.running !== running) return;
      const ready = running.sessionId !== undefined;
      this.dispose();
      if (ready) {
        const reason = connection.signal.reason;
        this.emit({ type: 'disconnected', message: reason instanceof Error ? reason.message : `${name} disconnected.` });
      }
    });

    return running;
  }

  private async initialize(running: RunningSession): Promise<AgentCapabilities | undefined> {
    const result = await running.connection.agent.request(methods.agent.initialize, {
      protocolVersion: PROTOCOL_VERSION,
      clientInfo: { name: 'nothing-viewer', title: 'Nothing', version: '0.0.0' },
      clientCapabilities: {},
    });
    if (result.protocolVersion !== PROTOCOL_VERSION) throw new Error(`Unsupported ACP protocol version ${result.protocolVersion}.`);
    const capabilities = result.agentCapabilities ?? undefined;
    running.promptCapabilities = capabilities?.promptCapabilities ?? undefined;
    running.canDelete = capabilities?.sessionCapabilities?.delete != null;
    const steering = result._meta?.steering;
    running.canSteer = steering !== null && typeof steering === 'object' &&
      'supported' in steering && steering.supported === true;
    return capabilities;
  }

  async start(agent: AssistantAgent, resumeId?: string): Promise<{ sessionId: string; messages: AssistantChatMessage[] }> {
    const running = this.connect(agent);
    const { connection } = running;
    const timeout = setTimeout(() => connection.close(new Error(`${agents[agent].adapter} did not respond during startup.`)), 30_000);
    try {
      const capabilities = await this.initialize(running);
      let sessionId: string;
      let configOptions: SessionConfigOption[] | null | undefined;
      let messages: AssistantChatMessage[] = [];
      if (resumeId === undefined) {
        const session = await connection.agent.request(methods.agent.session.new, { cwd: this.cwd, mcpServers: [] });
        sessionId = session.sessionId;
        configOptions = session.configOptions;
      } else {
        sessionId = resumeId;
        if (!capabilities?.loadSession) throw new Error('This adapter cannot load chat history.');
        const transcript = new SessionReplay();
        running.replay = { sessionId, transcript, didReceive: () => { timeout.refresh(); } };
        try {
          const session = await connection.agent.request(methods.agent.session.load, { cwd: this.cwd, mcpServers: [], sessionId });
          configOptions = session?.configOptions;
          messages = transcript.finish();
        } catch (error) {
          if (missingSession(error, sessionId)) throw new MissingAssistantSessionError(sessionId, error);
          throw error;
        } finally {
          running.replay = undefined;
        }
      }

      const mode = resumeId === undefined ? configOptions?.find(option => option.category === 'mode') : undefined;
      if (mode?.type === 'select') {
        const candidates = agents[agent].permissionModes;
        const options = mode.options.flatMap(option => 'group' in option ? option.options : [option]);
        const value = candidates.find(candidate => options.some(option => option.value === candidate));
        if (value && value !== mode.currentValue) {
          const result = await connection.agent.request(methods.agent.session.setConfigOption, {
            sessionId, configId: mode.id, value,
          });
          configOptions = result.configOptions;
        }
      }
      running.sessionId = sessionId;
      this.updateModels(running, configOptions);
      return { sessionId, messages };
    } catch (error) {
      if (this.running === running) this.dispose();
      const failure = sessionError(agent, error);
      if (resumeId === undefined || failure instanceof MissingAssistantSessionError) throw failure;
      const message = failure instanceof Error ? failure.message : String(failure);
      throw new Error(`Could not open this ${agents[agent].name} chat. ${message}`, { cause: failure });
    } finally {
      clearTimeout(timeout);
    }
  }

  /** Delete a loaded chat, or delete a saved chat using a fresh adapter connection. */
  async deleteSession(agent?: AssistantAgent, sessionId?: string): Promise<boolean> {
    const current = this.running;
    if (current && (current.prompting || current.configuring || !current.sessionId ||
        (agent !== undefined && current.agent !== agent) || (sessionId !== undefined && current.sessionId !== sessionId)))
      throw new Error('The assistant is busy.');
    sessionId ??= current?.sessionId;
    agent ??= current?.agent;
    if (!sessionId || !agent) throw new Error('Choose a chat to delete.');

    const running = current ?? this.connect(agent);
    const { connection } = running;
    const timeout = setTimeout(() => connection.close(new Error(`${agents[agent].adapter} did not respond while deleting the chat.`)), 30_000);
    running.configuring = true;
    try {
      if (!current) await this.initialize(running);
      if (!running.canDelete) return false;
      try {
        await connection.agent.request(methods.agent.session.delete, { sessionId });
      } catch (error) {
        if (!(error instanceof RequestError) || error.code !== -32002) throw error;
      }
      return true;
    } catch (error) {
      throw sessionError(agent, error);
    } finally {
      clearTimeout(timeout);
      running.configuring = false;
      if (!current && this.running === running) this.dispose();
    }
  }

  prompt(text: string, comment: EditorComment | undefined, attachments: AssistantFileReference[]): Promise<StopReason> {
    const running = this.running;
    if (!running?.sessionId) throw new Error('Connect to an assistant first.');
    if (running.prompting) throw new Error('An assistant turn is already running.');
    if (running.configuring) throw new Error('The assistant is changing models.');

    const prompt = promptContent(text, comment, attachments, running.promptCapabilities);
    running.prompting = true;
    return this.runPrompt(running, running.sessionId, prompt);
  }

  get canSteer(): boolean {
    const running = this.running;
    return running?.sessionId !== undefined && running.canSteer === true && !running.connection.signal.aborted;
  }

  async steer(text: string, comment: EditorComment | undefined, attachments: AssistantFileReference[]): Promise<'injected' | 'promptRequired'> {
    const running = this.running;
    if (!running?.sessionId || !this.canSteer) throw new Error('This assistant does not support live steering.');
    if (!running.prompting || running.cancellation) return 'promptRequired';

    const prompt = promptContent(text, comment, attachments, running.promptCapabilities);
    const result = await running.connection.agent.request('_session/steering', {
      sessionId: running.sessionId, prompt,
      _meta: { steering: { idleBehavior: 'promptRequired' } },
    }, { cancellationSignal: AbortSignal.timeout(30_000), stopWaitingOnCancel: true })
      .catch(error => { throw sessionError(running.agent, error); });
    const outcome = result !== null && typeof result === 'object' && 'outcome' in result ? result.outcome : undefined;
    if (outcome === 'injected' || outcome === 'promptRequired') return outcome;
    if (outcome === 'failed') throw new Error('The assistant could not apply the steer.');
    throw new Error('The assistant could not confirm how it delivered the steer.');
  }

  private async runPrompt(running: RunningSession, sessionId: string, prompt: ContentBlock[]): Promise<StopReason> {
    try {
      const result = await running.connection.agent.request(methods.agent.session.prompt, { sessionId, prompt });
      if (result.stopReason === 'max_tokens') throw new Error('The assistant reached its token limit.');
      if (result.stopReason === 'max_turn_requests') throw new Error('The assistant reached its turn limit.');
      if (result.stopReason === 'refusal') throw new Error('The assistant declined this request.');
      return result.stopReason;
    } catch (error) {
      if (running.cancellation && error instanceof RequestError && error.code === -32800) return 'cancelled';
      throw sessionError(running.agent, error);
    } finally {
      clearTimeout(running.cancellation);
      running.cancellation = undefined;
      running.prompting = false;
      this.clearPermissions(running);
    }
  }

  async setModel(id: string) {
    const running = this.running;
    if (!running?.sessionId || !running.modelConfig) throw new Error('Model selection is unavailable.');
    if (running.prompting || running.configuring) throw new Error('The assistant is busy.');
    const { id: configId, models } = running.modelConfig;
    if (!models.options.some(option => option.id === id)) throw new Error('This model is unavailable.');
    if (models.selectedId === id) return;

    running.configuring = true;
    try {
      const result = await running.connection.agent.request(methods.agent.session.setConfigOption, {
        sessionId: running.sessionId, configId, value: id,
      });
      if (this.running === running) this.updateModels(running, result.configOptions);
    } finally {
      running.configuring = false;
    }
  }

  async cancel() {
    const running = this.running;
    if (!running?.sessionId || !running.prompting || running.cancellation) return;
    running.cancellation = setTimeout(() => {
      running.connection.close(new Error('The assistant did not stop. Connect again to start a new session.'));
    }, 5_000);
    this.clearPermissions(running);
    await running.connection.agent.notify(methods.agent.session.cancel, { sessionId: running.sessionId });
  }

  respondToPermission(requestId: string, optionId: string) {
    const permission = this.running?.permissions.get(requestId);
    if (!permission?.options.has(optionId)) throw new Error('This permission option is no longer available.');
    permission.complete({ outcome: { outcome: 'selected', optionId } });
  }

  dispose() {
    const running = this.running;
    if (!running) return;
    this.running = undefined;
    clearTimeout(running.cancellation);
    this.clearPermissions(running);
    running.connection.close();
    const { pid } = running.child;
    if (process.platform === 'win32') {
      running.child.kill();
    } else if (pid !== undefined) {
      // Kill the adapter and any CLI subprocesses it started in its process group.
      try { process.kill(-pid, 'SIGTERM'); } catch (error) {
        if ((error as NodeJS.ErrnoException).code !== 'ESRCH') throw error;
      }
    }
  }

  private update(child: ChildProcess, { sessionId, update }: SessionNotification) {
    const running = this.running;
    if (running?.child !== child) return;
    if (running.replay?.sessionId === sessionId) {
      running.replay.didReceive();
      running.replay.transcript.update(update);
      return;
    }
    if (running.sessionId !== sessionId) return;
    if (update.sessionUpdate === 'config_option_update') {
      this.updateModels(running, update.configOptions);
      return;
    }
    if (!running.prompting) return;
    switch (update.sessionUpdate) {
      case 'agent_message_chunk':
      case 'agent_thought_chunk':
        if (update.content.type === 'text') {
          const type = update.sessionUpdate === 'agent_message_chunk' ? 'text' : 'thought';
          this.emit({ type, text: update.content.text });
        }
        break;
      case 'tool_call':
      case 'tool_call_update':
        this.emit({ type: 'tool', id: update.toolCallId, title: update.title ?? undefined, kind: update.kind ?? undefined,
          status: update.status ?? undefined });
        break;
    }
  }

  private updateModels(running: RunningSession, options: SessionConfigOption[] | null | undefined) {
    const model = options?.find(option => option.category === 'model' || option.id === 'model');
    running.modelConfig = model?.type === 'select' && model.options.length ? {
      id: model.id,
      models: {
        selectedId: model.currentValue,
        options: model.options.flatMap(entry => {
          const group = 'group' in entry ? entry : undefined;
          const values = 'group' in entry ? entry.options : [entry];
          return values.map(value => ({
            id: value.value, name: value.name, family: group?.name ?? '', description: value.description ?? undefined,
          }));
        }),
      },
    } : undefined;
    this.emit({ type: 'models', models: running.modelConfig?.models ?? null });
  }

  private permission(child: ChildProcess, request: RequestPermissionRequest, signal: AbortSignal) {
    const running = this.running;
    if (running?.child !== child || running.sessionId !== request.sessionId ||
        !running.prompting || running.cancellation || signal.aborted) return cancelled;
    const requestId = randomUUID();
    const options = request.options.map(({ optionId, name, kind }) => ({ id: optionId, label: name, kind }));
    return new Promise<RequestPermissionResponse>(resolve => {
      const abort = () => complete(cancelled);
      const complete = (outcome: RequestPermissionResponse) => {
        if (!running.permissions.delete(requestId)) return;
        signal.removeEventListener('abort', abort);
        resolve(outcome);
        this.emit({ type: 'permissionClosed', requestId });
      };
      running.permissions.set(requestId, { options: new Set(options.map(option => option.id)), complete });
      signal.addEventListener('abort', abort, { once: true });
      this.emit({ type: 'permission', requestId, toolTitle: request.toolCall.title ?? 'Tool permission', options });
    });
  }

  private clearPermissions(running: RunningSession) {
    for (const permission of running.permissions.values()) permission.complete(cancelled);
  }
}
