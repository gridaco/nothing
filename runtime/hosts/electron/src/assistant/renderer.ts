import { mountAssistantPanel } from './panel.tsx';
import type { AssistantBridge } from './types.ts';

declare global {
  interface Window { nothingAssistant: AssistantBridge }
}

const root = document.querySelector<HTMLElement>('[data-role=assistant-pane]')!;
const dispose = mountAssistantPanel(root, window.nothingAssistant);
window.addEventListener('pagehide', dispose, { once: true });
