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
}

export interface AssistantLauncher {
  open(): Promise<void>;
  preferredAgent(): Promise<AssistantAgent>;
  subscribe(listener: (agent: AssistantAgent) => void): () => void;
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

export type AssistantUpdate = AssistantEvent | { type: 'turnFinished'; turnId: number; error?: string };

export type AssistantRequest =
  | { type: 'available' }
  | { type: 'chooseAgent'; agent: AssistantAgent }
  | { type: 'start'; agent: AssistantAgent }
  | { type: 'model'; id: string }
  | { type: 'prompt'; turnId: number; text: string }
  | { type: 'permission'; requestId: string; optionId: string }
  | { type: 'cancel' };

export interface AssistantBridge {
  setup(): Promise<AssistantSetup>;
  chooseAgent(agent: AssistantAgent): Promise<void>;
  start(agent: AssistantAgent): Promise<void>;
  setModel(id: string): Promise<void>;
  prompt(text: string): Promise<void>;
  respondToPermission(requestId: string, optionId: string): Promise<void>;
  cancel(): Promise<void>;
  subscribe(listener: (event: AssistantEvent) => void): () => void;
}
