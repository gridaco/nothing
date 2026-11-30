import {
  AssistantRuntimeProvider,
  ComposerPrimitive,
  MessagePartPrimitive,
  MessagePrimitive,
  ThreadPrimitive,
  useExternalStoreRuntime,
  type ThreadMessageLike,
} from '@assistant-ui/react';
import { MarkdownTextPrimitive } from '@assistant-ui/react-markdown';
import { ArrowUp, Square } from 'lucide';
import { createElement, useEffect, useRef, useState } from 'react';
import { createRoot } from 'react-dom/client';
import remarkGfm from 'remark-gfm';
import { ChevronDownIcon } from './elements/icons.tsx';
import { ModelPicker } from './elements/model-picker.tsx';
import { ReasoningPanel } from './elements/reasoning-panel.tsx';
import { ToolGroup } from './elements/tool-group.tsx';
import { assistantAgentIcons, assistantAgentNames, isAssistantAgent,
  type AssistantAgent, type AssistantAvailability, type AssistantBridge, type AssistantEvent, type AssistantModels,
} from './types.ts';

const agents = ['codex', 'claude'] as const;
const markdownPlugins = [remarkGfm];
const hiddenMarkdownElements = ['img'];

type Availability = { type: 'checking' } | { type: 'ready'; agents: AssistantAvailability[] }
  | { type: 'error'; message: string };
type ToolEvent = Extract<AssistantEvent, { type: 'tool' }>;
type Tool = ToolEvent & { interrupted?: boolean };
type Part = { type: 'text'; text: string } | { type: 'reasoning'; text: string }
  | { type: 'data'; name: 'acp-tools'; data: Tool[] };
type Message = { id: string; role: 'user' | 'assistant'; content: Part[] };
type Permission = Extract<AssistantEvent, { type: 'permission' }> & { responding?: boolean };

const convertMessage = (message: Message): ThreadMessageLike => message;

function ComposerIcon({ stop = false }: { stop?: boolean }) {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" fill={stop ? 'currentColor' : 'none'}
      stroke={stop ? 'none' : 'currentColor'} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      {(stop ? Square : ArrowUp).map(([tag, attributes], index) => createElement(tag, { ...attributes, key: index }))}
    </svg>
  );
}

function addUpdate(parts: Part[], event: Extract<AssistantEvent, { type: 'tool' | 'text' | 'thought' }>): Part[] {
  if (event.type === 'tool') {
    const index = parts.findIndex(part => part.type === 'data' && part.data.some(tool => tool.id === event.id));
    const group = parts[index];
    if (group?.type === 'data') {
      return parts.with(index, { ...group, data: group.data.map(tool => tool.id === event.id ? {
        ...tool, title: event.title ?? tool.title, kind: event.kind ?? tool.kind, status: event.status ?? tool.status,
      } : tool) });
    }
    const last = parts.at(-1);
    return last?.type === 'data'
      ? parts.with(-1, { ...last, data: [...last.data, event] })
      : [...parts, { type: 'data', name: 'acp-tools', data: [event] }];
  }
  const type = event.type === 'text' ? 'text' : 'reasoning';
  const last = parts.at(-1);
  return last?.type === type
    ? parts.with(-1, { type, text: last.text + event.text })
    : [...parts, { type, text: event.text }];
}

function AssistantTools({ tools }: { tools: Tool[] }) {
  const [open, setOpen] = useState(false);
  return <ToolGroup label={tools.length === 1 ? '1 tool call' : `${tools.length} tool calls`} open={open}
    onOpenChange={setOpen} tools={tools.map(tool => ({
      id: tool.id,
      name: tool.interrupted ? 'interrupted' : tool.kind && tool.kind !== 'other' ? tool.kind : 'tool',
      target: tool.title ?? 'Tool',
      state: tool.status === 'completed' ? 'done' : tool.interrupted || tool.status === 'failed' ? 'failed' : 'running',
    }))} />;
}

function AssistantPanel({ bridge }: { bridge: AssistantBridge }) {
  const [agent, setAgent] = useState<AssistantAgent>();
  const [availability, setAvailability] = useState<Availability>({ type: 'checking' });
  const [messages, setMessages] = useState<Message[]>([]);
  const [permissions, setPermissions] = useState<Permission[]>([]);
  const [error, setError] = useState('');
  const [models, setModels] = useState<AssistantModels | null>();
  const [phase, setPhase] = useState<'idle' | 'connecting' | 'running' | 'stopping' | 'choosing-agent' | 'models'>('idle');
  const modelPopover = useRef<HTMLDivElement>(null);
  const activeTurn = useRef<{ id: string; stopping: boolean } | null>(null);
  const lostSession = useRef(false);
  const isRunning = phase === 'connecting' || phase === 'running' || phase === 'stopping';
  const installed = (name: AssistantAgent) => availability.type === 'ready' &&
    availability.agents.some(info => info.agent === name && info.available);
  const canSend = !!agent && installed(agent) && phase === 'idle';
  const newChat = messages.length === 0;
  const unavailable = availability.type === 'ready' ? availability.agents.filter(info => !info.available) : [];
  const modelLabel = models?.options.find(model => model.id === models.selectedId)?.name
    ?? models?.selectedId ?? (models === null ? 'Default model' : 'Models');

  function report(failure: unknown) {
    setError(failure instanceof Error ? failure.message : String(failure));
  }

  useEffect(() => {
    let active = true;
    void bridge.setup().then(({ agents: found, preferredAgent }) => {
      if (!active) return;
      setAvailability({ type: 'ready', agents: found });
      const preferred = found.find(info => info.agent === preferredAgent && info.available);
      setAgent(preferred?.agent ?? found.find(info => info.available)?.agent ?? preferredAgent);
    }).catch(failure => {
      if (active) setAvailability({ type: 'error', message: failure instanceof Error ? failure.message : String(failure) });
    });
    return () => { active = false; };
  }, [bridge]);

  useEffect(() => bridge.subscribe(event => {
    switch (event.type) {
      case 'text':
      case 'thought':
      case 'tool': {
        const id = activeTurn.current?.id;
        if (id) setMessages(current => current.map(message => message.id === id
          ? { ...message, content: addUpdate(message.content, event) }
          : message));
        break;
      }
      case 'permission':
        setPermissions(current => [...current, event]);
        break;
      case 'permissionClosed':
        setPermissions(current => current.filter(permission => permission.requestId !== event.requestId));
        break;
      case 'models':
        setModels(event.models);
        break;
      case 'disconnected':
        lostSession.current = true;
        setModels(undefined);
        setPermissions([]);
        setError(event.message);
        break;
    }
  }), [bridge]);

  async function chooseAgent(nextAgent: string) {
    if (phase !== 'idle' || !newChat || !isAssistantAgent(nextAgent) || !installed(nextAgent)) return;
    setPhase('choosing-agent');
    try {
      await bridge.chooseAgent(nextAgent);
      setAgent(nextAgent);
      setModels(undefined);
      setError('');
    } catch (failure) {
      report(failure);
    } finally {
      setPhase('idle');
    }
  }

  async function loadModels() {
    if (!agent || !canSend || models !== undefined) return;
    setPhase('models');
    setError('');
    try {
      await bridge.start(agent);
    } catch (failure) {
      modelPopover.current?.hidePopover();
      report(failure);
    } finally {
      setPhase('idle');
    }
  }

  async function selectModel(id: string) {
    if (phase !== 'idle') return;
    modelPopover.current?.hidePopover();
    if (models?.selectedId === id) return;
    setPhase('models');
    setError('');
    try {
      await bridge.setModel(id);
    } catch (failure) {
      report(failure);
    } finally {
      setPhase('idle');
    }
  }

  async function respond(requestId: string, optionId: string) {
    const responding = (value: boolean) => setPermissions(current => current.map(permission => permission.requestId === requestId
      ? { ...permission, responding: value }
      : permission));
    responding(true);
    try {
      await bridge.respondToPermission(requestId, optionId);
    } catch (failure) {
      responding(false);
      report(failure);
    }
  }

  const runtime = useExternalStoreRuntime({
    messages,
    convertMessage,
    isRunning,
    isSendDisabled: !canSend,
    onNew: async message => {
      const text = message.content.flatMap(part => part.type === 'text' ? [part.text] : []).join('\n');
      if (!agent || !canSend || !text.trim() || activeTurn.current) return;
      const turn = { id: crypto.randomUUID(), stopping: false };
      activeTurn.current = turn;
      const fresh = lostSession.current;
      lostSession.current = false;
      setMessages(current => [
        ...(fresh ? [] : current),
        { id: crypto.randomUUID(), role: 'user', content: [{ type: 'text', text }] },
        { id: turn.id, role: 'assistant', content: [] },
      ]);
      setError('');
      setPhase('connecting');
      try {
        await bridge.start(agent);
        if (turn.stopping) return;
        setPhase('running');
        await bridge.prompt(text);
      } catch (failure) {
        if (!turn.stopping) report(failure);
      } finally {
        activeTurn.current = null;
        setMessages(current => current.flatMap(entry => {
          if (entry.id !== turn.id) return [entry];
          if (!entry.content.length) return [];
          return [{
            ...entry, content: entry.content.map(part => part.type === 'data' ? {
              ...part, data: part.data.map(tool => ({
                ...tool, interrupted: tool.status !== 'completed' && tool.status !== 'failed',
              })),
            } : part),
          }];
        }));
        setPermissions([]);
        setPhase('idle');
      }
    },
    onCancel: async () => {
      const turn = activeTurn.current;
      if (!turn || turn.stopping) return;
      turn.stopping = true;
      setPhase('stopping');
      try {
        await bridge.cancel();
      } catch (failure) {
        report(failure);
        if (activeTurn.current === turn) {
          turn.stopping = false;
          setPhase(phase);
        }
      }
    },
  });

  return (
    <AssistantRuntimeProvider runtime={runtime}>
      <ThreadPrimitive.Root className="assistant-thread">
        <ThreadPrimitive.Viewport className="assistant-transcript">
          <ThreadPrimitive.Messages>
            {({ message }) => (
              <MessagePrimitive.Root className="assistant-message" data-role="assistant-message" data-message-role={message.role}>
                <MessagePrimitive.Parts>
                  {({ part }) => {
                    if (part.type === 'text') return message.role === 'assistant'
                      ? <MarkdownTextPrimitive className="assistant-markdown" remarkPlugins={markdownPlugins}
                        skipHtml disallowedElements={hiddenMarkdownElements} />
                      : <p><MessagePartPrimitive.Text /></p>;
                    if (part.type === 'reasoning') return <ReasoningPanel text={part.text}
                      streaming={isRunning && part.status.type === 'running'} />;
                    if (part.type === 'data' && part.name === 'acp-tools') {
                      return <AssistantTools tools={part.data as Tool[]} />;
                    }
                    return null;
                  }}
                </MessagePrimitive.Parts>
              </MessagePrimitive.Root>
            )}
          </ThreadPrimitive.Messages>
        </ThreadPrimitive.Viewport>
        <footer className="assistant-footer">
          {permissions.map(permission => (
            <section className="assistant-permission" key={permission.requestId} data-role="assistant-permission" aria-label="Permission request">
              <p>{permission.toolTitle}</p>
              <div className="assistant-permission-actions">
                {permission.options.map(option => (
                  <button className="ui-button" data-variant="outline" type="button" key={option.id}
                    data-option-id={option.id} disabled={permission.responding || phase === 'stopping'}
                    onClick={() => void respond(permission.requestId, option.id)}>{option.label}</button>
                ))}
              </div>
            </section>
          ))}
          {error && <p className="assistant-error" role="alert" data-role="assistant-error">{error}</p>}
          {(availability.type !== 'ready' || !agents.some(installed)) && (
            <div className="assistant-agent-status" role="status" data-role="assistant-availability-status">
              {availability.type === 'checking' && <p>Checking for local agents…</p>}
              {availability.type === 'error' && <p>Could not check local agents. {availability.message}</p>}
              {unavailable.map(info => <p key={info.agent}>{info.reason}</p>)}
            </div>
          )}
          <ComposerPrimitive.Root className="assistant-composer">
            <ComposerPrimitive.Input data-role="assistant-input" aria-label="Message" rows={2}
              placeholder={agent ? `Work with ${assistantAgentNames[agent]}` : 'Message the agent'} />
            <div className="assistant-composer-actions">
              {newChat && agent && (
                <div className="assistant-agent-picker">
                  <img className="assistant-agent-symbol" src={assistantAgentIcons[agent]} width="16" height="16" alt="" />
                  <select className="ui-native-select" data-role="assistant-agent" aria-label="Agent"
                    value={agent} disabled={phase !== 'idle' || !agents.some(installed)}
                    onChange={event => void chooseAgent(event.currentTarget.value)}>
                    {agents.map(name => (
                      <option key={name} value={name} disabled={!installed(name)}>
                        {assistantAgentNames[name]}{!installed(name) && name !== agent ? ' (unavailable)' : ''}
                      </option>
                    ))}
                  </select>
                </div>
              )}
              {phase === 'connecting' && <span aria-live="polite">Connecting…</span>}
              {phase === 'stopping' && <span aria-live="polite">Stopping…</span>}
              <button type="button" className="ui-button assistant-model-trigger" data-role="assistant-model"
                aria-label={`Model: ${modelLabel}`} popoverTarget="assistant-models" disabled={!canSend}
                onClick={() => void loadModels()} title={modelLabel}>
                <span>{modelLabel}</span><ChevronDownIcon />
              </button>
              <div id="assistant-models" ref={modelPopover} popover="auto" className="assistant-model-popover"
                role="region" aria-label="Available models">
                {models ? <ModelPicker models={models.options} selectedId={models.selectedId}
                  onSelect={id => void selectModel(id)} /> : (
                  <p className="assistant-model-status" role="status">
                    {models === null ? 'This agent uses its default model.' : 'Loading models…'}
                  </p>
                )}
              </div>
              {isRunning ? (
                <ComposerPrimitive.Cancel className="ui-button assistant-submit" data-variant="default" data-role="assistant-stop"
                  aria-label="Stop" title="Stop" disabled={phase === 'stopping'}>
                  <ComposerIcon stop />
                </ComposerPrimitive.Cancel>
              ) : (
                <ComposerPrimitive.Send className="ui-button assistant-submit" data-variant="default" data-role="assistant-send"
                  aria-label="Send" title="Send">
                  <ComposerIcon />
                </ComposerPrimitive.Send>
              )}
            </div>
          </ComposerPrimitive.Root>
        </footer>
      </ThreadPrimitive.Root>
    </AssistantRuntimeProvider>
  );
}

export function mountAssistantPanel(root: HTMLElement, bridge: AssistantBridge): () => void {
  const panel = createRoot(root);
  panel.render(<AssistantPanel bridge={bridge} />);
  return () => panel.unmount();
}
