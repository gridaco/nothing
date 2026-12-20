import { contextBridge, ipcRenderer } from 'electron';
import type { HomeBridge } from './types.ts';

const bridge: HomeBridge = {
  recent: () => ipcRenderer.invoke('n4.home.recent'),
  open: () => ipcRenderer.invoke('n4.home.open'),
  create: () => ipcRenderer.invoke('n4.home.create'),
  openRecent: id => ipcRenderer.invoke('n4.home.openRecent', id),
  openPreview: id => ipcRenderer.invoke('n4.home.preview.open', id),
  previewFrame: (id, tick) => ipcRenderer.invoke('n4.home.preview.frame', id, tick),
  cancelPreview: id => ipcRenderer.invoke('n4.home.preview.cancel', id),
};

contextBridge.exposeInMainWorld('nothingHome', bridge);
