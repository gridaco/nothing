import { contextBridge, ipcRenderer, webUtils } from 'electron';
import type { AssistantBridge, AssistantRendererEvent, AssistantRequest } from './types.ts';

const request = <T = void>(value: AssistantRequest): Promise<T> => ipcRenderer.invoke('nothing.assistant.request', value);

const assistant: AssistantBridge = {
  setup: () => request({ type: 'available' }),
  createChat: agent => request({ type: 'createChat', agent }),
  viewChat: chatId => request({ type: 'viewChat', chatId }),
  archiveChat: (chatId, archived) => request({ type: 'archiveChat', chatId, archived }),
  deleteChat: chatId => request({ type: 'deleteChat', chatId }),
  resolveAttachments: files => request({ type: 'resolveAttachments', paths: files.map(file => webUtils.getPathForFile(file)) }),
  stageAttachments: (chatId, attachments) => request({ type: 'stageAttachments', chatId, attachments }),
  removeDraftAttachment: (chatId, path) => request({ type: 'removeDraftAttachment', chatId, path }),
  saveDraft: (chatId, draft) => request({ type: 'saveDraft', chatId, draft }),
  chooseAgent: (chatId, agent) => request({ type: 'chooseAgent', chatId, agent }),
  start: chatId => request({ type: 'start', chatId }),
  setModel: (chatId, id) => request({ type: 'model', chatId, id }),
  prompt: (chatId, text, attachments) => request({ type: 'prompt', chatId, text, attachments }),
  removeQueued: (chatId, id) => request({ type: 'removeQueued', chatId, id }),
  steerQueued: (chatId, id, turnId) => request({ type: 'steerQueued', chatId, id, turnId }),
  resumeQueue: chatId => request({ type: 'resumeQueue', chatId }),
  respondToPermission: (chatId, requestId, optionId) => request({ type: 'permission', chatId, requestId, optionId }),
  cancel: chatId => request({ type: 'cancel', chatId }),
  subscribe(listener) {
    const receive = (_event: Electron.IpcRendererEvent, update: AssistantRendererEvent) => listener(update);
    ipcRenderer.on('nothing.assistant.event', receive);
    return () => { ipcRenderer.removeListener('nothing.assistant.event', receive); };
  },
};
contextBridge.exposeInMainWorld('nothingAssistant', assistant);
