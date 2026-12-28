import { contextBridge, ipcRenderer, webUtils } from 'electron';
import { connectViewer, type ViewerWire } from '../client/render-result.ts';
import type { PictureTargetRequest } from '../client/types.ts';

/** What a request says about its pictures, after its numbers. */
function pictures(target?: PictureTargetRequest, draft?: boolean) {
  return target || draft ? [{ ...target, ...(draft && { draft }) }] : [];
}

function viewerWire(): ViewerWire {
  // The parent can unmount its surfaces while the granted project stays open.
  // Hold one missed hint so the next mount reconciles with disk.
  const listeners = new Set<() => void>();
  let pending = false;
  ipcRenderer.on('nothing.viewer.inputsChanged', () => {
    pending = listeners.size === 0;
    for (const listener of listeners) listener();
  });
  const bridge: ViewerWire = {
    onProjectChange(listener) {
      listeners.add(listener);
      if (pending) {
        pending = false;
        listener();
      }
      return () => { listeners.delete(listener); };
    },
    inspect: () => ipcRenderer.invoke('nothing.viewer.inspect'),
    openingPicture: request => ipcRenderer.invoke('nothing.viewer.openingPicture', request),
    inspectCurrent: () => ipcRenderer.invoke('nothing.viewer.inspectCurrent'),
    close: () => ipcRenderer.invoke('nothing.viewer.close'),
    reopen: frame => ipcRenderer.invoke('nothing.viewer.reopen', ...(frame === undefined ? [] : [frame])),
    seek: (f, g, previewOnly, target, draft) => ipcRenderer.invoke(
      'nothing.viewer.seek', f, g, ...(previewOnly === undefined ? [] : [previewOnly]), ...pictures(target, draft),
    ),
    clearSkim: generation => ipcRenderer.invoke('nothing.viewer.clearSkim', generation),
    audition: request => ipcRenderer.invoke('nothing.viewer.audition', request),
    audioLevels: () => ipcRenderer.invoke('nothing.viewer.audioLevels'),
    setPictureTarget: target => ipcRenderer.invoke('nothing.viewer.setPictureTarget', target),
    thumbnail: (frame, generation, placement) => ipcRenderer.invoke(
      'nothing.viewer.thumbnail', frame, generation, ...(placement === undefined ? [] : [placement]),
    ),
    setLoopPlayback: (enabled, sessionId) => ipcRenderer.invoke('nothing.viewer.setLoopPlayback', enabled, sessionId),
    play: (f, g, target, range, draft) => ipcRenderer.invoke('nothing.viewer.play', f, g, ...(range ?? []), ...pictures(target, draft)),
    next: g => ipcRenderer.invoke('nothing.viewer.next', g),
    pause: g => ipcRenderer.invoke('nothing.viewer.pause', g),
    presented: (f, g) => ipcRenderer.invoke('nothing.viewer.presented', f, g),
    editor: command => ipcRenderer.invoke('nothing.viewer.editor', command),
    editorPreview: (revision, frame, gesture, after, measure, draft) => ipcRenderer.invoke(
      'nothing.viewer.editorPreview', revision, frame, gesture, after, ...(measure || draft ? [!!measure, !!draft] : []),
    ),
    hud: (revision, frame, view) => ipcRenderer.invoke('nothing.viewer.hud', revision, frame, ...(view === undefined ? [] : [view])),
    pathForFile: file => webUtils.getPathForFile(file),
    mediaPicture: (source, frame, width) => ipcRenderer.invoke('nothing.viewer.mediaPicture', source, frame, width),
  };
  return bridge;
}

export function exposeViewer(name = 'nothingViewer') {
  contextBridge.exposeInMainWorld(name, connectViewer(viewerWire()));
}

/** Pair with connectViewer in the renderer to retain typed errors across context isolation. */
export function exposeViewerWire(name = 'nothingViewer') {
  contextBridge.exposeInMainWorld(name, viewerWire());
}
