import { contextBridge, ipcRenderer } from 'electron';
import { exposeViewer } from '@n4/host-kit/electron-preload';
import type { AssistantAgent, AssistantLauncher } from '../assistant/types.ts';

exposeViewer();
contextBridge.exposeInMainWorld('openN4Export', () => ipcRenderer.invoke('n4.viewer.openExport'));
contextBridge.exposeInMainWorld('reportN4ViewerStartup', (error?: string) => ipcRenderer.send('n4.viewer.initialized', error));
const assistant: AssistantLauncher = {
  open: () => ipcRenderer.invoke('n4.viewer.openAssistant'),
  hasChat: () => ipcRenderer.invoke('n4.viewer.hasAssistantChat'),
  sendComment: comment => ipcRenderer.invoke('n4.viewer.assistantComment', comment),
  preferredAgent: () => ipcRenderer.invoke('n4.viewer.assistantAgent'),
  subscribe(listener) {
    const receive = (_event: Electron.IpcRendererEvent, agent: AssistantAgent) => listener(agent);
    ipcRenderer.on('n4.viewer.assistantAgentChanged', receive);
    return () => { ipcRenderer.removeListener('n4.viewer.assistantAgentChanged', receive); };
  },
};
contextBridge.exposeInMainWorld('n4AssistantLauncher', assistant);
