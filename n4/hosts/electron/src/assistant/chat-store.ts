import { createHash, randomUUID } from 'node:crypto';
import { mkdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { assistantChatTitle, assistantPrimaryChatId, type AssistantChatEntry, type AssistantProjectChats } from './chat-state.ts';
import { readFileReferences } from './file-reference.ts';
import { defaultAssistantAgent, isAssistantAgent } from './types.ts';

const formatVersion = 2;
const maxChatBytes = 32 * 1024 * 1024;

const record = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);

function identifier(value: unknown): value is string {
  return typeof value === 'string' && value.length > 0;
}

function readEntry(value: unknown): AssistantChatEntry {
  if (!record(value)) throw new Error('Invalid Assistant chat entry.');
  const { id, agent, sessionId, draft, draftAttachments, title, viewedAt, archived, unavailable } = value;
  if (!identifier(id) || !isAssistantAgent(agent) || typeof draft !== 'string' || !identifier(title) ||
      typeof viewedAt !== 'number' || !Number.isFinite(viewedAt) || viewedAt < 0 ||
      (sessionId !== undefined && !identifier(sessionId)) ||
      (archived !== undefined && typeof archived !== 'boolean') ||
      (unavailable !== undefined && typeof unavailable !== 'boolean'))
    throw new Error('Invalid Assistant chat entry.');
  return { id, agent, sessionId, draft,
    draftAttachments: draftAttachments === undefined ? undefined : readFileReferences(draftAttachments),
    title, viewedAt, archived, unavailable };
}

function readRegistry(value: unknown): AssistantProjectChats {
  if (!record(value) || value.version !== formatVersion || !Array.isArray(value.chats))
    throw new Error('Unsupported Assistant chat format.');
  const chats = value.chats.map(readEntry);
  const ids = new Set(chats.map(chat => chat.id));
  if (ids.size !== chats.length) throw new Error('Duplicate Assistant chat IDs.');
  const currentId = typeof value.primaryId === 'string' ? value.primaryId : undefined;
  const primaryId = assistantPrimaryChatId(chats, currentId);
  return { chats, primaryId };
}

function legacyTitle(messages: unknown) {
  if (Array.isArray(messages)) {
    for (const message of messages) {
      if (!record(message) || message.role !== 'user' || !Array.isArray(message.content)) continue;
      const part = message.content.find(part => record(part) && part.type === 'text' &&
        typeof part.text === 'string' && part.text.trim());
      if (part) return assistantChatTitle(part.text);
    }
  }
  return assistantChatTitle('');
}

function migrateLegacy(value: Record<string, unknown>, viewedAt: number): AssistantProjectChats {
  const id = randomUUID();
  return {
    primaryId: id,
    chats: [{
      id,
      agent: isAssistantAgent(value.agent) ? value.agent : defaultAssistantAgent,
      sessionId: identifier(value.sessionId) ? value.sessionId : undefined,
      draft: typeof value.draft === 'string' ? value.draft : '',
      title: legacyTitle(value.messages),
      viewedAt: Math.max(0, viewedAt),
    }],
  };
}

function projectKey(directory: string) {
  const absolute = resolve(directory);
  let canonical = absolute;
  try { canonical = realpathSync.native(absolute); } catch { /* The project may have moved. */ }
  return createHash('sha256').update(canonical).digest('hex');
}

export class AssistantChatStore {
  private readonly folder: string;
  private readonly file: string;

  constructor(userData: string, directory: string) {
    this.folder = join(userData, 'assistant-chats');
    this.file = join(this.folder, `${projectKey(directory)}.json`);
  }

  load(): AssistantProjectChats {
    try {
      const info = statSync(this.file);
      if (!info.isFile() || info.size > maxChatBytes) throw new Error('Invalid Assistant chat file.');
      const content = readFileSync(this.file);
      if (content.length > maxChatBytes) throw new Error('The Assistant chat data exceeds the storage limit.');
      const value: unknown = JSON.parse(content.toString('utf8'));
      if (!record(value) || value.version !== 1) return readRegistry(value);

      const migrated = migrateLegacy(value, info.mtimeMs);
      try {
        this.save(migrated);
      } catch (error) {
        const code = (error as NodeJS.ErrnoException).code;
        console.warn('Could not migrate the project Assistant chats.', code ?? 'Could not update saved chats.');
      }
      return migrated;
    } catch (error) {
      const code = (error as NodeJS.ErrnoException).code;
      if (code === 'ENOENT') return { chats: [] };
      console.warn('Could not read the project Assistant chats.', code ?? 'Invalid saved chats.');
      throw new Error('Could not open the saved Assistant chat list.', { cause: error });
    }
  }

  save(state: AssistantProjectChats): void {
    const registry = readRegistry({ ...state, version: formatVersion });
    const content = Buffer.from(JSON.stringify({ version: formatVersion, ...registry }));
    if (content.length > maxChatBytes) throw new Error('The Assistant chat data exceeds the storage limit.');
    mkdirSync(this.folder, { recursive: true, mode: 0o700 });
    const pending = `${this.file}.${randomUUID()}.tmp`;
    try {
      writeFileSync(pending, content, { flag: 'wx', mode: 0o600 });
      renameSync(pending, this.file);
    } catch (error) {
      try { rmSync(pending, { force: true }); } catch { /* Preserve the original write error. */ }
      throw error;
    }
  }
}
