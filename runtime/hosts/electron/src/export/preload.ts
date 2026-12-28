import { contextBridge, ipcRenderer } from 'electron';
import type { ExportDialogBridge } from './types.ts';

const bridge: ExportDialogBridge = {
  inspect: () => ipcRenderer.invoke('nothing.export.inspect'),
  startExport: (revision, renderPolicy) => ipcRenderer.invoke('nothing.export.start', revision, renderPolicy),
  exportStatus: () => ipcRenderer.invoke('nothing.export.status'),
  cancelExport: () => ipcRenderer.invoke('nothing.export.cancel'),
  addToMedia: () => ipcRenderer.invoke('nothing.export.addToMedia'),
  requestClose: () => ipcRenderer.invoke('nothing.export.close'),
};

contextBridge.exposeInMainWorld('nothingExport', bridge);
