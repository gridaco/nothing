import type { EditorState, MediaItem, MediaPicture, ViewerBridge } from '@n4/host-kit/types';
import { mountViewer } from '@n4/host-kit/viewer';
import { mountMediaPane, type MediaSource } from '@n4/host-kit/media';
import { mountPropertiesPane } from '@n4/host-kit/properties';
import { formatElapsedTime, magneticEditing, trackEditing } from '@n4/host-kit/timeline';
import { ArrowUp, createIcons, MessageSquare, Pause, Play, Redo2, RotateCw, Save, Share, Undo2 } from 'lucide';
import { assistantAgentIcons, assistantAgentNames, type AssistantAgent, type AssistantLauncher } from '../assistant/types.ts';
import { createCommentCapture } from './editor-comment-capture.ts';
import { mountEditorComments } from './editor-comments.ts';
import { mountMarkerDetails } from './marker-details.tsx';
import { mountPanelDivider } from './panel-divider.ts';

declare global {
  interface Window {
    n4Viewer: ViewerBridge;
    openN4Export(): Promise<void>;
    reportN4ViewerStartup(error?: string): void;
    n4AssistantLauncher: AssistantLauncher;
  }
}
const bridge = window.n4Viewer;
const params = new URL(location.href).searchParams;
if (params.get('insetTitleBar') === '1') {
  document.querySelector<HTMLElement>('[data-role=viewer-toolbar]')!.dataset.windowChrome = 'inset';
}
const play = document.querySelector<HTMLButtonElement>('[data-role=play]')!;
const playLabel = play.querySelector('span')!;
const stageName = document.querySelector<HTMLElement>('[data-role=stage-name]')!;
const reopen = document.querySelector<HTMLButtonElement>('[data-role=reopen]')!;
const exportButton = document.querySelector<HTMLButtonElement>('[data-role=export]')!;
const status = document.querySelector<HTMLElement>('[data-role=status-bar] [role=status]')!;
const title = document.querySelector<HTMLElement>('h1')!;
const timecode = document.querySelector<HTMLOutputElement>('[data-role=timecode]')!;
const previewCanvas = document.querySelector<HTMLCanvasElement>('[data-role=preview]')!;
const previewPane = document.querySelector<HTMLElement>('[data-role=preview-pane]')!;
const zoom = document.querySelector<HTMLSelectElement>('[data-role=zoom]')!;
const otherZoom = zoom.querySelector<HTMLOptionElement>('option[value=other]')!;
const hudCanvas = document.querySelector<HTMLCanvasElement>('[data-role=preview-hud]')!;
const editorActions = document.querySelector<HTMLElement>('[data-role=editor-actions]')!;
const undo = document.querySelector<HTMLButtonElement>('[data-role=undo]')!;
const redo = document.querySelector<HTMLButtonElement>('[data-role=redo]')!;
const save = document.querySelector<HTMLButtonElement>('[data-role=save]')!;
const saveLabel = save.querySelector<HTMLElement>('[data-role=save-label]')!;
const timelineRoot = document.querySelector<HTMLElement>('[data-role=timeline-root]')!;
const mediaRoot = document.querySelector<HTMLElement>('[data-role=media-pane]')!;
const mediaDivider = document.querySelector<HTMLElement>('[data-role=media-divider]')!;
const propertiesRoot = document.querySelector<HTMLElement>('[data-role=properties-pane]')!;
const assistantButton = document.querySelector<HTMLButtonElement>('[data-role=assistant-toggle]')!;
const propertiesDivider = document.querySelector<HTMLElement>('[data-role=properties-divider]')!;
const stage = document.querySelector<HTMLElement>('[data-role=viewer-stage]')!;
const layout = document.body;
const lengthOf = (property: string) => parseFloat(getComputedStyle(layout).getPropertyValue(property));
// The timeline takes what the picture can spare, and the browser and the inspector what the viewer can spare.
const dividers = [
  mountPanelDivider(layout, document.querySelector<HTMLElement>('[data-role=timeline-divider]')!, {
    property: '--timeline-height', pane: timelineRoot, axis: 'height', after: true,
    min: () => lengthOf('--timeline-min-height'),
    max: () => Math.max(lengthOf('--timeline-min-height'), timelineRoot.clientHeight + stage.clientHeight - lengthOf('--preview-min-height')),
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
type StatusMessage = { text: string; level: 'info' | 'warning' | 'error' };
const STATUS_DURATION_MS = 6000;
let documentStatus: StatusMessage | undefined;
let transientStatus: StatusMessage | undefined;
let statusTimeout: number | undefined;
window.addEventListener('pagehide', () => {
  for (const dispose of dividers) dispose();
  window.clearTimeout(statusTimeout);
}, { once: true });

function renderStatus() {
  const current = transientStatus ?? documentStatus;
  const text = current?.text ?? '';
  if (status.textContent !== text) status.textContent = text;
  if (status.title !== text) status.title = text;
  if (status.dataset.level !== current?.level) {
    if (current) status.dataset.level = current.level;
    else delete status.dataset.level;
  }
}
function report(text: string, level: StatusMessage['level'] = 'info') {
  transientStatus = { text, level };
  renderStatus();
  window.clearTimeout(statusTimeout);
  statusTimeout = window.setTimeout(() => {
    transientStatus = undefined;
    renderStatus();
  }, STATUS_DURATION_MS);
}
function messageOf(error: unknown) {
  return error instanceof Error ? error.message : String(error);
}
function diagnostic(error: unknown) {
  report(messageOf(error), 'error');
}

let skimmed = false;
async function mount() {
  createIcons({ icons: { ArrowUp, MessageSquare, Pause, Play, Redo2, RotateCw, Save, Share, Undo2 }, attrs: { 'aria-hidden': 'true' } });
  let refreshing = false;
  let editorState: EditorState | undefined;
  function updateEditorControls() {
    editorActions.hidden = !editorState;
    previewCanvas.toggleAttribute('data-editable', !!editorState);
    undo.disabled = refreshing || !editorState?.canUndo || editorState.conflict;
    redo.disabled = refreshing || !editorState?.canRedo || editorState.conflict;
    // A session that writes as it goes has nothing to save by hand. The button says
    // so, and is pressed only to try a write again that did not happen.
    const auto = !!editorState?.autosave;
    const failed = auto && !!editorState?.unsaved;
    save.dataset.saving = !auto ? 'manual' : failed ? 'unsaved' : 'saved';
    saveLabel.textContent = !auto ? 'Save' : failed ? 'Not saved' : 'Saved';
    save.title = !auto ? 'Save project' : failed ? editorState!.unsaved! : 'Every edit is saved as it is made';
    save.disabled = refreshing || !editorState?.dirty || editorState.conflict || (auto && !failed);
    if (editorState?.conflict) {
      documentStatus = { text: 'The project changed on disk while you had unsaved edits.', level: 'error' };
    } else if (editorState?.unsaved) {
      documentStatus = { text: 'Could not save the project. ' + editorState.unsaved, level: 'error' };
    } else {
      documentStatus = undefined;
    }
    renderStatus();
  }
  function setRefreshing(active: boolean) {
    refreshing = active;
    play.disabled = active;
    reopen.disabled = active;
    exportButton.disabled = active;
    updateEditorControls();
  }
  const viewer = await mountViewer(bridge, {
    preview: previewCanvas,
    hud: hudCanvas,
    timeline: timelineRoot,
    mountMarkerDetails,
    frame: Number(params.get('frame')) || 0,
    editing: params.get('editing') === 'tracks' ? trackEditing : magneticEditing,
    onPicture(frame, _running, doc) { timecode.textContent = formatElapsedTime(frame, doc.snapshot.fps); },
    onTransformPreviewTiming: params.has('measureTransformPreview') ? timing => {
      previewCanvas.dispatchEvent(new CustomEvent('n4.transformTiming', { detail: timing }));
    } : undefined,
    onPlayback(active) {
      playLabel.textContent = active ? 'Pause' : 'Play';
      play.dataset.playing = String(active);
      play.title = active ? 'Pause (Space)' : 'Play (Space)';
    },
    onRefreshing: setRefreshing,
    onEditorState(state) {
      editorState = state;
      updateEditorControls();
    },
    onZoom({ level, fitted }) {
      // A level reached by a pinch is not in the list. Show it without offering it.
      const listed = [...zoom.options].find(option => Number(option.value) === level);
      otherZoom.textContent = Math.round(level * 100) + '%';
      zoom.value = fitted ? 'fit' : listed ? listed.value : 'other';
      zoom.dataset.level = String(level);
    },
    onRefresh(doc) {
      title.textContent = doc.snapshot.name;
      if (!skimmed) stageName.textContent = doc.snapshot.name;
    },
    onEditorFeedback: feedback => report(feedback.message, 'warning'),
    // An edit dropped because the film changed outside under it is told, and is no failure.
    onNotice: text => report(text, 'warning'),
    onError: diagnostic,
  });
  title.textContent = stageName.textContent = viewer.document.snapshot.name;
  setRefreshing(refreshing);
  play.onclick = () => { if (viewer.playing) viewer.pause(); else void viewer.play(); };
  zoom.disabled = false;
  zoom.onchange = () => {
    if (zoom.value === 'fit') viewer.zoom.fit();
    else if (zoom.value !== 'other') viewer.zoom.to(Number(zoom.value));
    // Leave the keyboard with the film, so Space still plays.
    zoom.blur();
  };
  let mediaPane: ReturnType<typeof mountMediaPane> | undefined;
  if (viewer.media) {
    // The kit lists what the film can place and decides what a drag means. This only gives it room.
    mediaRoot.hidden = mediaDivider.hidden = false;
    // The viewer names what it shows: the film, or the entry being skimmed.
    const source = viewer.media;
    const named: MediaSource = Object.assign(Object.create(source) as MediaSource, {
      show(item: MediaItem | null, picture: MediaPicture | null) {
        source.show?.(item, picture);
        skimmed = !!(item && picture);
        stageName.textContent = skimmed ? item!.name : viewer.document.snapshot.name;
      },
    });
    const media = mountMediaPane(mediaRoot, named, diagnostic);
    mediaPane = media;
    window.addEventListener('pagehide', () => media.dispose(), { once: true });
  }
  if (viewer.properties) {
    // The kit lists what the selected layer has and draws a field for each. This only gives it room.
    propertiesRoot.hidden = propertiesDivider.hidden = false;
    const properties = mountPropertiesPane(propertiesRoot, viewer.properties, diagnostic);
    window.addEventListener('pagehide', () => properties.dispose(), { once: true });
  }
  if (viewer.editor) {
    const launcher = window.n4AssistantLauncher;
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
    if (viewer.inspect) {
      const dispose = mountEditorComments({
        ...createCommentCapture(viewer.inspect, viewer.timeline),
        preview: previewPane, picture: previewCanvas, timeline: timelineRoot, media: mediaRoot, assistant: launcher,
        mediaContext: at => mediaPane?.itemAt(at),
        preparePreview() { if (viewer.playing) viewer.pause(); },
        editingText: () => !!editorState?.textEdit, typesText,
        notice: text => report(text, 'warning'),
      });
      window.addEventListener('pagehide', dispose, { once: true });
    }
    undo.onclick = () => { void viewer.editor!.undo().catch(diagnostic); };
    redo.onclick = () => { void viewer.editor!.redo().catch(diagnostic); };
    save.onclick = () => { void viewer.editor!.save().then(() => report('Saved'), diagnostic); };
  }
  document.addEventListener('keydown', event => {
    // Canvas text keeps its own undo until it is committed as one document edit.
    if (viewer.editor && !event.defaultPrevented && !event.isComposing && !editorState?.textEdit &&
        (event.metaKey || event.ctrlKey) && !event.repeat) {
      const key = event.key.toLowerCase();
      const action = key === 's' ? save : key === 'y' || (key === 'z' && event.shiftKey) ? redo : key === 'z' ? undo : undefined;
      if (action) {
        event.preventDefault();
        action.click();
        return;
      }
    }
  });
  // Shift+1 and Shift+Z fit the picture. Shift+0 shows it at true size.
  window.addEventListener('keydown', event => {
    if (!event.shiftKey || event.metaKey || event.ctrlKey || event.altKey || event.repeat || typesText(event.target)) return;
    if (event.code === 'Digit1' || event.code === 'KeyZ') viewer.zoom.fit();
    else if (event.code === 'Digit0') viewer.zoom.to(1);
    else return;
    event.preventDefault();
  });
  // Space plays and pauses wherever the focus is, except where it types a space.
  // A focused button would otherwise take it as a click.
  function typesText(target: EventTarget | null) {
    if (!(target instanceof HTMLElement)) return false;
    if (target.isContentEditable || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
    return target instanceof HTMLInputElement &&
      !['button', 'checkbox', 'radio', 'range', 'submit', 'reset', 'color', 'file', 'image'].includes(target.type);
  }
  function transportKey(event: KeyboardEvent) {
    if (event.code !== 'Space' || event.metaKey || event.ctrlKey || event.altKey || typesText(event.target) ||
        event.target === assistantButton || (event.target instanceof Element && event.target.closest('[data-editor-comment-ui]'))) return;
    event.preventDefault();
    event.stopPropagation();
    if (event.type === 'keydown' && !event.repeat) play.click();
  }
  window.addEventListener('keydown', transportKey, { capture: true });
  window.addEventListener('keyup', transportKey, { capture: true });
  document.addEventListener('visibilitychange', () => { if (document.hidden) viewer.pause(); });
  reopen.onclick = () => { void viewer.reopen().catch(diagnostic); };
  exportButton.onclick = async () => {
    viewer.pause();
    try { await window.openN4Export(); } catch (error) { diagnostic(error); }
  };
  window.addEventListener('pagehide', () => viewer.dispose(), { once: true });
  window.reportN4ViewerStartup();
}
void mount().catch(error => {
  transientStatus = undefined;
  documentStatus = { text: messageOf(error), level: 'error' };
  renderStatus();
  window.reportN4ViewerStartup(documentStatus.text);
});
