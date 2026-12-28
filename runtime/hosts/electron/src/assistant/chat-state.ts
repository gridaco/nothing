import type { AssistantAgent, AssistantEvent, AssistantFileReference, EditorCommentContext } from './types.ts';

export type AssistantChatTool = Extract<AssistantEvent, { type: 'tool' }> & { interrupted?: boolean };
export type AssistantChatPart = { type: 'text'; text: string } | { type: 'reasoning'; text: string }
  | { type: 'data'; name: 'acp-tools'; data: AssistantChatTool[] }
  | { type: 'data'; name: 'acp-attachment'; data: { name: string; uri?: string } }
  | { type: 'data'; name: 'nothing-file-reference'; data: AssistantFileReference }
  | { type: 'data'; name: 'nothing-editor-context'; data: EditorCommentContext; uri?: string };

export interface AssistantChatMessage {
  id: string;
  role: 'user' | 'assistant';
  content: AssistantChatPart[];
}

export interface AssistantChatEntry {
  id: string;
  agent: AssistantAgent;
  sessionId?: string;
  draft: string;
  draftAttachments?: AssistantFileReference[];
  title: string;
  viewedAt: number;
  archived?: boolean;
  unavailable?: boolean;
}

export interface AssistantProjectChats {
  chats: AssistantChatEntry[];
  primaryId?: string;
}

export function assistantPrimaryChatId(chats: readonly AssistantChatEntry[], currentId?: string) {
  let mostRecent: AssistantChatEntry | undefined;
  for (const chat of chats) {
    if (chat.archived || chat.unavailable || chat.viewedAt === 0) continue;
    if (chat.id === currentId) return chat.id;
    if (!mostRecent || chat.viewedAt > mostRecent.viewedAt) mostRecent = chat;
  }
  return mostRecent?.id;
}

export function assistantChatTitle(text: string) {
  const title = text.trim().replace(/\s+/g, ' ');
  if (!title) return 'New chat';
  const characters = Array.from(title);
  return characters.length > 72 ? `${characters.slice(0, 71).join('')}…` : title;
}
