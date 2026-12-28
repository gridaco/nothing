import { contextBridge, ipcRenderer } from 'electron';
import { exposeViewerWire } from '@nothing/host-kit/electron-preload';
import type { ViewerMenuAction, ViewerMenuState } from '../main/menu.ts';
import type { AssistantAgent, AssistantLauncher } from '../assistant/types.ts';

exposeViewerWire();
contextBridge.exposeInMainWorld('openNothingExport', () => ipcRenderer.invoke('nothing.viewer.openExport'));
contextBridge.exposeInMainWorld('onNothingExportToMedia', (listener: (path: string) => void) => {
  const receive = (_event: Electron.IpcRendererEvent, path: string) => listener(path);
  ipcRenderer.on('nothing.viewer.addExportToMedia', receive);
  return () => { ipcRenderer.removeListener('nothing.viewer.addExportToMedia', receive); };
});
contextBridge.exposeInMainWorld('reportNothingViewerStartup', (error?: string) => ipcRenderer.send('nothing.viewer.initialized', error));
contextBridge.exposeInMainWorld('nothingViewerMenu', {
  update: (state: ViewerMenuState) => ipcRenderer.send('nothing.viewer.menuState', state),
  subscribe(listener: (action: ViewerMenuAction) => void) {
    const receive = (_event: Electron.IpcRendererEvent, action: ViewerMenuAction) => listener(action);
    ipcRenderer.on('nothing.viewer.menuAction', receive);
    return () => { ipcRenderer.removeListener('nothing.viewer.menuAction', receive); };
  },
});
const assistant: AssistantLauncher = {
  open: () => ipcRenderer.invoke('nothing.viewer.openAssistant'),
  hasChat: () => ipcRenderer.invoke('nothing.viewer.hasAssistantChat'),
  sendComment: comment => ipcRenderer.invoke('nothing.viewer.assistantComment', comment),
  preferredAgent: () => ipcRenderer.invoke('nothing.viewer.assistantAgent'),
  subscribe(listener) {
    const receive = (_event: Electron.IpcRendererEvent, agent: AssistantAgent) => listener(agent);
    ipcRenderer.on('nothing.viewer.assistantAgentChanged', receive);
    return () => { ipcRenderer.removeListener('nothing.viewer.assistantAgentChanged', receive); };
  },
};
contextBridge.exposeInMainWorld('nothingAssistantLauncher', assistant);
