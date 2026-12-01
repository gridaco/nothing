import { contextBridge, ipcRenderer } from 'electron';
import type { HomeBridge } from './types.ts';

const bridge: HomeBridge = {
  recent: () => ipcRenderer.invoke('n4.home.recent'),
  open: () => ipcRenderer.invoke('n4.home.open'),
  create: () => ipcRenderer.invoke('n4.home.create'),
  openRecent: path => ipcRenderer.invoke('n4.home.openRecent', path),
};

contextBridge.exposeInMainWorld('n4Home', bridge);
