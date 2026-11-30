import {
  client, methods, ndJsonStream, PROTOCOL_VERSION, RequestError,
  type ClientConnection, type RequestPermissionRequest, type RequestPermissionResponse, type SessionNotification,
  type SessionConfigOption,
} from '@agentclientprotocol/sdk';
import { spawn, type ChildProcess } from 'node:child_process';
import { randomUUID } from 'node:crypto';
import { accessSync, constants, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { delimiter, isAbsolute, join } from 'node:path';
import { Readable, Writable } from 'node:stream';
import type { AssistantAgent, AssistantAvailability, AssistantEvent, AssistantModels } from './types.ts';

const agents = {
  codex: { name: 'Codex', adapter: 'codex-acp', adapterEnv: 'N4_CODEX_ACP', cli: 'codex', cliEnv: 'CODEX_PATH', login: 'codex login', permissionModes: ['agent'] },
  claude: { name: 'Claude Code', adapter: 'claude-agent-acp', adapterEnv: 'N4_CLAUDE_ACP', cli: 'claude', cliEnv: 'CLAUDE_CODE_EXECUTABLE', login: 'claude auth login', permissionModes: ['auto', 'acceptEdits'] },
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
  if (!accessibleFile(adapter, constants.R_OK)) throw new Error(`N4's ${name} adapter is missing from this build.`);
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

function launch(agent: AssistantAgent, cwd: string) {
  const paths = searchDirectories();
  const { command, args, cliPath, useEmbeddedNode } = resolveAgent(agent, paths);
  const env = { ...process.env, PATH: paths.join(delimiter), [agents[agent].cliEnv]: cliPath };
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

export class AssistantSession {
  private readonly cwd: string;
  private readonly emit: (event: AssistantEvent) => void;
  private running?: RunningSession;

  constructor(cwd: string, emit: (event: AssistantEvent) => void) {
    this.cwd = cwd;
    this.emit = emit;
  }

  async start(agent: AssistantAgent) {
    this.dispose();
    const child = launch(agent, this.cwd);
    const stream = ndJsonStream(
      Writable.toWeb(child.stdin),
      Readable.toWeb(child.stdout) as ReadableStream<Uint8Array>,
    );
    const connection = client({ name: 'n4-viewer' })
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

    const timeout = setTimeout(() => connection.close(new Error(`${name} did not respond during startup.`)), 30_000);
    try {
      const result = await connection.agent.request(methods.agent.initialize, {
        protocolVersion: PROTOCOL_VERSION,
        clientInfo: { name: 'n4-viewer', title: 'N4 Viewer', version: '0.0.0' },
        clientCapabilities: {},
      });
      if (result.protocolVersion !== PROTOCOL_VERSION) throw new Error(`Unsupported ACP protocol version ${result.protocolVersion}.`);
      const session = await connection.agent.request(methods.agent.session.new, { cwd: this.cwd, mcpServers: [] });
      let configOptions = session.configOptions;
      const mode = session.configOptions?.find(option => option.category === 'mode');
      if (mode?.type === 'select') {
        const options = mode.options.flatMap(option => 'group' in option ? option.options : [option]);
        const value = agents[agent].permissionModes.find(candidate => options.some(option => option.value === candidate));
        if (value && value !== mode.currentValue) {
          const result = await connection.agent.request(methods.agent.session.setConfigOption, {
            sessionId: session.sessionId, configId: mode.id, value,
          });
          configOptions = result.configOptions;
        }
      }
      running.sessionId = session.sessionId;
      this.updateModels(running, configOptions);
    } catch (error) {
      if (this.running === running) this.dispose();
      throw sessionError(agent, error);
    } finally {
      clearTimeout(timeout);
    }
  }

  async prompt(text: string) {
    const running = this.running;
    if (!running?.sessionId) throw new Error('Connect to an assistant first.');
    if (running.prompting) throw new Error('An assistant turn is already running.');
    if (running.configuring) throw new Error('The assistant is changing models.');
    running.prompting = true;
    try {
      const result = await running.connection.agent.request(methods.agent.session.prompt, {
        sessionId: running.sessionId,
        prompt: [{ type: 'text', text }],
      });
      if (result.stopReason === 'max_tokens') throw new Error('The assistant reached its token limit.');
      if (result.stopReason === 'max_turn_requests') throw new Error('The assistant reached its turn limit.');
      if (result.stopReason === 'refusal') throw new Error('The assistant declined this request.');
    } catch (error) {
      if (running.cancellation && error instanceof RequestError && error.code === -32800) return;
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
    if (running?.child !== child || running.sessionId !== sessionId) return;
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
