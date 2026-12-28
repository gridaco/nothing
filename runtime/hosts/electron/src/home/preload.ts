import { contextBridge, ipcRenderer } from 'electron';
import type { HomeBridge } from './types.ts';

const bridge: HomeBridge = {
  recent: () => ipcRenderer.invoke('nothing.home.recent'),
  open: () => ipcRenderer.invoke('nothing.home.open'),
  create: () => ipcRenderer.invoke('nothing.home.create'),
  openRecent: id => ipcRenderer.invoke('nothing.home.openRecent', id),
  openPreview: id => ipcRenderer.invoke('nothing.home.preview.open', id),
  previewFrame: (id, tick) => ipcRenderer.invoke('nothing.home.preview.frame', id, tick),
  cancelPreview: id => ipcRenderer.invoke('nothing.home.preview.cancel', id),
};

contextBridge.exposeInMainWorld('nothingHome', bridge);
