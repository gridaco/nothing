import { mountAssistantPanel } from './panel.tsx';
import type { AssistantBridge } from './types.ts';

declare global {
  interface Window { n4Assistant: AssistantBridge }
}

const root = document.querySelector<HTMLElement>('[data-role=assistant-pane]')!;
const dispose = mountAssistantPanel(root, window.n4Assistant);
window.addEventListener('pagehide', dispose, { once: true });
