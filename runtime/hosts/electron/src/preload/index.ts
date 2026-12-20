import { contextBridge, ipcRenderer } from 'electron';
import { exposeViewerWire } from '@nothing/host-kit/electron-preload';
import type { ViewerMenuAction, ViewerMenuState } from '../main/menu.ts';
import type { AssistantAgent, AssistantLauncher } from '../assistant/types.ts';

exposeViewerWire();
contextBridge.exposeInMainWorld('openNothingExport', () => ipcRenderer.invoke('n4.viewer.openExport'));
contextBridge.exposeInMainWorld('onNothingExportToMedia', (listener: (path: string) => void) => {
  const receive = (_event: Electron.IpcRendererEvent, path: string) => listener(path);
  ipcRenderer.on('n4.viewer.addExportToMedia', receive);
  return () => { ipcRenderer.removeListener('n4.viewer.addExportToMedia', receive); };
});
contextBridge.exposeInMainWorld('reportNothingViewerStartup', (error?: string) => ipcRenderer.send('n4.viewer.initialized', error));
contextBridge.exposeInMainWorld('nothingViewerMenu', {
  update: (state: ViewerMenuState) => ipcRenderer.send('n4.viewer.menuState', state),
  subscribe(listener: (action: ViewerMenuAction) => void) {
    const receive = (_event: Electron.IpcRendererEvent, action: ViewerMenuAction) => listener(action);
    ipcRenderer.on('n4.viewer.menuAction', receive);
    return () => { ipcRenderer.removeListener('n4.viewer.menuAction', receive); };
  },
});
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
contextBridge.exposeInMainWorld('nothingAssistantLauncher', assistant);
