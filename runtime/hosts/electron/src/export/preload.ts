import { contextBridge, ipcRenderer } from 'electron';
import type { ExportDialogBridge } from './types.ts';

const bridge: ExportDialogBridge = {
  inspect: () => ipcRenderer.invoke('n4.export.inspect'),
  startExport: (revision, renderPolicy) => ipcRenderer.invoke('n4.export.start', revision, renderPolicy),
  exportStatus: () => ipcRenderer.invoke('n4.export.status'),
  cancelExport: () => ipcRenderer.invoke('n4.export.cancel'),
  addToMedia: () => ipcRenderer.invoke('n4.export.addToMedia'),
  requestClose: () => ipcRenderer.invoke('n4.export.close'),
};

contextBridge.exposeInMainWorld('nothingExport', bridge);
