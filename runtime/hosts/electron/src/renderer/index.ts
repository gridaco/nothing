import type { EditorState, MediaItem, MediaPicture, ViewerDocument } from '@nothing/host-kit/types';
import { connectViewer, Editor, refusedShaders, RenderRequestError, type ViewerWire } from '@nothing/host-kit/viewer';
import { imageData } from '@nothing/host-kit/preview';
import { mountMediaPane, type MediaSource } from '@nothing/host-kit/media';
import { mountPropertiesPane } from '@nothing/host-kit/properties';
import { rulerHeight, trackEditing } from '@nothing/host-kit/timeline';
import { ArrowUp, BookmarkPlus, ChevronLeft, ChevronRight, createIcons, MessageSquare, Share, TriangleAlert } from 'lucide';
import { toast } from 'sonner';
import { createElement } from 'react';
import { createRoot } from 'react-dom/client';
import { assistantAgentIcons, assistantAgentNames, type AssistantAgent, type AssistantLauncher } from '../assistant/types.ts';
import type { ViewerMenuAction, ViewerMenuState } from '../main/menu.ts';
import { createCommentCapture } from './editor-comment-capture.ts';
import { mountEditorComments } from './editor-comments.ts';
import { mountMarkerDetails } from './marker-details.tsx';
import { mountMasterMeter } from './master-meter.ts';
import { mountMissingFonts } from './missing-fonts.ts';
import { mountPanelDivider } from './panel-divider.ts';
import { mountPreviewZoom, type ZoomState } from './preview-zoom.tsx';
import { mountScopeTabs } from './scope-tabs.tsx';
import { mountTimelineTimer } from './timeline-timer.tsx';
import { mountTimelineTracks } from './timeline-tracks.ts';
import { Toaster } from './ui/sonner.tsx';

declare global {
  interface Window {
    nothingViewer: ViewerWire;
    openNothingExport(): Promise<void>;
    onNothingExportToMedia(listener: (path: string) => void): () => void;
    reportNothingViewerStartup(error?: string): void;
    nothingAssistantLauncher: AssistantLauncher;
    nothingViewerMenu: {
      update(state: ViewerMenuState): void;
      subscribe(listener: (action: ViewerMenuAction) => void): () => void;
    };
  }
}
const bridge = connectViewer(window.nothingViewer);
const params = new URL(location.href).searchParams;
const toolbar = document.querySelector<HTMLElement>('[data-role=viewer-toolbar]')!;
if (params.get('insetTitleBar') === '1') {
  toolbar.dataset.windowChrome = 'inset';
}
const play = document.querySelector<HTMLButtonElement>('[data-role=play]')!;
const playLabel = play.querySelector('span')!;
const skimName = document.querySelector<HTMLElement>('[data-role=skim-name]')!;
const scopeTabs = document.querySelector<HTMLElement>('[data-role=scope-tabs]')!;
const addMarker = document.querySelector<HTMLButtonElement>('[data-role=add-marker]')!;
const exportButton = document.querySelector<HTMLButtonElement>('[data-role=export]')!;
const title = document.querySelector<HTMLElement>('h1')!;
const previewCanvas = document.querySelector<HTMLCanvasElement>('[data-role=preview]')!;
const openingCanvas = document.querySelector<HTMLCanvasElement>('[data-role=opening-picture]')!;
const startup = document.querySelector<HTMLElement>('[data-role=startup]')!;
const startupStatus = document.querySelector<HTMLElement>('[data-role=startup-status]')!;
const cancelStartup = document.querySelector<HTMLButtonElement>('[data-role=cancel-startup]')!;
const previewPane = document.querySelector<HTMLElement>('[data-role=preview-pane]')!;
const hudCanvas = document.querySelector<HTMLCanvasElement>('[data-role=preview-hud]')!;
const timelinePanel = document.querySelector<HTMLElement>('[data-role=timeline-panel]')!;
const timelineRoot = document.querySelector<HTMLElement>('[data-role=timeline-root]')!;
const mediaRoot = document.querySelector<HTMLElement>('[data-role=media-pane]')!;
const mediaDivider = document.querySelector<HTMLElement>('[data-role=media-divider]')!;
const propertiesRoot = document.querySelector<HTMLElement>('[data-role=properties-pane]')!;
const assistantButton = document.querySelector<HTMLButtonElement>('[data-role=assistant-toggle]')!;
const propertiesDivider = document.querySelector<HTMLElement>('[data-role=properties-divider]')!;
const stage = document.querySelector<HTMLElement>('[data-role=viewer-stage]')!;
const layout = document.body;
let startupFailed = false;
let openingPictureResize: ResizeObserver | undefined;
function clearOpeningPicture() {
  openingPictureResize?.disconnect();
  openingPictureResize = undefined;
  openingCanvas.hidden = true;
  openingCanvas.width = openingCanvas.height = 1;
  delete openingCanvas.dataset.frame;
}
// Reserve the editor panes before measuring either startup picture.
propertiesRoot.hidden = propertiesDivider.hidden = false;
mediaRoot.hidden = mediaDivider.hidden = false;
cancelStartup.onclick = () => window.close();
performance.mark('nothing-editor-shell');
const lengthOf = (property: string) => parseFloat(getComputedStyle(layout).getPropertyValue(property));
timelinePanel.style.setProperty('--timeline-ruler-height', rulerHeight + 'px');
// The timeline takes what the picture can spare, and the browser and the inspector what the viewer can spare.
const dividers = [
  mountPanelDivider(layout, document.querySelector<HTMLElement>('[data-role=timeline-divider]')!, {
    property: '--timeline-height', pane: timelinePanel, axis: 'height', after: true, remember: true,
    min: () => lengthOf('--timeline-min-height'),
    max: () => Math.max(lengthOf('--timeline-min-height'), timelinePanel.clientHeight + stage.clientHeight - lengthOf('--preview-min-height')),
  }),
  mountPanelDivider(layout, mediaDivider, {
    property: '--media-width', pane: mediaRoot, axis: 'width', after: false,
    min: () => lengthOf('--media-min-width'),
    max: () => Math.max(lengthOf('--media-min-width'), mediaRoot.clientWidth + stage.clientWidth - lengthOf('--stage-min-width')),
  }),
  mountPanelDivider(layout, propertiesDivider, {
    property: '--inspector-width', pane: propertiesRoot, axis: 'width', after: true,
    min: () => lengthOf('--inspector-min-width'),
    max: () => Math.max(lengthOf('--inspector-min-width'), propertiesRoot.clientWidth + stage.clientWidth - lengthOf('--stage-min-width')),
  }),
];
const notifications = createRoot(document.querySelector<HTMLElement>('#viewer-notifications')!);
const toastOffset = { top: 56, right: 12 };
notifications.render(createElement(Toaster, {
  position: 'top-right', offset: toastOffset, mobileOffset: toastOffset, duration: 6000, closeButton: true,
}));
window.addEventListener('pagehide', () => {
  for (const dispose of dividers) dispose();
  notifications.unmount();
}, { once: true });

function report(message: string, level: 'success' | 'warning' | 'error') {
  toast[level](message, { id: level + ':' + message });
}

function messageOf(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}
function diagnostic(error: unknown) {
  report(messageOf(error), 'error');
}

async function mount() {
  let refreshing = false;
  let editorState: EditorState | undefined;
  let mounted = false;
  let showedFirstPicture = false;
  const timelineProject = params.get('standalone') !== '1';
  let zoomState: ZoomState | undefined;
  let previewZoom: ReturnType<typeof mountPreviewZoom> | undefined;
  let menuState: ViewerMenuState | undefined;
  let documentProblem: string | undefined;
  const showMissingFonts = mountMissingFonts(toolbar, document.querySelector<HTMLDialogElement>('[data-role=missing-font-details]')!);
  const rename = document.querySelector<HTMLDialogElement>('#rename-project')!;
  const nameInput = rename.querySelector('input')!;
  rename.addEventListener('keydown', event => event.stopPropagation());
  rename.querySelector('button[type=button]')!.addEventListener('click', () => rename.close());
  rename.querySelector('form')!.onsubmit = event => {
    event.preventDefault();
    if (!nameInput.value.trim()) {
      nameInput.setCustomValidity('Enter a project name.');
      nameInput.reportValidity();
      return;
    }
    const name = nameInput.value;
    rename.close();
    void session.renameTimeline(name).catch(diagnostic);
  };
  nameInput.oninput = () => nameInput.setCustomValidity('');
  function showDocument(doc: ViewerDocument) {
    title.textContent = doc.snapshot.name;
    showMissingFonts(doc);
  }
  function updateEditorControls() {
    previewCanvas.toggleAttribute('data-editable', !!editorState);
    const edit = mounted && !refreshing && !!editorState && !editorState.conflict && !editorState.textEdit;
    const next = {
      undo: edit && !!editorState?.canUndo,
      redo: edit && !!editorState?.canRedo,
      save: edit && !!editorState?.dirty && (!editorState.autosave || !!editorState.unsaved),
      reopen: mounted && !refreshing,
      rename: edit && timelineProject,
    };
    if (!menuState || next.undo !== menuState.undo || next.redo !== menuState.redo ||
        next.save !== menuState.save || next.reopen !== menuState.reopen || next.rename !== menuState.rename) {
      menuState = next;
      window.nothingViewerMenu.update(next);
    }
    const problem = editorState?.conflict
      ? 'The project changed on disk while you had unsaved edits.'
      : editorState?.unsaved && 'Could not save the project. ' + editorState.unsaved;
    if (problem !== documentProblem) {
      documentProblem = problem;
      if (problem) toast.error(problem, { id: 'document-problem', duration: Infinity });
      else toast.dismiss('document-problem');
    }
  }
  function setRefreshing(active: boolean) {
    refreshing = active;
    play.disabled = active;
    exportButton.disabled = active;
    updateEditorControls();
  }
  const initialFrame = Number(params.get('frame')) || 0;
  function openingTarget() {
    const pane = previewPane.getBoundingClientRect();
    const density = window.devicePixelRatio || 1;
    return {
      kind: 'fit' as const,
      width: Math.min(8192, Math.round(pane.width * density)),
      height: Math.min(8192, Math.round(pane.height * density)),
    };
  }
  const target = openingTarget();
  if (bridge.openingPicture && target.width > 0 && target.height > 0) {
    function matchesOpeningTarget() {
      const current = openingTarget();
      return current.width === target.width && current.height === target.height;
    }
    // An unavailable candidate still leaves acceptance to the normal inspection below.
    void bridge.openingPicture({
      frame: initialFrame, generation: 1, pictureTarget: target, pictureTargetGeneration: 1,
    }).then(picture => {
      if (!picture || startupFailed || showedFirstPicture || !matchesOpeningTarget()) return;
      openingCanvas.width = picture.width;
      openingCanvas.height = picture.height;
      openingCanvas.getContext('2d')!.putImageData(imageData(picture), 0, 0);
      openingCanvas.dataset.frame = String(picture.frame);
      openingCanvas.hidden = false;
      openingPictureResize = new ResizeObserver(() => {
        if (!matchesOpeningTarget()) clearOpeningPicture();
      });
      openingPictureResize.observe(previewPane, { box: 'device-pixel-content-box' });
      startupStatus.textContent = 'Checking project media…';
      performance.mark('nothing-opening-picture');
    }).catch(() => {});
  }
  const session = await Editor.open(bridge);
  performance.mark('nothing-editor-accepted');
  showDocument(session.document);
  let disposeMasterMeter: ReturnType<typeof mountMasterMeter> | undefined;
  mediaRoot.hidden = mediaDivider.hidden = !session.document.editable;
  const unsubscribeDocument = session.subscribe(showDocument);
  const unsubscribeState = session.subscribeState(() => {
    const active = session.state.playing;
    if (play.dataset.playing === String(active)) return;
    playLabel.textContent = active ? 'Pause' : 'Play';
    play.dataset.playing = String(active);
    play.title = active ? 'Pause (Space)' : 'Play (Space)';
  });
  const closeSession = () => {
    disposeMasterMeter?.();
    unsubscribeDocument();
    unsubscribeState();
    return session.close().catch(() => {});
  };
  window.addEventListener('pagehide', () => { void closeSession(); }, { once: true });
  async function closeOnMountError(error: unknown): Promise<never> {
    await closeSession();
    throw error;
  }
  const firstPicture = Promise.withResolvers<void>();
  function showEditor() {
    clearOpeningPicture();
    startup.hidden = true;
    firstPicture.resolve();
  }
  const mounting = session.mountPreview({
    preview: previewCanvas,
    hud: hudCanvas,
    frame: initialFrame,
    onPicture() {
      if (showedFirstPicture) return;
      showedFirstPicture = true;
      showEditor();
      performance.mark('nothing-first-picture');
    },
    editing: params.get('editing') === 'tracks' ? trackEditing : undefined,
    onTransformPreviewTiming: params.has('measureTransformPreview') ? timing => {
      previewCanvas.dispatchEvent(new CustomEvent('nothing.transformTiming', { detail: timing }));
    } : undefined,
    onRefreshing: setRefreshing,
    onEditorState(state) {
      editorState = state;
      updateEditorControls();
    },
    onZoom(state) {
      zoomState = state;
      previewZoom?.show(state);
    },
    onEditorFeedback: feedback => report(feedback.message, 'warning'),
    // An edit dropped because the film changed outside under it is told, and is no failure.
    onNotice: text => report(text, 'warning'),
    onFirstPictureError(error) {
      if (!(error instanceof RenderRequestError) || !refusedShaders(error.diagnostics).length) {
        firstPicture.reject(error);
        return;
      }
      // Without consent for its shaders the project still opens, and everything but this picture is there.
      showEditor();
      diagnostic(error);
    },
    onError: diagnostic,
  });
  const [preview] = await Promise.all([mounting, firstPicture.promise]).catch(closeOnMountError);
  if (session.document.supportsAudioLevels && bridge.audioLevels)
    disposeMasterMeter = mountMasterMeter(timelinePanel.querySelector<HTMLElement>('[data-role=master-meter]')!, bridge.audioLevels);
  const timeline = await session.mountTimeline({
    timeline: timelineRoot,
    mountMarkerDetails,
  }).catch(closeOnMountError);
  const navigation = timelinePanel.querySelector<HTMLElement>('[data-role=timeline-navigation]')!;
  const disposeTabs = mountScopeTabs(scopeTabs, previewPane, navigation, timeline, () => session.document.snapshot);
  const disposeTracks = mountTimelineTracks(timelinePanel, timeline, layer => session.setHover(layer));
  const transport = timelinePanel.querySelector<HTMLElement>('[data-role=transport]')!;
  const timer = transport.querySelector<HTMLElement>('[data-role=timeline-timer]')!;

  function showMarkerAction() {
    addMarker.hidden = !timeline.canEditMarkers;
    addMarker.disabled = timeline.addingMarker;
    addMarker.setAttribute('aria-busy', String(timeline.addingMarker));
  }
  addMarker.onclick = () => { void timeline.addMarkerAtSkim().catch(diagnostic); };
  showMarkerAction();
  const unsubscribeMarker = timeline.subscribe(showMarkerAction);
  const disposeTimer = mountTimelineTimer(timer, {
    timeline, editor: session,
    notice: text => report(text, 'warning'), onError: diagnostic,
  });
  window.addEventListener('pagehide', () => {
    disposeTabs();
    disposeTracks();
    disposeTimer();
    unsubscribeMarker();
    addMarker.onclick = null;
  }, { once: true });
  createIcons({ icons: { ArrowUp, BookmarkPlus, ChevronLeft, ChevronRight, MessageSquare, Share, TriangleAlert }, attrs: { 'aria-hidden': 'true' } });
  mounted = true;
  setRefreshing(refreshing);
  play.onclick = () => {
    if (session.state.playing) session.pause();
    else void session.play().catch(diagnostic);
  };
  previewZoom = mountPreviewZoom(propertiesRoot.querySelector<HTMLElement>('[data-role=preview-zoom]')!, preview.zoom);
  if (zoomState) previewZoom.show(zoomState);
  window.addEventListener('pagehide', previewZoom.dispose, { once: true });
  let mediaPane: ReturnType<typeof mountMediaPane> | undefined;
  if (preview.media) {
    // The kit lists what the film can place and decides what a drag means. This only gives it room.
    // The viewer names what it shows: the film, or the entry being skimmed.
    const source = preview.media;
    const named: MediaSource = Object.assign(Object.create(source) as MediaSource, {
      show(item: MediaItem | null, picture: MediaPicture | null) {
        source.show?.(item, picture);
        skimName.textContent = item && picture ? item.name : '';
        skimName.hidden = !skimName.textContent;
      },
    });
    const media = mountMediaPane(mediaRoot, named, diagnostic);
    mediaPane = media;
    const unsubscribe = window.onNothingExportToMedia(async path => {
      try {
        const items = await source.importFiles([path]);
        if (!items.length) {
          throw new Error('Export saved. To show it in Media, copy it to assets/ and choose a filename without a leading dot.');
        }
        report('Added ' + items[0].name + ' to Media', 'success');
      } catch (error) {
        diagnostic(error);
      }
    });
    window.addEventListener('pagehide', () => {
      unsubscribe();
      media.dispose();
    }, { once: true });
  }
  if (preview.properties) {
    // The kit lists what the selected layer has and draws a field for each. This only gives it room.
    const content = propertiesRoot.querySelector<HTMLElement>('[data-role=properties-content]')!;
    const properties = mountPropertiesPane(content, preview.properties, diagnostic);
    window.addEventListener('pagehide', () => properties.dispose(), { once: true });
  }
  if (session.document.editable) {
    const launcher = window.nothingAssistantLauncher;
    const icon = assistantButton.querySelector('img')!;
    const showAgent = (agent: AssistantAgent) => {
      icon.src = assistantAgentIcons[agent];
      assistantButton.title = `Open ${assistantAgentNames[agent]} Assistant`;
      assistantButton.setAttribute('aria-label', assistantButton.title);
    };
    const unsubscribe = launcher.subscribe(showAgent);
    window.addEventListener('pagehide', unsubscribe, { once: true });
    void launcher.preferredAgent().then(showAgent).catch(diagnostic);
    assistantButton.hidden = false;
    assistantButton.onclick = () => { void launcher.open().catch(diagnostic); };
    if (preview.inspect) {
      const dispose = mountEditorComments({
        ...createCommentCapture(preview.inspect, timeline),
        preview: previewPane, picture: previewCanvas, timeline: timelineRoot, media: mediaRoot, assistant: launcher,
        mediaContext: at => mediaPane?.itemAt(at),
        preparePreview() { if (session.state.playing) session.pause(); },
        editingText: () => !!editorState?.textEdit, typesText,
        notice: text => report(text, 'warning'),
      });
      window.addEventListener('pagehide', dispose, { once: true });
    }
  }
  function runMenuAction(action: ViewerMenuAction) {
    if (!menuState?.[action] || rename.open) return;
    if (action === 'rename') {
      nameInput.value = title.textContent ?? '';
      nameInput.setCustomValidity('');
      rename.showModal();
      nameInput.select();
    } else if (action === 'reopen') {
      void preview.reopen().catch(diagnostic);
    } else {
      const result = session[action]();
      if (action === 'save') void result.then(() => report('Saved', 'success'), diagnostic);
      else void result.catch(diagnostic);
    }
  }
  const unsubscribeMenu = window.nothingViewerMenu.subscribe(runMenuAction);
  window.addEventListener('pagehide', unsubscribeMenu, { once: true });
  document.addEventListener('keydown', event => {
    // Canvas text handles its own history before the document sees the event.
    if (event.defaultPrevented || event.isComposing || event.altKey ||
        !(event.metaKey || event.ctrlKey) || event.repeat) return;
    const action = event.code === 'KeyS' && !event.shiftKey ? 'save' :
      event.code === 'KeyR' && !event.shiftKey ? 'reopen' :
      typesText(event.target) ? undefined :
      event.code === 'KeyZ' ? (event.shiftKey ? 'redo' : 'undo') :
      event.code === 'KeyY' && !event.shiftKey ? 'redo' : undefined;
    if (action) {
      event.preventDefault();
      runMenuAction(action);
    }
  });
  document.addEventListener('keydown', event => {
    if (addMarker.hidden || event.defaultPrevented || event.isComposing || event.code !== 'KeyM' ||
        event.metaKey || event.ctrlKey || event.altKey || event.shiftKey || editorState?.textEdit || typesText(event.target) ||
        !(event.target instanceof Element) || timelineRoot.contains(event.target) ||
        event.target.closest('[role=dialog], [data-editor-comment-ui]')) return;
    event.preventDefault();
    if (!event.repeat) addMarker.click();
  });
  // Shift+1 and Shift+Z fit the picture. Shift+0 shows it at true size.
  window.addEventListener('keydown', event => {
    if (!event.shiftKey || event.metaKey || event.ctrlKey || event.altKey || event.repeat || typesText(event.target)) return;
    if (event.code === 'Digit1' || event.code === 'KeyZ') preview.zoom.fit();
    else if (event.code === 'Digit0') preview.zoom.to(1);
    else return;
    event.preventDefault();
  });
  // Space controls playback except in text fields and controls that use it for activation.
  function typesText(target: EventTarget | null) {
    if (!(target instanceof HTMLElement)) return false;
    if (target.isContentEditable || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
    return target instanceof HTMLInputElement &&
      !['button', 'checkbox', 'radio', 'range', 'submit', 'reset', 'color', 'file', 'image'].includes(target.type);
  }
  function transportKey(event: KeyboardEvent) {
    if (event.code !== 'Space' || event.metaKey || event.ctrlKey || event.altKey || typesText(event.target) ||
        event.target === assistantButton ||
        (event.target instanceof Element && event.target.closest('[data-editor-comment-ui], [data-role=canvas-tools], [data-role=timeline-navigation], [data-role=timeline-timer], [data-role=timeline-tracks], [data-role=missing-fonts], [role=dialog], [role=tab], #viewer-notifications'))) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.type === 'keydown' && !event.repeat) play.click();
  }
  // Chromium can switch pointer focus to :focus-visible when a playback shortcut is pressed.
  // Keep the focus itself for timeline stepping and canvas nudges.
  let pointerTarget: Node | undefined;
  let pointerFocus: HTMLElement | undefined;
  function updatePointerFocus() {
    const focused = document.activeElement;
    const next = focused instanceof HTMLElement && pointerTarget && focused.contains(pointerTarget) &&
      !focused.matches('input, textarea, select') && !focused.isContentEditable ? focused : undefined;
    if (next === pointerFocus) return;
    pointerFocus?.removeAttribute('data-viewer-pointer-focus');
    pointerFocus = next;
    pointerFocus?.setAttribute('data-viewer-pointer-focus', '');
  }
  window.addEventListener('pointerdown', event => {
    pointerTarget = event.target instanceof Node ? event.target : undefined;
    updatePointerFocus();
  }, { capture: true });
  window.addEventListener('focusin', updatePointerFocus, { capture: true });
  window.addEventListener('keydown', event => {
    if (event.key !== 'Tab') return;
    pointerTarget = undefined;
    updatePointerFocus();
  }, { capture: true });
  window.addEventListener('keydown', transportKey, { capture: true });
  window.addEventListener('keyup', transportKey, { capture: true });
  document.addEventListener('visibilitychange', () => { if (document.hidden) session.pause(); });
  exportButton.onclick = async () => {
    session.pause();
    try { await window.openNothingExport(); } catch (error) { diagnostic(error); }
  };
  window.reportNothingViewerStartup();
}
void mount().catch(error => {
  const message = messageOf(error);
  startupFailed = true;
  clearOpeningPicture();
  startupStatus.textContent = 'Could not open the project.';
  cancelStartup.textContent = 'Close';
  toast.error(message, { duration: Infinity });
  window.reportNothingViewerStartup(message);
});
