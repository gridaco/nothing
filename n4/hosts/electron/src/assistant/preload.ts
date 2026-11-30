import { contextBridge, ipcRenderer } from 'electron';
import type { AssistantBridge, AssistantRequest, AssistantUpdate } from './types.ts';

const request = (value: AssistantRequest): Promise<void> => ipcRenderer.invoke('n4.assistant.request', value);
let nextTurn = 0;
const assistant: AssistantBridge = {
  setup: () => ipcRenderer.invoke('n4.assistant.request', { type: 'available' } satisfies AssistantRequest),
  chooseAgent: agent => request({ type: 'chooseAgent', agent }),
  start: agent => request({ type: 'start', agent }),
  setModel: id => request({ type: 'model', id }),
  prompt(text) {
    const turnId = ++nextTurn;
    return new Promise((resolve, reject) => {
      const finish = (_event: Electron.IpcRendererEvent, update: AssistantUpdate) => {
        if (update.type !== 'turnFinished' || update.turnId !== turnId) return;
        ipcRenderer.removeListener('n4.assistant.event', finish);
        if (update.error !== undefined) reject(new Error(update.error));
        else resolve();
      };
      ipcRenderer.on('n4.assistant.event', finish);
      void request({ type: 'prompt', turnId, text }).catch(error => {
        ipcRenderer.removeListener('n4.assistant.event', finish);
        reject(error);
      });
    });
  },
  respondToPermission: (requestId, optionId) => request({ type: 'permission', requestId, optionId }),
  cancel: () => request({ type: 'cancel' }),
  subscribe(listener) {
    const receive = (_event: Electron.IpcRendererEvent, update: AssistantUpdate) => {
      if (update.type !== 'turnFinished') listener(update);
    };
    ipcRenderer.on('n4.assistant.event', receive);
    return () => { ipcRenderer.removeListener('n4.assistant.event', receive); };
  },
};
contextBridge.exposeInMainWorld('n4Assistant', assistant);
