import type { AssistantChatEntry, AssistantChatMessage, AssistantProjectChats } from './chat-state.ts';

export type AssistantAgent = 'codex' | 'claude';
export const defaultAssistantAgent: AssistantAgent = 'codex';
export const assistantAgentNames = { codex: 'Codex', claude: 'Claude Code' } as const;
export const assistantAgentIcons = { codex: 'agent-icons/openai.svg', claude: 'agent-icons/claude.svg' } as const;

export function isAssistantAgent(value: unknown): value is AssistantAgent {
  return value === 'codex' || value === 'claude';
}

export type AssistantAvailability =
  | { agent: AssistantAgent; available: true }
  | { agent: AssistantAgent; available: false; reason: string };

export interface AssistantSetup {
  preferredAgent: AssistantAgent;
  agents: AssistantAvailability[];
  chats: AssistantProjectChats;
}

export interface AssistantFileReference {
  kind: 'file' | 'folder';
  name: string;
  path: string;
}

export interface AssistantAttachmentResolution {
  attachments: AssistantFileReference[];
  errors: string[];
}

export interface AssistantLauncher {
  open(): Promise<void>;
  hasChat(): Promise<boolean>;
  sendComment(comment: EditorComment): Promise<void>;
  preferredAgent(): Promise<AssistantAgent>;
  subscribe(listener: (agent: AssistantAgent) => void): () => void;
}

export type EditorCommentTarget =
  | { kind: 'layer'; occurrence: string; layers: number[]; name: string; file?: string }
  | { kind: 'placement'; occurrence: string; name: string; track: string; project: [number, number]; inpoint?: number }
  | { kind: 'media'; source: string; name: string; mediaKind: string; sourceFrame?: number };

export interface EditorCommentContext {
  version: 1;
  sessionId: string;
  revision: number;
  scope: string;
  projectFrame: number;
  fps: [number, number];
  pictureSize?: [number, number];
  targets: EditorCommentTarget[];
  point?: [number, number];
  /** Left, top, width and height in picture pixels. */
  region?: [number, number, number, number];
  timelineFrame?: number;
}

export interface EditorComment {
  text: string;
  context: EditorCommentContext;
  image?: { mimeType: 'image/png' | 'image/jpeg'; data: string };
}

export const maxEditorCommentLength = 8000;
export const maxEditorCommentImageLength = 512 * 1024;

export function editorCommentLabel(context: EditorCommentContext) {
  const [target] = context.targets;
  if (target?.kind === 'media' && context.targets.length === 1) {
    return target.sourceFrame === undefined ? target.name : `${target.name} · Source frame ${target.sourceFrame}`;
  }
  const name = context.targets.length > 1 ? `${context.targets.length} selected items`
    : target?.name || (context.region ? 'Picture region' : context.point ? 'Picture point' : 'Timeline');
  return `${name} · Frame ${context.timelineFrame ?? context.projectFrame}`;
}

export interface AssistantModels {
  selectedId: string;
  options: { id: string; name: string; family: string; description?: string }[];
}

export type AssistantEvent =
  | { type: 'text' | 'thought'; text: string }
  | { type: 'tool'; id: string; title?: string; kind?: string; status?: 'pending' | 'in_progress' | 'completed' | 'failed' }
  | { type: 'models'; models: AssistantModels | null }
  | { type: 'permission'; requestId: string; toolTitle: string; options: { id: string; label: string; kind: string }[] }
  | { type: 'permissionClosed'; requestId: string }
  | { type: 'disconnected'; message: string };

export type AssistantPermission = Extract<AssistantEvent, { type: 'permission' }>;

export interface AssistantQueuedMessage {
  id: string;
  text: string;
  attachments: AssistantFileReference[];
  context?: EditorCommentContext;
}

export interface AssistantChatView {
  chat: AssistantChatEntry;
  messages: AssistantChatMessage[];
  models?: AssistantModels | null;
  permissions: AssistantPermission[];
  running: boolean;
  activeTurnId?: string;
  queue: AssistantQueuedMessage[];
  queuePaused: boolean;
  canSteer: boolean;
  steeringId?: string;
  error?: string;
}

export type AssistantRendererEvent =
  | { type: 'availability'; setup: AssistantSetup }
  | { type: 'chats'; chats: AssistantProjectChats }
  | { type: 'chatView'; view: AssistantChatView }
  | { type: 'storageError'; message: string };

export type AssistantRequest =
  | { type: 'available' }
  | { type: 'createChat'; agent?: AssistantAgent }
  | { type: 'viewChat'; chatId: string }
  | { type: 'archiveChat'; chatId: string; archived: boolean }
  | { type: 'deleteChat'; chatId: string }
  | { type: 'resolveAttachments'; paths: string[] }
  | { type: 'stageAttachments'; chatId: string; attachments: AssistantFileReference[] }
  | { type: 'removeDraftAttachment'; chatId: string; path: string }
  | { type: 'saveDraft'; chatId: string; draft: string }
  | { type: 'chooseAgent'; chatId: string; agent: AssistantAgent }
  | { type: 'start'; chatId: string }
  | { type: 'model'; chatId: string; id: string }
  | { type: 'prompt'; chatId: string; text: string; attachments?: AssistantFileReference[] }
  | { type: 'removeQueued'; chatId: string; id: string }
  | { type: 'steerQueued'; chatId: string; id: string; turnId: string }
  | { type: 'resumeQueue'; chatId: string }
  | { type: 'permission'; chatId: string; requestId: string; optionId: string }
  | { type: 'cancel'; chatId: string };

export interface AssistantBridge {
  setup(): Promise<AssistantSetup>;
  createChat(agent?: AssistantAgent): Promise<AssistantChatEntry>;
  viewChat(chatId: string): Promise<AssistantChatView>;
  archiveChat(chatId: string, archived: boolean): Promise<void>;
  deleteChat(chatId: string): Promise<void>;
  resolveAttachments(files: File[]): Promise<AssistantAttachmentResolution>;
  stageAttachments(chatId: string, attachments: AssistantFileReference[]): Promise<AssistantFileReference[]>;
  removeDraftAttachment(chatId: string, path: string): Promise<void>;
  saveDraft(chatId: string, draft: string): Promise<void>;
  chooseAgent(chatId: string, agent: AssistantAgent): Promise<void>;
  start(chatId: string): Promise<void>;
  setModel(chatId: string, id: string): Promise<void>;
  prompt(chatId: string, text: string, attachments?: AssistantFileReference[]): Promise<void>;
  removeQueued(chatId: string, id: string): Promise<void>;
  steerQueued(chatId: string, id: string, turnId: string): Promise<void>;
  resumeQueue(chatId: string): Promise<void>;
  respondToPermission(chatId: string, requestId: string, optionId: string): Promise<void>;
  cancel(chatId: string): Promise<void>;
  subscribe(listener: (event: AssistantRendererEvent) => void): () => void;
}
