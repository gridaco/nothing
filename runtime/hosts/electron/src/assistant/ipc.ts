import { randomUUID } from 'node:crypto';
import type { WebContents } from 'electron';
import { assistantChatTitle, assistantPrimaryChatId, type AssistantChatEntry, type AssistantChatMessage, type AssistantChatPart,
  type AssistantProjectChats } from './chat-state.ts';
import type { AssistantChatStore } from './chat-store.ts';
import { readEditorComment } from './editor-comment.ts';
import { readFileReferences, resolveFileReferences } from './file-reference.ts';
import { AssistantSession, availableAgents, MissingAssistantSessionError } from './session.ts';
import { isAssistantAgent, type AssistantAgent, type AssistantChatView, type AssistantEvent, type AssistantRendererEvent,
  type AssistantQueuedMessage, type AssistantRequest, type EditorComment, type AssistantFileReference } from './types.ts';

type PendingPrompt = Omit<AssistantQueuedMessage, 'context'> & { comment?: EditorComment };

interface ActiveTurn {
  id: string;
  stopped: boolean;
  responses: AssistantChatMessage[];
  awaitingAdmission?: PendingPrompt;
}

interface OpenChat {
  state: Omit<AssistantChatView, 'chat' | 'queue' | 'running' | 'activeTurnId' | 'canSteer' | 'steeringId'>;
  pending: PendingPrompt[];
  turn?: ActiveTurn;
  steeringId?: string;
  connection?: { session: AssistantSession; started: Promise<string> };
  update?: NodeJS.Timeout;
}

function appendUpdate(turn: ActiveTurn, event: Extract<AssistantEvent, { type: 'text' | 'thought' | 'tool' }>) {
  const response = turn.responses.at(-1);
  if (!response) return;
  const parts = response.content;
  if (event.type === 'tool') {
    for (const reply of turn.responses) {
      for (const part of reply.content) {
        if (part.type !== 'data' || part.name !== 'acp-tools') continue;
        const tool = part.data.find(item => item.id === event.id);
        if (!tool) continue;
        if (event.title !== undefined) tool.title = event.title;
        if (event.kind !== undefined) tool.kind = event.kind;
        if (event.status !== undefined) tool.status = event.status;
        return;
      }
    }
    const last = parts.at(-1);
    if (last?.type === 'data' && last.name === 'acp-tools') last.data.push(event);
    else parts.push({ type: 'data', name: 'acp-tools', data: [event] });
    return;
  }
  const type = event.type === 'text' ? 'text' : 'reasoning';
  const last = parts.at(-1);
  if (last?.type === type) last.text += event.text;
  else parts.push({ type, text: event.text });
}

function userMessage({ id, text, comment, attachments }: PendingPrompt): AssistantChatMessage {
  const content: AssistantChatPart[] = text ? [{ type: 'text', text }] : [];
  if (comment) content.push({ type: 'data', name: 'nothing-editor-context', data: comment.context });
  for (const data of attachments) content.push({ type: 'data', name: 'nothing-file-reference', data });
  return { id, role: 'user', content };
}

function message(error: unknown) { return error instanceof Error ? error.message : String(error); }

export function bindAssistant(contents: WebContents, rendererURL: string, directory: string, preference: {
  preferredAgent(): AssistantAgent;
  chooseAgent(agent: AssistantAgent): void;
}, store: AssistantChatStore, cliExecutable?: string) {
  let chats: AssistantProjectChats;
  let loadError: Error | undefined;
  try {
    chats = store.load();
  } catch (error) {
    loadError = error instanceof Error ? error : new Error(String(error));
    chats = { chats: [] };
  }
  const opened = new Map<string, OpenChat>();
  const deleting = new Set<string>();
  let closed = false;
  let unsaved = false;
  let draftSave: NodeJS.Timeout | undefined;

  function send(event: AssistantRendererEvent) {
    if (!closed && !contents.isDestroyed() && contents.getURL() === rendererURL)
      contents.send('nothing.assistant.event', event);
  }

  function save() {
    clearTimeout(draftSave);
    draftSave = undefined;
    if (!unsaved) return;
    try {
      store.save(chats);
      unsaved = false;
    } catch (error) {
      console.warn('Could not save the project chat list.', error);
      send({ type: 'storageError', message: 'Could not save the project chat list.' });
    }
  }

  function replace(next: AssistantProjectChats, draftOnly = false) {
    chats = next;
    unsaved = true;
    if (draftOnly) {
      draftSave ??= setTimeout(save, 200);
    } else {
      save();
      send({ type: 'chats', chats });
    }
  }

  function updateChat(id: string, change: Partial<AssistantChatEntry>, draftOnly = false) {
    replace({ ...chats, chats: chats.chats.map(chat => chat.id === id ? { ...chat, ...change } : chat) }, draftOnly);
  }

  function entry(id: string) {
    const chat = chats.chats.find(chat => chat.id === id);
    if (!chat) throw new Error('This project chat no longer exists.');
    if (deleting.has(id)) throw new Error('This chat is being deleted.');
    return chat;
  }

  function openChat(id: string) {
    let chat = opened.get(id);
    if (!chat) {
      chat = { state: { messages: [], permissions: [], queuePaused: false }, pending: [] };
      opened.set(id, chat);
    }
    return chat;
  }

  function canSteer(open: OpenChat) {
    return !!open.turn?.responses.length && !open.turn.stopped && !!open.connection?.session.canSteer;
  }

  function view(id: string, open: OpenChat): AssistantChatView {
    return { chat: entry(id), ...open.state, running: !!open.turn, activeTurnId: open.turn?.id, canSteer: canSteer(open),
      steeringId: open.steeringId,
      queue: open.pending.map(({ id, text, attachments, comment }) => ({ id, text, attachments, context: comment?.context })) };
  }

  function publish(id: string, open: OpenChat, soon = false) {
    if (soon) {
      open.update ??= setTimeout(() => publish(id, open), 32);
      return;
    }
    clearTimeout(open.update);
    open.update = undefined;
    if (opened.get(id) === open && !deleting.has(id)) send({ type: 'chatView', view: view(id, open) });
  }

  function discard(id: string) {
    const open = opened.get(id);
    opened.delete(id);
    clearTimeout(open?.update);
    open?.connection?.session.dispose();
  }

  function releaseConnections(keepPending = false) {
    for (const [id, open] of [...opened]) {
      discard(id);
      const awaiting = open.turn?.awaitingAdmission;
      if (keepPending && (awaiting || open.pending.length)) {
        const next = openChat(id);
        next.pending = awaiting ? [awaiting, ...open.pending] : open.pending;
        next.state.queuePaused = true;
      }
    }
    save();
  }

  function connect(chat: AssistantChatEntry, open: OpenChat) {
    if (chat.unavailable) throw new Error('This chat is unavailable. The agent could not find its session.');
    if (open.connection) return open.connection;
    const { id } = chat;
    open.state.error = undefined;
    const session = new AssistantSession(directory, event => {
      if (opened.get(id) !== open || open.connection?.session !== session) return;
      switch (event.type) {
        case 'models': open.state.models = event.models; break;
        case 'permission': open.state.permissions.push(event); break;
        case 'permissionClosed': open.state.permissions = open.state.permissions.filter(option => option.requestId !== event.requestId); break;
        case 'disconnected':
          open.connection = undefined;
          open.state.models = undefined;
          open.state.permissions = [];
          if (open.pending.length) open.state.queuePaused = true;
          open.state.error = event.message;
          break;
        default: if (open.turn) appendUpdate(open.turn, event);
      }
      publish(id, open, true);
    }, cliExecutable);
    const started = session.start(chat.agent, chat.sessionId).then(({ sessionId, messages }) => {
      if (opened.get(id) !== open || open.connection?.session !== session) throw new Error('Assistant connection closed.');
      open.state.messages = messages;
      publish(id, open);
      return sessionId;
    }).catch(error => {
      if (opened.get(id) === open && open.connection?.session === session) {
        open.connection = undefined;
        open.state.error = message(error);
        if (error instanceof MissingAssistantSessionError)
          updateList(chats.chats.map(chat => chat.id === id ? { ...chat, unavailable: true } : chat));
        publish(id, open);
      }
      throw error;
    });
    open.connection = { session, started };
    return open.connection;
  }

  function requireActive(chat: AssistantChatEntry) {
    if (chat.archived) throw new Error('Restore this chat before sending a message.');
    if (chat.unavailable) throw new Error('This chat is unavailable. The agent could not find its session.');
  }

  function clearSubmittedDraft(id: string, { text, attachments, comment }: PendingPrompt) {
    if (comment) return;
    const current = entry(id);
    const submittedPaths = new Set(attachments.map(attachment => attachment.path));
    const remaining = current.draftAttachments?.filter(attachment => !submittedPaths.has(attachment.path));
    updateChat(id, { draft: current.draft === text ? '' : current.draft,
      draftAttachments: remaining?.length ? remaining : undefined }, true);
  }

  function beginResponse(open: OpenChat, turn: ActiveTurn) {
    const response: AssistantChatMessage = { id: randomUUID(), role: 'assistant', content: [] };
    turn.responses.push(response);
    open.state.messages.push(response);
  }

  async function turn(chat: AssistantChatEntry, open: OpenChat, prompt: PendingPrompt, fromQueue: boolean) {
    const { id } = chat;
    const { text, comment, attachments } = prompt;
    const active: ActiveTurn = { id: prompt.id, stopped: false, responses: [], awaitingAdmission: fromQueue ? prompt : undefined };
    open.turn = active;
    open.state.error = undefined;
    publish(id, open);

    function finished(cancelled: boolean, error?: unknown) {
      if (opened.get(id) !== open || open.turn !== active) return;
      const pause = active.stopped || cancelled || error !== undefined;
      if (error !== undefined && !active.stopped) open.state.error = message(error);
      for (const response of active.responses) {
        if (!response.content.length) {
          const index = open.state.messages.indexOf(response);
          if (index >= 0) open.state.messages.splice(index, 1);
        }
        for (const part of response.content) {
          if (part.type !== 'data' || part.name !== 'acp-tools') continue;
          for (const tool of part.data) tool.interrupted = tool.status !== 'completed' && tool.status !== 'failed';
        }
      }
      open.state.permissions = [];
      open.turn = undefined;
      if (pause && open.pending.length) open.state.queuePaused = true;
      publish(id, open);
      if (!pause) drain(id, open);
    }

    let reply: ReturnType<AssistantSession['prompt']>;
    try {
      const { session, started } = connect(chat, open);
      const sessionId = await started;
      if (opened.get(id) !== open || open.connection?.session !== session) throw new Error('The Assistant disconnected.');
      if (active.stopped) throw new Error('The Assistant stopped before sending the message.');
      reply = session.prompt(text, comment, attachments);
      active.awaitingAdmission = undefined;
      if (!fromQueue) clearSubmittedDraft(id, prompt);
      // Some adapters persist a new session only after receiving its first prompt.
      if (chat.sessionId !== sessionId) updateChat(id, { sessionId, title: assistantChatTitle(text.trim() || attachments[0]?.name || '') });
      preference.chooseAgent(chat.agent);
      open.state.messages.push(userMessage(prompt));
      beginResponse(open, active);
      publish(id, open);
    } catch (error) {
      finished(false, error);
      throw error;
    }
    void reply.then(reason => finished(reason === 'cancelled'), error => finished(false, error));
  }

  function drain(id: string, open: OpenChat) {
    if (closed || opened.get(id) !== open || open.turn || open.steeringId || open.state.queuePaused || deleting.has(id)) return;
    const chat = entry(id);
    if (chat.archived || chat.unavailable) return;
    const next = open.pending.shift();
    if (!next) return;
    void turn(chat, open, next, true).catch(() => {
      if (opened.get(id) !== open) return;
      open.pending.unshift(next);
      open.state.queuePaused = true;
      publish(id, open);
    });
  }

  async function submit(chat: AssistantChatEntry, text: string, attachments: AssistantFileReference[], comment?: EditorComment) {
    requireActive(chat);
    const open = openChat(chat.id);
    const prompt = { id: randomUUID(), text, attachments, comment };
    if (!open.turn && !open.steeringId && !open.pending.length) {
      await turn(chat, open, prompt, false);
      return;
    }
    open.pending.push(prompt);
    if (open.turn?.stopped) open.state.queuePaused = true;
    clearSubmittedDraft(chat.id, prompt);
    publish(chat.id, open);
    drain(chat.id, open);
  }

  async function steer(chat: AssistantChatEntry, open: OpenChat, prompt: PendingPrompt, turnId: string) {
    const id = chat.id;
    requireActive(chat);
    const { turn: active, connection } = open;
    // A different queued turn may already be running by the time the click arrives.
    if (!active || active.id !== turnId || !connection || !canSteer(open)) return;
    if (open.steeringId) throw new Error('A message is already steering this reply.');
    open.steeringId = prompt.id;
    open.state.error = undefined;
    publish(id, open);
    try {
      const outcome = await connection.session.steer(prompt.text, prompt.comment, prompt.attachments);
      if (opened.get(id) !== open || outcome === 'promptRequired') return;
      open.pending = open.pending.filter(item => item !== prompt);
      open.state.messages.push(userMessage(prompt));
      if (open.turn === active) beginResponse(open, active);
    } catch (error) {
      // A failed request can have an unknown delivery outcome. Require a deliberate retry.
      open.state.queuePaused = true;
      open.state.error = message(error);
      throw error;
    } finally {
      open.steeringId = undefined;
      if (!open.pending.length) open.state.queuePaused = false;
      publish(id, open);
      drain(id, open);
    }
  }

  function setup() { return { agents: availableAgents(), preferredAgent: preference.preferredAgent(), chats }; }

  function updateList(list: AssistantChatEntry[]) {
    replace({ chats: list, primaryId: assistantPrimaryChatId(list, chats.primaryId) });
  }

  contents.on('did-navigate', () => releaseConnections(true));
  contents.on('render-process-gone', () => releaseConnections(true));
  contents.once('destroyed', () => releaseConnections());
  contents.ipc.handle('nothing.assistant.request', async (event, request: AssistantRequest) => {
    if (closed || !event.senderFrame || event.senderFrame !== contents.mainFrame || event.senderFrame.url !== rendererURL)
      throw new Error('Unknown assistant launcher');
    if (loadError) throw loadError;

    switch (request?.type) {
      case 'available': return setup();
      case 'resolveAttachments': return resolveFileReferences(request.paths);
      case 'createChat': {
        const preferred = preference.preferredAgent();
        const available = availableAgents().filter(option => option.available);
        const agent = request.agent ?? (available.some(option => option.agent === preferred) ? preferred : available[0]?.agent ?? preferred);
        if (!isAssistantAgent(agent)) throw new Error('Unknown assistant');
        const chat: AssistantChatEntry = { id: randomUUID(), agent, title: 'New chat', draft: '', viewedAt: 0 };
        replace({ ...chats, chats: [chat, ...chats.chats] });
        return chat;
      }
      case 'viewChat': {
        const chat = entry(request.chatId);
        if (!chat.archived && !chat.unavailable && chats.primaryId !== chat.id) {
          const viewedAt = Math.max(Date.now(), ...chats.chats.map(item => item.viewedAt + 1));
          replace({ primaryId: chat.id, chats: chats.chats.map(item => item.id === chat.id ? { ...item, viewedAt } : item) });
        }
        const open = openChat(chat.id);
        try {
          if (open.connection) await open.connection.started;
          else if (chat.sessionId && !chat.unavailable) await connect(chat, open).started;
        } catch (error) { open.state.error = message(error); }
        return view(chat.id, open);
      }
      case 'archiveChat': {
        const chat = entry(request.chatId);
        if (typeof request.archived !== 'boolean') throw new Error('Invalid archive state.');
        const open = opened.get(chat.id);
        if (request.archived && open?.pending.length) open.state.queuePaused = true;
        updateList(chats.chats.map(item => item.id === chat.id ? { ...item, archived: request.archived } : item));
        if (open) publish(chat.id, open);
        return;
      }
      case 'deleteChat': {
        const chat = entry(request.chatId);
        const open = opened.get(chat.id);
        if (open?.turn || open?.steeringId) throw new Error('Stop the current reply before deleting this chat.');
        deleting.add(chat.id);
        try {
          if (chat.sessionId && !chat.unavailable) {
            const connection = open?.connection;
            const session = connection?.session ?? new AssistantSession(directory, () => {}, cliExecutable);
            try {
              await connection?.started;
              const deleted = await session.deleteSession(chat.agent, chat.sessionId);
              if (!deleted) throw new Error('This adapter does not support deleting saved chats.');
            } catch (error) {
              if (!(error instanceof MissingAssistantSessionError)) throw error;
            } finally { if (!connection) session.dispose(); }
          }
          discard(chat.id);
          updateList(chats.chats.filter(item => item.id !== chat.id));
        } finally { deleting.delete(chat.id); }
        return;
      }
      case 'stageAttachments': {
        const chat = entry(request.chatId);
        if (chat.archived || chat.unavailable) throw new Error('Open an active chat to attach files.');
        const attachments = readFileReferences(request.attachments);
        const staged = new Map(chat.draftAttachments?.map(ref => [ref.path, ref]));
        const added: AssistantFileReference[] = [];
        for (const ref of attachments) {
          if (staged.has(ref.path)) continue;
          staged.set(ref.path, ref);
          added.push(ref);
        }
        if (added.length) updateChat(chat.id, { draftAttachments: [...staged.values()] }, true);
        return added;
      }
      case 'removeDraftAttachment': {
        const chat = entry(request.chatId);
        const remaining = chat.draftAttachments?.filter(ref => ref.path !== request.path);
        if (remaining?.length !== chat.draftAttachments?.length)
          updateChat(chat.id, { draftAttachments: remaining?.length ? remaining : undefined }, true);
        return;
      }
      case 'saveDraft': {
        const chat = entry(request.chatId);
        if (typeof request.draft !== 'string') throw new Error('Invalid chat draft.');
        if (request.draft !== chat.draft) updateChat(chat.id, { draft: request.draft }, true);
        return;
      }
      case 'chooseAgent': {
        const chat = entry(request.chatId);
        if (!isAssistantAgent(request.agent)) throw new Error('Unknown assistant');
        const open = opened.get(chat.id);
        if (chat.sessionId || open?.turn || open?.pending.length) throw new Error('The chat already has an agent.');
        if (request.agent !== chat.agent) {
          discard(chat.id);
          updateChat(chat.id, { agent: request.agent });
          publish(chat.id, openChat(chat.id));
        }
        preference.chooseAgent(request.agent);
        return;
      }
      case 'start': {
        const chat = entry(request.chatId);
        await connect(chat, openChat(chat.id)).started;
        return;
      }
      case 'prompt': {
        const chat = entry(request.chatId);
        const attachments = request.attachments === undefined ? [] : readFileReferences(request.attachments);
        if (typeof request.text !== 'string' || (!request.text.trim() && !attachments.length)) throw new Error('Enter a message.');
        try { await submit(chat, request.text, attachments); } catch (error) {
          const current = chats.chats.find(item => item.id === chat.id);
          if (current && !closed) {
            const drafts = new Map(attachments.map(attachment => [attachment.path, attachment]));
            for (const attachment of current.draftAttachments ?? []) drafts.set(attachment.path, attachment);
            updateChat(chat.id, { draft: current.draft || request.text,
              draftAttachments: drafts.size ? [...drafts.values()] : undefined }, true);
          }
          throw error;
        }
        return;
      }
      case 'removeQueued':
      case 'steerQueued': {
        const chat = entry(request.chatId);
        const open = openChat(chat.id);
        const prompt = open.pending.find(item => item.id === request.id);
        if (!prompt) return;
        if (request.type === 'steerQueued') return steer(chat, open, prompt, request.turnId);
        if (open.steeringId === prompt.id) throw new Error('This message is steering the current reply.');
        open.pending = open.pending.filter(item => item !== prompt);
        if (!open.pending.length) open.state.queuePaused = false;
        publish(chat.id, open);
        return;
      }
      case 'resumeQueue': {
        const chat = entry(request.chatId);
        requireActive(chat);
        const open = openChat(chat.id);
        if (open.turn || open.steeringId) throw new Error('Wait for the current reply before resuming the queue.');
        open.state.queuePaused = false;
        publish(chat.id, open);
        drain(chat.id, open);
        return;
      }
      case 'model': {
        const chat = entry(request.chatId);
        const session = opened.get(chat.id)?.connection?.session;
        if (!session) throw new Error('The Assistant is disconnected.');
        if (typeof request.id !== 'string' || !request.id) throw new Error('Choose a model.');
        return session.setModel(request.id);
      }
      case 'permission': {
        const chat = entry(request.chatId);
        const session = opened.get(chat.id)?.connection?.session;
        if (!session) throw new Error('The Assistant is disconnected.');
        if (typeof request.requestId !== 'string' || typeof request.optionId !== 'string') throw new Error('Invalid permission response.');
        return session.respondToPermission(request.requestId, request.optionId);
      }
      case 'cancel': {
        const chat = entry(request.chatId);
        const open = opened.get(chat.id);
        const active = open?.turn;
        if (active) {
          active.stopped = true;
          if (open.pending.length) open.state.queuePaused = true;
          publish(chat.id, open);
          if (active.responses.length) return open.connection?.session.cancel();
        }
        return;
      }
      default: throw new Error('Unknown assistant request');
    }
  });

  return {
    hasPrimary() {
      if (loadError) throw loadError;
      return !!chats.primaryId;
    },
    refreshAgents() {
      if (!loadError) send({ type: 'availability', setup: setup() });
    },
    stop() {
      closed = true;
      releaseConnections();
    },
    async sendComment(value: unknown) {
      if (loadError) throw loadError;
      const comment = readEditorComment(value);
      if (closed || !chats.primaryId) throw new Error('Open a chat in Assistant to send a comment.');
      await submit(entry(chats.primaryId), comment.text, [], comment);
    },
  };
}
