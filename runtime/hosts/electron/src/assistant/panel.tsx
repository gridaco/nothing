import {
  AttachmentPrimitive,
  AssistantRuntimeProvider,
  ComposerPrimitive,
  MessagePartPrimitive,
  MessagePrimitive,
  QueueItemPrimitive,
  ThreadPrimitive,
  useAuiState,
  useExternalStoreRuntime,
  type AppendMessage,
  type Attachment,
  type QueueItemState,
  type ThreadComposerRuntime,
  type ThreadMessageLike,
} from '@assistant-ui/react';
import { MarkdownTextPrimitive } from '@assistant-ui/react-markdown';
import { Archive, ArrowLeft, ArrowUp, CornerDownRight, File as FileIcon, Folder, Paperclip, Plus, RotateCcw, Square, Trash, X } from 'lucide';
import { createElement, useCallback, useEffect, useEffectEvent, useRef, useState, type DragEvent, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';
import remarkGfm from 'remark-gfm';
import type { AssistantChatEntry, AssistantProjectChats, AssistantChatMessage as Message, AssistantChatTool as Tool } from './chat-state.ts';
import { ChevronDownIcon } from './elements/icons.tsx';
import { ModelPicker } from './elements/model-picker.tsx';
import { ReasoningPanel } from './elements/reasoning-panel.tsx';
import { ToolGroup } from './elements/tool-group.tsx';
import { assistantAgentIcons, assistantAgentNames, editorCommentLabel, isAssistantAgent,
  type AssistantAgent, type AssistantAvailability, type AssistantBridge, type AssistantChatView,
  type AssistantFileReference, type AssistantQueuedMessage, type AssistantRendererEvent, type AssistantSetup, type EditorCommentContext,
} from './types.ts';

const agents = ['codex', 'claude'] as const;
const markdownPlugins = [remarkGfm];
const hiddenMarkdownElements = ['img'];

type Availability = { type: 'checking' } | { type: 'ready'; agents: AssistantAvailability[] }
  | { type: 'error'; message: string };
type ChatScreen = { kind: 'list' }
  | { kind: 'loading'; chatId: string }
  | { kind: 'failed'; chatId: string; error: string }
  | { kind: 'chat'; chatId: string; view: AssistantChatView };
type Operation = 'stop' | 'agent' | 'model';

const convertMessage = (message: Message): ThreadMessageLike => message;

function AssistantIcon({ nodes, filled = false }: { nodes: typeof ArrowUp; filled?: boolean }) {
  return (
    <svg viewBox="0 0 24 24" aria-hidden="true" fill={filled ? 'currentColor' : 'none'}
      stroke={filled ? 'none' : 'currentColor'} strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      {nodes.map(([tag, attributes], index) => createElement(tag, { ...attributes, key: index }))}
    </svg>
  );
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

function EditorContextChip({ context }: { context: EditorCommentContext }) {
  const label = editorCommentLabel(context);
  return <div className="assistant-editor-context" title={label} data-role="assistant-editor-context">
    <AssistantIcon nodes={Paperclip} />
    <span>{label}</span>
  </div>;
}

function FileReferenceChip({ reference, children }: { reference: AssistantFileReference; children?: ReactNode }) {
  return <div className="assistant-file-reference" title={reference.path}>
    <AssistantIcon nodes={reference.kind === 'folder' ? Folder : FileIcon} />
    <span>{reference.name}</span>
    {children}
  </div>;
}

function QueuedMessage({ message, canSteer, steering, locked }: {
  message: AssistantQueuedMessage;
  canSteer: boolean;
  steering: boolean;
  locked: boolean;
}) {
  const references = message.attachments.map(reference => reference.name);
  if (message.context) references.unshift(editorCommentLabel(message.context));
  const label = references.join(', ');

  return (
    <li className="assistant-queue-item" data-role="assistant-queue-item" data-queue-id={message.id}>
      <div className="assistant-queue-preview">
        {message.text ? <QueueItemPrimitive.Text title={message.text} /> : null}
        {label ? <span className="assistant-queue-references" title={label}>
          <AssistantIcon nodes={Paperclip} /><span>{label}</span>
        </span> : null}
      </div>
      {canSteer ? (
        <QueueItemPrimitive.Steer type="button" className="ui-button assistant-queue-steer" data-variant="ghost"
          data-role="assistant-queue-steer" disabled={locked}>
          <AssistantIcon nodes={CornerDownRight} />{steering ? 'Steering…' : 'Steer'}
        </QueueItemPrimitive.Steer>
      ) : null}
      <QueueItemPrimitive.Remove type="button" className="ui-button assistant-queue-remove" data-variant="ghost"
        data-role="assistant-queue-remove" aria-label="Remove queued message" title="Remove queued message" disabled={steering}>
        <AssistantIcon nodes={X} />
      </QueueItemPrimitive.Remove>
    </li>
  );
}

function ComposerAction({ running, queuePaused, stopping }: { running: boolean; queuePaused: boolean; stopping: boolean }) {
  const empty = useAuiState(state => state.composer.isEmpty);
  if (running && empty) {
    return (
      <ComposerPrimitive.Cancel className="ui-button assistant-submit" data-variant="default" data-role="assistant-stop"
        aria-label="Stop" title="Stop" disabled={stopping}>
        <AssistantIcon nodes={Square} filled />
      </ComposerPrimitive.Cancel>
    );
  }

  const label = running || queuePaused ? 'Queue message' : 'Send';
  return (
    <ComposerPrimitive.Send className="ui-button assistant-submit" data-variant="default" data-role="assistant-send"
      aria-label={label} title={label}>
      <AssistantIcon nodes={ArrowUp} />
    </ComposerPrimitive.Send>
  );
}

function fileReferences(attachments: readonly Attachment[] | undefined) {
  return attachments?.flatMap(attachment => (attachment.content ?? []).flatMap(part =>
    part.type === 'data' && part.name === 'nothing-file-reference' ? [part.data as AssistantFileReference] : [])) ?? [];
}

function addFileReferences(composer: ThreadComposerRuntime, references: readonly AssistantFileReference[]) {
  const existing = new Set(composer.getState().attachments.map(attachment => attachment.id));
  for (const reference of references) {
    if (existing.has(reference.path)) continue;
    existing.add(reference.path);
    void composer.addAttachment({ id: reference.path, name: reference.name, type: 'file',
      content: [{ type: 'data', name: 'nothing-file-reference', data: reference }] });
  }
}

function errorText(failure: unknown) {
  const message = failure instanceof Error ? failure.message : String(failure);
  return message.replace(/^Error invoking remote method 'nothing\.assistant\.request': Error: /, '');
}

function ChatList({
  chats, disabled, onOpen, onArchive, onDelete,
}: {
  chats: AssistantProjectChats;
  disabled: boolean;
  onOpen(chatId: string): void;
  onArchive(chatId: string, archived: boolean): void;
  onDelete(chatId: string): Promise<boolean>;
}) {
  const [confirmDelete, setConfirmDelete] = useState<string>();
  const recent = chats.chats.toSorted((a, b) => b.viewedAt - a.viewedAt);
  const current = recent.filter(chat => !chat.archived);
  const archived = recent.filter(chat => chat.archived);

  function row(chat: AssistantChatEntry) {
    const primary = chat.id === chats.primaryId;
    const archiveLabel = chat.archived ? 'Restore chat' : 'Archive chat';
    return (
      <li key={chat.id} className="assistant-chat-row" data-role="assistant-chat-row" data-chat-id={chat.id}
        data-primary={primary || undefined}>
        <button type="button" className="assistant-chat-open" data-role="assistant-open-chat"
          disabled={disabled} onClick={() => onOpen(chat.id)}>
          <img className="assistant-agent-symbol" src={assistantAgentIcons[chat.agent]} width={18} height={18} alt="" />
          <span>
            <strong title={chat.title}>{chat.title}</strong>
            <small>{assistantAgentNames[chat.agent]}{chat.unavailable ? ' · Unavailable' : primary ? ' · Receives editor comments' : ''}</small>
          </span>
        </button>
        <button type="button" className="ui-button assistant-chat-icon" data-variant="ghost"
          data-role={chat.archived ? 'assistant-restore-chat' : 'assistant-archive-chat'}
          aria-label={`${archiveLabel} ${chat.title}`} title={archiveLabel} disabled={disabled}
          onClick={() => onArchive(chat.id, !chat.archived)}>
          <AssistantIcon nodes={chat.archived ? RotateCcw : Archive} />
        </button>
        <button type="button" className="ui-button assistant-chat-icon" data-variant="ghost" data-role="assistant-delete-chat"
          aria-label={`Delete chat ${chat.title}`} title="Delete chat" disabled={disabled} onClick={() => setConfirmDelete(chat.id)}>
          <AssistantIcon nodes={Trash} />
        </button>
        {confirmDelete === chat.id ? (
          <div className="assistant-chat-delete">
            <p>Delete this chat?</p>
            <button type="button" className="ui-button" data-variant="secondary" disabled={disabled}
              onClick={() => setConfirmDelete(undefined)}>Cancel</button>
            <button type="button" className="ui-button assistant-chat-delete-button" data-variant="outline"
              data-role="assistant-confirm-delete" disabled={disabled}
              onClick={() => void onDelete(chat.id).then(deleted => { if (deleted) setConfirmDelete(undefined); })}>Delete</button>
          </div>
        ) : null}
      </li>
    );
  }

  return (
    <section className="assistant-chat-list" data-role="assistant-chat-list" aria-label="Project chats">
      {current.length ? <ul className="assistant-chat-rows">{current.map(row)}</ul> :
        <p className="assistant-chat-status">No active chats</p>}
      {archived.length ? (
        <details className="assistant-chat-archive">
          <summary>Archived chats</summary>
          <ul className="assistant-chat-rows">{archived.map(row)}</ul>
        </details>
      ) : null}
    </section>
  );
}

function AssistantPanel({ bridge }: { bridge: AssistantBridge }) {
  const [availability, setAvailability] = useState<Availability>({ type: 'checking' });
  const [chats, setChats] = useState<AssistantProjectChats>({ chats: [] });
  const [screen, setScreen] = useState<ChatScreen>({ kind: 'list' });
  const [managing, setManaging] = useState(false);
  const [manageError, setManageError] = useState('');
  const [storageError, setStorageError] = useState('');
  const [dropError, setDropError] = useState('');
  const [dropActive, setDropActive] = useState(false);
  const [pendingReferences, setPendingReferences] = useState(new Map<string, AssistantFileReference[]>());
  const dragDepth = useRef(0);
  const navigation = useRef(0);
  const management = useRef<Promise<boolean> | undefined>(undefined);
  const latestRoster = useRef(chats);
  const active = useRef(false);
  const setupRequest = useRef<Promise<AssistantSetup> | undefined>(undefined);
  const creatingChat = useRef<Promise<string | undefined> | undefined>(undefined);

  const handleEvent = useEffectEvent((event: AssistantRendererEvent) => {
    switch (event.type) {
      case 'availability':
        setAvailability({ type: 'ready', agents: event.setup.agents });
        break;
      case 'chats':
        latestRoster.current = event.chats;
        setChats(event.chats);
        break;
      case 'chatView':
        setScreen(current => current.kind === 'chat' && current.chatId === event.view.chat.id
          ? { ...current, view: event.view } : current);
        break;
      case 'storageError':
        setStorageError(event.message);
        break;
    }
  });

  async function openChat(chatId: string) {
    const request = ++navigation.current;
    setManageError('');
    setScreen({ kind: 'loading', chatId });
    try {
      const view = await bridge.viewChat(chatId);
      if (request === navigation.current) setScreen({ kind: 'chat', chatId, view });
    } catch (failure) {
      if (request === navigation.current) setScreen({ kind: 'failed', chatId, error: errorText(failure) });
    }
  }

  async function manage(action: () => Promise<void>) {
    if (management.current) return false;
    setManaging(true);
    setManageError('');
    const result = Promise.resolve().then(action).then(() => {
      return true;
    }).catch(failure => {
      setManageError(errorText(failure));
      return false;
    }).finally(() => {
      management.current = undefined;
      setManaging(false);
    });
    management.current = result;
    return result;
  }

  function createChat() {
    if (creatingChat.current) return creatingChat.current;
    let chatId: string | undefined;
    creatingChat.current = manage(async () => {
      const chat = await bridge.createChat();
      chatId = chat.id;
      if (active.current) await openChat(chat.id);
    }).then(() => chatId).finally(() => {
      creatingChat.current = undefined;
    });
    return creatingChat.current;
  }

  const enterProject = useEffectEvent((setup: AssistantSetup) => {
    const roster = setup.chats;
    setAvailability({ type: 'ready', agents: setup.agents });
    latestRoster.current = roster;
    setChats(roster);
    if (roster.primaryId) void openChat(roster.primaryId);
    else if (!roster.chats.length) void createChat();
  });
  useEffect(() => {
    active.current = true;
    const stop = bridge.subscribe(event => handleEvent(event));
    const request = bridge.setup();
    setupRequest.current = request;
    void request.then(setup => {
      if (active.current) enterProject(setup);
    }).catch(failure => {
      if (active.current) setAvailability({ type: 'error', message: errorText(failure) });
    });
    return () => {
      active.current = false;
      navigation.current++;
      stop();
    };
  }, [bridge]);

  const clearDrop = useCallback(() => {
    dragDepth.current = 0;
    setDropActive(false);
  }, []);

  useEffect(() => {
    window.addEventListener('blur', clearDrop);
    return () => window.removeEventListener('blur', clearDrop);
  }, [clearDrop]);

  function allowDrop(event: DragEvent<HTMLDivElement>) {
    if (!event.dataTransfer.types.includes('Files')) return false;
    event.preventDefault();
    event.dataTransfer.dropEffect = 'copy';
    setDropActive(true);
    return true;
  }

  function leaveDrop(event: DragEvent<HTMLDivElement>) {
    dragDepth.current = Math.max(0, dragDepth.current - 1);
    if (event.relatedTarget instanceof Node) {
      if (!event.currentTarget.contains(event.relatedTarget)) clearDrop();
    } else if (!dragDepth.current) clearDrop();
  }

  async function receiveDrop(event: DragEvent<HTMLDivElement>) {
    clearDrop();
    if (!event.dataTransfer.types.includes('Files')) return;
    event.preventDefault();
    event.stopPropagation();
    setDropError('');
    const files = Array.from(event.dataTransfer.files);
    const navigationAtDrop = navigation.current;
    const chatAtDrop = screen.kind === 'list' ? latestRoster.current.primaryId : screen.chatId;
    try {
      if (!files.length) throw new Error('Drop local files or folders from your file manager.');
      const { attachments, errors } = await bridge.resolveAttachments(files);
      if (!active.current) return;
      setDropError([...new Set(errors)].join(' '));
      if (!attachments.length) return;

      if (availability.type === 'checking') await setupRequest.current;
      if (management.current) await management.current;
      if (!active.current) return;
      const roster = latestRoster.current;
      const eligible = roster.chats.filter(chat => !chat.archived && !chat.unavailable);
      const target = eligible.find(chat => chat.id === chatAtDrop)
        ?? eligible.find(chat => chat.id === roster.primaryId)
        ?? eligible.toSorted((a, b) => b.viewedAt - a.viewedAt)[0];
      const chatId = target?.id ?? await createChat();
      if (!active.current || !chatId) return;
      const staged = await bridge.stageAttachments(chatId, attachments);
      if (!active.current) return;
      if (staged.length) {
        setPendingReferences(pending => new Map(pending).set(chatId, [...(pending.get(chatId) ?? []), ...staged]));
      }
      const alreadyOpening = (screen.kind === 'chat' || screen.kind === 'loading') && screen.chatId === chatId;
      if (target && !alreadyOpening && navigationAtDrop === navigation.current) void openChat(chatId);
    } catch (failure) {
      if (active.current) setDropError(errorText(failure));
    }
  }

  const onReferencesStaged = useCallback((chatId: string, staged: AssistantFileReference[]) => {
    setPendingReferences(pending => {
      const handled = new Set(staged);
      const remaining = pending.get(chatId)?.filter(reference => !handled.has(reference));
      const next = new Map(pending);
      if (remaining?.length) next.set(chatId, remaining);
      else next.delete(chatId);
      return next;
    });
  }, []);

  function back() {
    navigation.current++;
    setScreen({ kind: 'list' });
  }

  const title = screen.kind === 'chat' ? screen.view.chat.title
    : screen.kind === 'list' ? 'Chats' : chats.chats.find(chat => chat.id === screen.chatId)?.title ?? 'Chat';

  return (
    <div className="assistant-shell" onDragEnterCapture={event => {
      if (allowDrop(event)) dragDepth.current++;
    }} onDragOverCapture={allowDrop} onDragLeaveCapture={leaveDrop} onDragEndCapture={clearDrop}
      onDropCapture={event => void receiveDrop(event)}>
      <header className="assistant-header">
        {screen.kind === 'list' ? null : (
          <button type="button" className="ui-button assistant-chat-icon" data-variant="ghost" data-role="assistant-chat-back"
            aria-label="Back to chats" title="Back to chats" onClick={back}><AssistantIcon nodes={ArrowLeft} /></button>
        )}
        <h1 title={title}>{title}</h1>
        {screen.kind === 'list' ? (
          <button type="button" className="ui-button" data-variant="outline" data-role="assistant-new-chat"
            disabled={managing || availability.type !== 'ready'} onClick={() => void createChat()}>
            <AssistantIcon nodes={Plus} /> New chat
          </button>
        ) : null}
      </header>
      {storageError ? <p className="assistant-error assistant-global-error" role="alert">{storageError}</p> : null}
      {manageError ? <p className="assistant-error assistant-global-error" role="alert">{manageError}</p> : null}
      {dropError ? <p className="assistant-error assistant-global-error" role="alert">{dropError}</p> : null}
      {screen.kind === 'list' ? (
        availability.type === 'checking' ? <p className="assistant-chat-status" role="status">Loading chats…</p> :
          availability.type === 'error' ? <p className="assistant-error assistant-global-error" role="alert">{availability.message}</p> :
            <ChatList chats={chats} disabled={managing} onOpen={id => void openChat(id)}
              onArchive={(id, archived) => void manage(() => bridge.archiveChat(id, archived))}
              onDelete={id => manage(() => bridge.deleteChat(id))} />
      ) : screen.kind === 'loading' ? (
        <p className="assistant-chat-status" role="status">Loading chat…</p>
      ) : screen.kind === 'failed' ? (
        <div className="assistant-chat-status">
          <p className="assistant-error" role="alert">{screen.error}</p>
          <button type="button" className="ui-button" data-variant="outline" onClick={() => void openChat(screen.chatId)}>Retry</button>
        </div>
      ) : screen.view.chat.unavailable ? (
        <div className="assistant-chat-status" data-role="assistant-chat-unavailable" role="status">
          <strong>Chat unavailable</strong>
          <p>The agent no longer has this chat.</p>
        </div>
      ) : (
        <ChatThread key={screen.chatId} bridge={bridge} availability={availability} view={screen.view}
          pendingReferences={pendingReferences.get(screen.chatId)} onReferencesStaged={onReferencesStaged} />
      )}
      {dropActive ? (
        <div className="assistant-dropzone" data-active="true" role="status">
          <div className="assistant-dropzone-label"><AssistantIcon nodes={Paperclip} />Drop files or folders to attach</div>
        </div>
      ) : null}
    </div>
  );
}

function ChatThread({ bridge, availability, view, pendingReferences, onReferencesStaged }: {
  bridge: AssistantBridge;
  availability: Availability;
  view: AssistantChatView;
  pendingReferences?: AssistantFileReference[];
  onReferencesStaged(chatId: string, staged: AssistantFileReference[]): void;
}) {
  const { chat, messages, models, permissions, running, activeTurnId, queue, queuePaused, canSteer, steeringId } = view;
  const { id: chatId, agent } = chat;
  const [error, setError] = useState('');
  const [responding, setResponding] = useState<string>();
  const [operation, setOperation] = useState<Operation>();
  const [pendingSends, setPendingSends] = useState(0);
  const working = useRef(false);
  const modelPopover = useRef<HTMLDivElement>(null);
  const draftAtOpen = useRef({ text: chat.draft, references: chat.draftAttachments ?? [] });
  const submittingDraft = useRef(false);
  const connecting = pendingSends > 0 && !running && !queuePaused;
  const isRunning = running || connecting || operation === 'stop';
  const installed = (name: AssistantAgent) => availability.type === 'ready' &&
    availability.agents.some(info => info.agent === name && info.available);
  const canSend = installed(agent) && !chat.archived && !operation;
  const canConfigure = canSend && !isRunning;
  const newChat = !chat.archived && !chat.sessionId && !messages.length;
  const unavailable = availability.type === 'ready' ? availability.agents.filter(info => !info.available) : [];
  const modelLabel = models?.options.find(model => model.id === models.selectedId)?.name
    ?? models?.selectedId ?? (models === null ? 'Default model' : 'Models');

  async function perform(kind: Operation, action: () => Promise<void>) {
    if (working.current) return;
    working.current = true;
    setOperation(kind);
    setError('');
    try {
      await action();
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      working.current = false;
      setOperation(undefined);
    }
  }

  function chooseAgent(next: string) {
    if (!newChat || !isAssistantAgent(next) || !installed(next)) return;
    void perform('agent', () => bridge.chooseAgent(chatId, next));
  }

  function loadModels() {
    if (!canConfigure || models !== undefined) return;
    void perform('model', async () => {
      try {
        await bridge.start(chatId);
      } catch (failure) {
        modelPopover.current?.hidePopover();
        throw failure;
      }
    });
  }

  function selectModel(id: string) {
    modelPopover.current?.hidePopover();
    if (models?.selectedId === id) return;
    void perform('model', () => bridge.setModel(chatId, id));
  }

  async function respond(requestId: string, optionId: string) {
    setResponding(requestId);
    try {
      await bridge.respondToPermission(chatId, requestId, optionId);
    } catch (failure) {
      setError(errorText(failure));
    } finally {
      setResponding(undefined);
    }
  }

  async function submit(message: AppendMessage) {
    const text = message.content.flatMap(part => part.type === 'text' ? [part.text] : []).join('\n');
    const references = fileReferences(message.attachments);
    if (!text.trim() && !references.length) return;
    submittingDraft.current = true;
    setError('');
    setPendingSends(count => count + 1);
    try {
      await bridge.prompt(chatId, text, references);
    } catch (failure) {
      if (!composer.getState().text) composer.setText(text);
      addFileReferences(composer, references);
      setError(errorText(failure));
    } finally {
      setPendingSends(count => count - 1);
    }
  }

  function queueCommand(action: () => Promise<void>) {
    setError('');
    void action().catch(failure => setError(errorText(failure)));
  }

  const queueItems = queue.map((item): QueueItemState => ({
    id: item.id, prompt: item.text, parts: item.text ? [{ type: 'text', text: item.text }] : [],
  }));
  const runtime = useExternalStoreRuntime({
    messages,
    convertMessage,
    isRunning,
    isSendDisabled: !canSend,
    onNew: submit,
    queue: chat.archived ? undefined : {
      items: queueItems,
      steerItems: [],
      enqueue: submit,
      // The runtime also calls steer for plain mid-turn sends. Only the row's action opts in to live steering.
      steer: submit,
      move(id, placement) {
        if (placement.lane === 'steer' && activeTurnId)
          queueCommand(() => bridge.steerQueued(chatId, id, activeTurnId));
      },
      remove: id => queueCommand(() => bridge.removeQueued(chatId, id)),
      edit() {},
    },
    onCancel: () => perform('stop', () => bridge.cancel(chatId)),
  });

  const composer = runtime.thread.composer;
  useEffect(() => {
    const initial = draftAtOpen.current;
    composer.setText(initial.text);
    addFileReferences(composer, initial.references);
    let draft = initial.text;
    let scheduled = false;
    return composer.subscribe(() => {
      if (scheduled) return;
      scheduled = true;
      // assistant-ui detaches a sent draft before dispatching it to the queue adapter.
      queueMicrotask(() => {
        scheduled = false;
        const submitted = submittingDraft.current;
        submittingDraft.current = false;
        const next = composer.getState().text;
        if (next === draft) return;
        draft = next;
        if (submitted && !next) return;
        void bridge.saveDraft(chatId, next)
          .catch(() => setError('Could not save the chat draft.'));
      });
    });
  }, [bridge, chatId, composer]);

  useEffect(() => {
    if (!pendingReferences?.length || chat.archived) return;
    addFileReferences(composer, pendingReferences);
    onReferencesStaged(chatId, pendingReferences);
  }, [chat.archived, chatId, composer, onReferencesStaged, pendingReferences]);

  return (
    <AssistantRuntimeProvider runtime={runtime}>
      <ThreadPrimitive.Root className="assistant-thread" data-role="assistant-chat" data-chat-id={chatId}>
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
                    if (part.type === 'data' && part.name === 'nothing-editor-context') {
                      return <EditorContextChip context={part.data as EditorCommentContext} />;
                    }
                    if (part.type === 'data' && part.name === 'nothing-file-reference') {
                      return <FileReferenceChip reference={part.data as AssistantFileReference} />;
                    }
                    if (part.type === 'data' && part.name === 'acp-attachment') {
                      const attachment = part.data as { name: string; uri?: string };
                      return <span className="assistant-editor-context" title={attachment.uri}>
                        <AssistantIcon nodes={Paperclip} /><span>{attachment.name}</span>
                      </span>;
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
                    data-option-id={option.id} disabled={responding === permission.requestId || operation === 'stop'}
                    onClick={() => void respond(permission.requestId, option.id)}>{option.label}</button>
                ))}
              </div>
            </section>
          ))}
          {error || view.error ? <p className="assistant-error" role="alert" data-role="assistant-error">{error || view.error}</p> : null}
          {chat.archived ? <p className="assistant-agent-status">Restore this chat from the chat list to send messages.</p> : null}
          {(availability.type !== 'ready' || !installed(agent)) && (
            <div className="assistant-agent-status" role="status" data-role="assistant-availability-status">
              {availability.type === 'checking' && <p>Checking for local agents…</p>}
              {availability.type === 'error' && <p>Could not check local agents. {availability.message}</p>}
              {unavailable.map(info => <p key={info.agent}>{info.reason}</p>)}
            </div>
          )}
          <ComposerPrimitive.Root className="assistant-composer">
            {queue.length > 0 && !chat.archived ? (
              <section className="assistant-queue" data-role="assistant-queue" aria-label="Message queue">
                <div className="assistant-queue-header">
                  <span role="status">{queuePaused ? 'Queue paused' : 'Queued'}</span>
                  {queuePaused ? (
                    <button type="button" className="ui-button" data-variant="ghost" data-role="assistant-queue-resume"
                      disabled={!canSend || isRunning || !!steeringId}
                      onClick={() => queueCommand(() => bridge.resumeQueue(chatId))}>Resume</button>
                  ) : null}
                </div>
                <ol className="assistant-queue-items">
                  <ComposerPrimitive.Queue>
                    {({ queueItem }) => {
                      const entry = queue.find(message => message.id === queueItem.id);
                      return entry ? <QueuedMessage message={entry} canSteer={canSteer || steeringId === entry.id}
                        steering={steeringId === entry.id} locked={!canSend || !!steeringId} /> : null;
                    }}
                  </ComposerPrimitive.Queue>
                </ol>
              </section>
            ) : null}
            <div className="assistant-file-reference-list" role="group" aria-label="Attachments">
              <ComposerPrimitive.Attachments>
                {({ attachment }) => fileReferences([attachment]).map(reference => (
                  <FileReferenceChip key={reference.path} reference={reference}>
                    {chat.archived ? null : <AttachmentPrimitive.Remove type="button" aria-label={`Remove ${reference.name}`}
                      onClick={() => void bridge.removeDraftAttachment(chatId, reference.path).catch(failure => {
                        addFileReferences(composer, [reference]);
                        setError(errorText(failure));
                      })}>
                      <AssistantIcon nodes={X} />
                    </AttachmentPrimitive.Remove>}
                  </FileReferenceChip>
                ))}
              </ComposerPrimitive.Attachments>
            </div>
            <ComposerPrimitive.Input data-role="assistant-input" aria-label="Message" rows={2} readOnly={chat.archived}
                placeholder={`Work with ${assistantAgentNames[agent]}`} />
            <div className="assistant-composer-actions">
              {newChat && (
                <div className="assistant-agent-picker">
                  <img className="assistant-agent-symbol" src={assistantAgentIcons[agent]} width="16" height="16" alt="" />
                  <select className="ui-native-select" data-role="assistant-agent" aria-label="Agent"
                    value={agent} disabled={isRunning || queue.length > 0 || !!operation || !agents.some(installed)}
                    onChange={event => chooseAgent(event.currentTarget.value)}>
                    {agents.map(name => (
                      <option key={name} value={name} disabled={!installed(name)}>
                        {assistantAgentNames[name]}{!installed(name) && name !== agent ? ' (unavailable)' : ''}
                      </option>
                    ))}
                  </select>
                </div>
              )}
              {connecting ? <span aria-live="polite">Connecting…</span> : null}
              {operation === 'stop' ? <span aria-live="polite">Stopping…</span> : null}
              <button type="button" className="ui-button assistant-model-trigger" data-role="assistant-model"
                aria-label={`Model: ${modelLabel}`} popoverTarget="assistant-models" disabled={!canConfigure}
                onClick={loadModels} title={modelLabel}>
                <span>{modelLabel}</span><ChevronDownIcon />
              </button>
              <div id="assistant-models" ref={modelPopover} popover="auto" className="assistant-model-popover"
                role="region" aria-label="Available models">
                {models ? <ModelPicker models={models.options} selectedId={models.selectedId}
                  onSelect={selectModel} /> : (
                  <p className="assistant-model-status" role="status">
                    {models === null ? 'This agent uses its default model.' : 'Loading models…'}
                  </p>
                )}
              </div>
              <ComposerAction running={isRunning} queuePaused={queuePaused} stopping={operation === 'stop'} />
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
