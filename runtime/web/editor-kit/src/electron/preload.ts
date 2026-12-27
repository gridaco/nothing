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
  ipcRenderer.on('n4.viewer.inputsChanged', () => {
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
    inspect: () => ipcRenderer.invoke('n4.viewer.inspect'),
    openingPicture: request => ipcRenderer.invoke('n4.viewer.openingPicture', request),
    inspectCurrent: () => ipcRenderer.invoke('n4.viewer.inspectCurrent'),
    close: () => ipcRenderer.invoke('n4.viewer.close'),
    reopen: frame => ipcRenderer.invoke('n4.viewer.reopen', ...(frame === undefined ? [] : [frame])),
    seek: (f, g, previewOnly, target, draft) => ipcRenderer.invoke(
      'n4.viewer.seek', f, g, ...(previewOnly === undefined ? [] : [previewOnly]), ...pictures(target, draft),
    ),
    clearSkim: generation => ipcRenderer.invoke('n4.viewer.clearSkim', generation),
    audition: request => ipcRenderer.invoke('n4.viewer.audition', request),
    audioLevels: () => ipcRenderer.invoke('n4.viewer.audioLevels'),
    setPictureTarget: target => ipcRenderer.invoke('n4.viewer.setPictureTarget', target),
    thumbnail: (frame, generation, placement) => ipcRenderer.invoke(
      'n4.viewer.thumbnail', frame, generation, ...(placement === undefined ? [] : [placement]),
    ),
    setLoopPlayback: (enabled, sessionId) => ipcRenderer.invoke('n4.viewer.setLoopPlayback', enabled, sessionId),
    play: (f, g, target, range, draft) => ipcRenderer.invoke('n4.viewer.play', f, g, ...(range ?? []), ...pictures(target, draft)),
    next: g => ipcRenderer.invoke('n4.viewer.next', g),
    pause: g => ipcRenderer.invoke('n4.viewer.pause', g),
    presented: (f, g) => ipcRenderer.invoke('n4.viewer.presented', f, g),
    editor: command => ipcRenderer.invoke('n4.viewer.editor', command),
    editorPreview: (revision, frame, gesture, after, measure, draft) => ipcRenderer.invoke(
      'n4.viewer.editorPreview', revision, frame, gesture, after, ...(measure || draft ? [!!measure, !!draft] : []),
    ),
    hud: (revision, frame, view) => ipcRenderer.invoke('n4.viewer.hud', revision, frame, ...(view === undefined ? [] : [view])),
    pathForFile: file => webUtils.getPathForFile(file),
    mediaPicture: (source, frame, width) => ipcRenderer.invoke('n4.viewer.mediaPicture', source, frame, width),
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
