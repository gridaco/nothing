// Browser entry for a parent mounting Nothing editor surfaces in its own layout.
import type { EditorCommand, EditorFeedback, EditorResult, EditorState, EditorTarget, LayerRef, MediaDrop, MediaItem, MediaPicture, Picture, PointTool, PropertyList, PropertyValue, ReopenedDocument, RevisionChange, ResizeMode, TextEditAction, TextEditState, TransformPicture, TransformPictureTiming, TransformPropertyValues, TransformState, ViewerBridge, ViewerDocument, ViewportInput, ViewportInputEvent, ViewportPosition } from '../client/types.ts';
import { sameEditorTarget } from '../client/types.ts';
import { continuesSession, LiveReload } from '../client/live-reload.ts';
import { TimelineController, type EditingModel, type Hit, type KeyedLayer, type Placement, type SeekIntent, type TimelineHeights } from '../timeline/index.ts';
export { connectViewer, refusedShaders, RenderRequestError, unwrapRenderFailure, type ViewerWire, type RenderFailureReply } from '../client/render-result.ts';
import { requestError } from '../client/render-result.ts';
import { mountPreview, imageData, isDraft, REST_MS } from './preview.ts';
import { mountTimeline as mountTimelineView, type OwnSlide } from './timeline.ts';
import type { SkimHold } from './skim-pointer.ts';
export type { SkimHold } from './skim-pointer.ts';
import { carryFilmstrips, createPlacementEdits, type PlacementEdit } from './placement-edits.ts';
import { editableMarker, mountMarkerEditor, requireCurrentMarker, type MarkerIdentity, type MountMarkerDetails } from './timeline-markers.ts';
export type { MarkerDetails, MarkerIdentity, MountMarkerDetails } from './timeline-markers.ts';
import { mountEditorHud } from './editor-hud.ts';
import { mountMarquee } from './marquee.ts';
import { PreviewViewport } from './viewport.ts';
import { handleCursor } from './transform-cursor.ts';
import { after, fromRows, gestureMatrix, inverse, type Matrix } from './transform-preview.ts';
import { guessedLanding, landedGhosts, pictureBox, trackDrop } from './media-drop.ts';
import type { MediaSource } from './media-pane.ts';
import type { PropertyPointControls, PropertyPreview, PropertyRun, PropertySource } from './properties-pane.ts';
import { labelOf } from './property-fields.ts';
import { inTextBounds, mountTextEdit } from './text-edit.ts';

type Revision = Pick<ViewerDocument, 'sessionId' | 'revision'>;
type ViewPoint = [number, number];
type HitTest = Extract<EditorCommand, { op: 'hitTest' }>;

export interface EditorViewSnapshot extends Revision {
  scope: string;
  frame: number;
  fps: [number, number];
  selections: readonly EditorTarget[];
}

/** The accepted picture and its geometry at the time it was inspected. */
export interface EditorPreviewSnapshot extends EditorViewSnapshot {
  picture: Picture;
  /** Authored coordinate extent for picking and region annotations. */
  pictureSize: ViewPoint;
  bounds: DOMRect;
  toPicture(client: ViewPoint): ViewPoint;
  /** Picture pixels per CSS pixel. */
  pixel: number;
}

export interface EditorViewInspection {
  document(): EditorViewSnapshot | undefined;
  preview(): EditorPreviewSnapshot | undefined;
  hitPreview(snapshot: EditorPreviewSnapshot, point: ViewPoint): Promise<EditorResult<HitTest> | undefined>;
  timelineAt(client: ViewPoint): { document: EditorViewSnapshot; hit: Hit; frame: number } | undefined;
  isCurrent(revision: Revision): boolean;
}

/** `level` counts screen pixels for one picture pixel, so one is true size. */
export interface PreviewZoom { level: number; fitted: boolean }

export interface TransformPreviewTiming {
  gesture: number;
  sequence: number;
  native?: TransformPictureTiming;
  bridgePullMs: number;
  canvasSubmitMs: number;
}

export interface PreviewOptions {
  /**
   * The canvas that shows the film. The viewer places it inside its parent
   * element, which is the pane the picture is zoomed and panned in. The pane
   * should be positioned and should hide what overflows it.
   */
  preview: HTMLCanvasElement;
  /** A canvas that covers the same pane. The outline is drawn on it in screen pixels. */
  hud?: HTMLCanvasElement;
  frame?: number;
  onPicture?: (frame: number, playing: boolean, document: ViewerDocument) => void;
  /** Failure of the current parked picture request before any picture has been shown. Defaults to onError. */
  onFirstPictureError?: (error: unknown) => void;
  onPlayback?: (playing: boolean) => void;
  onRefreshing?: (refreshing: boolean) => void;
  onRefresh?: (document: ViewerDocument, change: RevisionChange) => void;
  onEditorState?: (state: EditorState) => void;
  /** Opt in to timing the picture pull and submission for each shown tentative pose. */
  onTransformPreviewTiming?: (timing: TransformPreviewTiming) => void;
  onZoom?: (zoom: PreviewZoom) => void;
  /** Shot edge, media drop and delete policy. Defaults to `magneticEditing`. */
  editing?: EditingModel;
  /** Presentation of marker details opened without a mounted timeline. */
  mountMarkerDetails?: MountMarkerDetails;
  /** Receive one piece of editor feedback after its state is applied. Presentation belongs to the host. */
  onEditorFeedback?: (feedback: EditorFeedback) => void;
  /** Something a person should be told that is no failure. Without this it goes to `onError`. */
  onNotice?: (text: string) => void;
  onError: (error: unknown) => void;
}

export interface TimelineOptions {
  timeline: HTMLElement;
  /** Fixed track-label column width in CSS pixels. */
  timelineGutterWidth?: number;
  /** Layout overrides in CSS pixels. Each omitted height uses the kit default. */
  timelineHeights?: TimelineHeights;
  /** Hold the current skim across a host-owned pointer interaction. */
  timelineSkimHold?: SkimHold;
  /** Presentation of marker details opened from or alongside this timeline. */
  mountMarkerDetails?: MountMarkerDetails;
}

export interface ViewerOptions extends PreviewOptions, TimelineOptions {}

export interface EditorCommandState {
  readonly frame: number;
  readonly playing: boolean;
  /** The accepted whole-film loop preference. Absent on transports without loop playback. */
  readonly loopPlayback?: boolean;
  readonly canUndo: boolean;
  readonly canRedo: boolean;
}

export async function mountViewer(bridge: ViewerBridge, options: ViewerOptions) {
  // A save may arrive between opening the native session and mounting its surfaces.
  let changedWhileOpening = false;
  let onChange = () => { changedWhileOpening = true; };
  const unsubscribe = bridge.onProjectChange?.(() => onChange());
  try {
    const initial = await bridge.inspect();
    const state = await readEditorState(bridge, initial);
    const { viewer, externalChange } = mountDocument(bridge, options, initial, state, unsubscribe);
    onChange = externalChange;
    if (changedWhileOpening) externalChange();
    return viewer;
  } catch (error) {
    unsubscribe?.();
    throw error;
  }
}

async function readEditorState(bridge: ViewerBridge, document: ViewerDocument) {
  if (!document.editable || !bridge.editor) return;
  const response = await bridge.editor({ op: 'getState' });
  if ('error' in response) throw new Error(response.error.message);
  return response.result;
}

type MountedDocument = ReturnType<typeof mountDocument>;

/** One document on a host-granted connection, with an optional mounted view. */
export class Editor {
  private readonly bridge: ViewerBridge;
  private accepted!: ViewerDocument;
  private attached?: MountedDocument;
  private parked?: number;
  private loopPlayback = false;
  private inputVersion = 0;
  private reconciledVersion = 0;
  private tail = Promise.resolve();
  private closing?: Promise<void>;
  private unsubscribe?: () => void;
  private readonly listeners = new Set<(document: ViewerDocument) => void>();
  private readonly stateListeners = new Set<(state: EditorCommandState) => void>();

  private constructor(bridge: ViewerBridge) {
    this.bridge = bridge;
    this.unsubscribe = bridge.onProjectChange?.(() => {
      this.inputVersion++;
      if (this.attached) this.reconcile(this.attached);
    });
  }

  static async open(bridge: ViewerBridge) {
    const editor = new Editor(bridge);
    try {
      editor.accepted = await bridge.inspect();
      return editor;
    } catch (error) {
      editor.unsubscribe?.();
      throw error;
    }
  }

  get document() { return this.accepted; }

  /** Observe subsequent accepted documents. Read document for the current value. */
  subscribe(listener: (document: ViewerDocument) => void) {
    this.requireOpen();
    this.listeners.add(listener);
    return () => { this.listeners.delete(listener); };
  }

  /** Current playhead and command availability. Read after mounting a preview. */
  get state(): EditorCommandState { return this.requireMounted().readState(); }

  /** Shared timeline state for a mounted preview, including before its plot attaches. */
  get timeline(): TimelineController { return this.requireMounted().viewer.timeline; }

  /** Observe changes to command state, including changes without a document revision. */
  subscribeState(listener: (state: EditorCommandState) => void) {
    this.requireOpen();
    this.stateListeners.add(listener);
    return () => { this.stateListeners.delete(listener); };
  }

  /** Set whether playback repeats at the natural end of the film. */
  async setLoopPlayback(enabled: boolean): Promise<void> {
    this.requireOpen();
    if (typeof enabled !== 'boolean') throw new TypeError('Expected a boolean loop playback setting');
    const sessionId = this.accepted.sessionId;
    await this.enqueue(async () => {
      this.requireOpen();
      if (this.accepted.sessionId !== sessionId) throw new Error('Viewer session changed');
      if (!this.accepted.supportsLoopPlayback || !this.bridge.setLoopPlayback)
        throw new Error('Loop playback is unavailable');
      const accepted = await this.bridge.setLoopPlayback(enabled, sessionId);
      this.requireOpen();
      if (this.accepted.sessionId !== sessionId) throw new Error('Viewer session changed');
      if (accepted !== enabled) throw new Error('Viewer returned a mismatched loop playback acknowledgement');
      if (this.loopPlayback === accepted) return;
      this.loopPlayback = accepted;
      this.attached?.publishState();
    });
  }

  /** Set the playhead and schedule an exact picture for the mounted preview. */
  seek(frame: number) { this.requireMounted().viewer.seek(frame); }

  /** Play on the current preview. Resolves when playback ends or is interrupted. */
  async play() { await this.requireMounted().viewer.play(); }

  /** Stop playback and park the playhead. */
  pause() { this.requireMounted().viewer.pause(); }

  async undo() { await this.requireEditable().undo(); }
  async redo() { await this.requireEditable().redo(); }
  async save() { await this.requireEditable().save(); }
  /** Rename the root timeline or the timeline at a composition occurrence. */
  async renameTimeline(name: string, scope?: string) {
    await this.requireEditable().renameTimeline(name, scope);
  }

  private requireMounted() {
    this.requireOpen();
    if (!this.attached) throw new Error('Editor has no mounted preview');
    return this.attached;
  }

  private requireEditable() {
    const actions = this.requireMounted().viewer.editor;
    if (!actions) throw new Error('Editor document is read-only');
    return actions;
  }

  private accept(document: ViewerDocument) {
    const previous = this.accepted;
    if (document.sessionId === previous.sessionId && document.revision <= previous.revision) return;
    if (document.sessionId !== previous.sessionId) this.loopPlayback = false;
    this.accepted = document;
    this.attached?.publishState();
    for (const listener of this.listeners) listener(document);
  }

  private requireOpen() {
    if (this.closing) throw new Error('Editor is closed');
  }

  private enqueue<T>(run: () => T | Promise<T>) {
    const next = this.tail.then(run);
    this.tail = next.then(() => {}, () => {});
    return next;
  }

  private reconcile(mounted: MountedDocument) {
    const version = this.inputVersion;
    void mounted.externalChange()?.then(() => {
      if (this.attached === mounted) this.reconciledVersion = Math.max(this.reconciledVersion, version);
    }, () => {});
  }

  /** Mount the existing preview and timeline; a prior preview must have been detached. */
  async mountViewer(options: ViewerOptions) { return (await this.attach(options)).viewer; }

  /** Mount Nothing's preview. The timeline may be mounted separately. */
  async mountPreview(options: PreviewOptions) { return (await this.attach(options)).preview; }

  /** Attach Nothing's timeline to the mounted preview's session. Only one timeline may be attached. */
  mountTimeline(options: TimelineOptions) {
    return this.enqueue(() => this.requireMounted().attachTimeline(options));
  }

  /** Reread the mounted timeline's CSS palette on the next animation frame. */
  refreshTimelinePalette() {
    this.attached?.viewer.refreshTimelinePalette();
  }

  /** Move the timeline skim at client coordinates, or clear it with null. */
  setTimelineSkim(client: ViewPoint | null): void {
    this.attached?.viewer.setTimelineSkim(client);
  }

  /** Highlight a layer in the mounted HUD. Pass null to release the highlight. */
  setHover(layer: LayerRef | null): void {
    this.attached?.preview.setHover(layer);
  }

  /** Present an editable marker in the active scope. Returns false if unavailable. */
  openMarkerDetails(marker: MarkerIdentity): boolean {
    if (this.closing) return false;
    return this.attached?.viewer.openMarkerDetails(marker) ?? false;
  }

  /** Remove the timeline and settle its pending edits. Playback on the preview can continue. */
  unmountTimeline() {
    return this.enqueue(async () => {
      this.requireOpen();
      await this.attached?.detachTimeline();
    });
  }

  private attach(options: PreviewOptions & Partial<TimelineOptions>) {
    return this.enqueue(async () => {
      this.requireOpen();
      if (this.attached) throw new Error('Editor already has a mounted viewer');

      const state = await readEditorState(this.bridge, this.accepted);
      this.requireOpen();
      const mounted = mountDocument(this.bridge, {
        ...options,
        frame: options.frame ?? this.parked ?? state?.frame,
        onRefresh: (document, change) => {
          this.accept(document);
          options.onRefresh?.(document, change);
        },
      }, this.accepted, state, undefined, {
        loopPlayback: () => this.accepted.supportsLoopPlayback && this.bridge.setLoopPlayback ? this.loopPlayback : undefined,
        publish: state => {
          if (this.attached === mounted && !this.closing)
            for (const listener of this.stateListeners) listener(state);
        },
      });
      if (this.closing) {
        await mounted.dispose();
        this.requireOpen();
      }
      this.attached = mounted;
      mounted.viewer.dispose = () => { void this.enqueue(() => this.detach(mounted)).catch(options.onError); };
      if (this.inputVersion !== this.reconciledVersion) this.reconcile(mounted);
      return mounted;
    });
  }

  private async detach(mounted = this.attached) {
    if (!mounted || mounted !== this.attached) return;
    this.parked = mounted.viewer.timeline.cursor;
    this.attached = undefined;
    await mounted.dispose();
    // A command issued before detachment can have committed in the worker.
    // Checking for that commit must not reopen a stopped Electron session.
    if (!this.closing) {
      const document = await (this.bridge.inspectCurrent ? this.bridge.inspectCurrent() : this.bridge.inspect());
      if (document && !this.closing) this.accept(document);
    }
  }

  /** Detach the view and settle its outstanding edits before another mount. */
  unmountViewer(): Promise<void> {
    return this.enqueue(() => this.detach());
  }

  /** Release the view, document subscription and, when supported, the connection. */
  close(): Promise<void> {
    if (this.closing) return this.closing;
    const completion = Promise.withResolvers<void>();
    this.closing = completion.promise;
    const finish = async () => {
      try {
        this.unsubscribe?.();
      } finally {
        this.listeners.clear();
        this.stateListeners.clear();
        const detached = this.detach();
        // Release the connection while draining the view and any pending mount.
        // The native close deadline can then interrupt requests waiting on the worker.
        const released = Promise.resolve().then(() => this.bridge.close?.());
        const settled = await Promise.allSettled([this.tail, detached, released]);
        const failure = settled.find(result => result.status === 'rejected');
        if (failure) throw failure.reason;
      }
    };
    void finish().then(completion.resolve, completion.reject);
    return completion.promise;
  }
}

type ViewerEditorCommand = Extract<EditorCommand, {
  op: 'select' | 'enterScope' | 'renameTimeline' | 'setTrackEnabled' | 'undo' | 'redo' | 'save' | 'reload' |
    'beginPlacementMove' | 'updatePlacementMove' | 'finishPlacementMove' | 'cancelPlacementMove' |
    'viewportInput' | 'setHover' | 'clearHover' | 'nudgeSelection' | 'setProperty' | 'endRun' | 'setKeyed' | 'moveKey' |
    'removeKey' | 'setEasing' | 'placeMedia' | 'remove' | 'addMarker' | 'setMarker' |
    'beginTextEdit' | 'textEditInput' | 'textEditPoint' | 'finishTextEdit' | 'setResizeMode' |
    'setPointTool' | 'centerPivot' | 'setGeometryAnchor'
}>;

function mayReplacePreview(request: ViewerEditorCommand, state: EditorState) {
  switch (request.op) {
    case 'renameTimeline': return true;
    case 'remove': return (request.targets ?? state.selections).some(target => target.kind !== 'marker');
    case 'undo': return state.undoReplacesPreview ?? state.canUndo;
    case 'redo': return state.redoReplacesPreview ?? state.canRedo;
    default: return false;
  }
}

let viewportPointerSequence = 0;

function mountDocument(
  bridge: ViewerBridge, options: PreviewOptions & Partial<TimelineOptions>, initial: ViewerDocument,
  startingEditor?: EditorState, unsubscribe?: () => void,
  commandState?: { loopPlayback: () => boolean | undefined; publish: (state: EditorCommandState) => void },
) {
  let doc = initial;
  let pictureRevision = initial.revision;
  let editor = startingEditor;
  let publishedEditor: EditorState | undefined;
  let playing = false;
  let seeking = false;
  let refreshing = false;
  let disposed = false;
  type TimelineAttachment = {
    element: HTMLElement;
    view: ReturnType<typeof mountTimelineView>;
    abort: AbortController;
  };
  let attachment: TimelineAttachment | undefined;
  let previewMarkers: { open: ReturnType<typeof mountMarkerEditor>; abort: AbortController } | undefined;
  let bindTimelineDrop: ((attachment: TimelineAttachment) => void) | undefined;
  let editing = false;
  let deferredSeek: number | undefined;
  let parkedInSource = false;
  let displayedFrame: number | undefined;
  let displayedRevision: number | undefined;
  let showingMedia = false;
  let editorQueue = Promise.resolve();
  /** Told when what the film can place may have changed. */
  const mediaListeners = new Set<() => void>();
  const mediaChanged = () => { for (const listener of mediaListeners) listener(); };
  /** Told when the selection, a value of a layer or the playhead under a keyed value may have changed. */
  const propertyListeners = new Set<() => void>();
  const propertyPreviewListeners = new Set<(preview: PropertyPreview | undefined) => void>();
  const pointControlsListeners = new Set<(controls: PropertyPointControls) => void>();
  let propertiesOf: string | undefined;
  let propertyPreview: (PropertyPreview & { of: string; gesture?: number; sequence?: number }) | undefined;
  let cancelledPropertyPointer: number | undefined;
  /** The last list of the selection's values, asked once for the pane and the timeline. */
  let listing: { of: string; frame: number; list: Promise<PropertyList | undefined> } | undefined;
  /** Whether that list has a keyed value, which is another value at another frame. */
  let keyedShown = false;
  let plainCopySelected = false;
  /** Lists asked for and not yet answered. A film that plays asks for one at a time. */
  let listsWaiting = 0;
  let sceneKeyRequest: (Revision & { scope: string }) | undefined;
  let sceneKeyReads = Promise.resolve();
  /** Values being dragged. One busy span covers each run. */
  let scrubs = 0;
  const placementEdits = createPlacementEdits(runEditor, () => !!editor?.placementMove, active => {
    // Native trim previews the edge while held. Restore the parked picture on release.
    if (!active && editor && editor.frame !== timeline.cursor) deferredSeek ??= timeline.cursor;
    updateBusy();
  }, options.onError);
  /**
   * The outline follows the pointer while a handle is held. `base` is the
   * engine's accepted transform. `estimate` is the host's estimate for that
   * same input, so an unaccepted step only leads by the newly traveled delta.
   */
  const lead: { grab?: TransformState; base?: Matrix; estimate?: Matrix } = {};
  let acceptViewportState: ((state: EditorState, installed: boolean) => void) | undefined;
  let refreshPointer: (() => void) | undefined;
  let setAddressedHover: ((layer: LayerRef | null) => void) | undefined;
  let disposePointer: (() => Promise<void> | undefined) | undefined;
  const hud = editor && options.hud && bridge.hud ? mountEditorHud(options.hud, bridge, options.onError) : undefined;
  const abort = new AbortController();
  const surface = options.preview;
  const parent = surface.parentElement;
  if (!parent) throw new Error('The preview canvas needs a parent element to be zoomed and panned in');
  const pane: HTMLElement = parent;
  const resizeMode = editor && bridge.editor ? document.createElement('select') : undefined;
  const resizeInterval = resizeMode ? document.createElement('output') : undefined;
  const editPivot = resizeMode ? document.createElement('button') : undefined;
  if (resizeMode && resizeInterval && editPivot) {
    const tools = document.createElement('div');
    tools.className = 'nothing-transform-tools';
    Object.assign(tools.style, { position: 'absolute', right: '8px', top: '8px', zIndex: '3',
      display: 'flex', gap: '6px', alignItems: 'center' });
    editPivot.type = 'button';
    editPivot.className = 'nothing-edit-pivot';
    editPivot.textContent = 'Edit pivot';
    editPivot.dataset.role = 'edit-pivot';
    editPivot.hidden = true;
    editPivot.addEventListener('click', () => {
      void setPointTool(editor?.pointTool === 'pivot' ? undefined : 'pivot').catch(options.onError);
    }, { signal: abort.signal });
    resizeInterval.className = 'nothing-resize-interval';
    resizeInterval.setAttribute('aria-live', 'polite');
    Object.assign(resizeInterval.style, {
      position: 'absolute', right: '8px', top: '34px', zIndex: '3', pointerEvents: 'none',
      color: 'CanvasText', backgroundColor: 'Canvas', borderRadius: '4px', padding: '2px 6px',
    });
    resizeInterval.hidden = true;
    resizeMode.dataset.role = 'resize-mode';
    resizeMode.setAttribute('aria-label', 'Resize tool and time scope');
    resizeMode.className = 'nothing-resize-mode';
    for (const [value, label] of [
      ['scale', 'Scale'],
      ['geometryAtPlayhead', 'Resize geometry at playhead'],
      ['geometryWholeShot', 'Resize geometry for whole shot'],
    ]) {
      const option = document.createElement('option');
      option.value = value;
      option.textContent = label;
      resizeMode.append(option);
    }
    resizeMode.value = editor?.resizeMode ?? 'scale';
    for (const type of ['pointerdown', 'wheel'] as const)
      tools.addEventListener(type, event => event.stopPropagation(), { signal: abort.signal });
    resizeMode.addEventListener('change', () => {
      const mode = resizeMode.value as ResizeMode;
      void runEditor(revision => {
        if (resizeMode.disabled) {
          resizeMode.value = editor?.resizeMode ?? 'scale';
          return;
        }
        return { op: 'setResizeMode', revision, mode };
      }).catch(error => {
        resizeMode.value = editor?.resizeMode ?? 'scale';
        options.onError(error);
      });
    }, { signal: abort.signal });
    tools.append(editPivot, resizeMode);
    pane.append(tools, resizeInterval);
    abort.signal.addEventListener('abort', () => {
      tools.remove();
      resizeInterval.remove();
    }, { once: true });
  }
  const initialCursor = pane.style.cursor;
  let shownCursor = initialCursor;
  function showCursor(css: string) {
    if (css === shownCursor) return;
    pane.style.cursor = shownCursor = css;
  }
  abort.signal.addEventListener('abort', () => { pane.style.cursor = initialCursor; }, { once: true });
  // The authored view positions both the sampled film and the separately painted HUD.
  const viewport = new PreviewViewport(doc.size);
  const textEdit = editor && bridge.editorPreview && mountTextEdit(pane, viewport, sendTextAction, commit => {
    void finishText(commit).catch(options.onError);
  });
  type TextView = {
    docSession: string; revision: number; frame: number; id: number;
    sequence: number; after: number; receiving: boolean;
    shown?: TextEditState; arrived?: TransformPicture;
    chrome: Map<number, TextEditState>;
  };
  let textView: TextView | undefined;
  let finishingText: Promise<void> | undefined;
  let textNotice: string | undefined;
  let clearTextPointer: (() => void) | undefined;
  let resetTextClicks: (() => void) | undefined;
  let flushTextPointer: (() => void) | undefined;
  let refreshTentativeTarget: (() => void) | undefined;
  let announced: PreviewZoom | undefined;
  let targetFrame: number | undefined;
  function syncPictureTarget() {
    targetFrame = undefined;
    const previous = preview.pictureTargetGeneration;
    preview.setPictureTarget(viewport.targetForDocument(doc.nativePictureOnly));
    if (preview.pictureTargetGeneration === previous) return;
    if (textView) {
      textView.after = 0;
      textView.arrived = undefined;
      receiveTextPicture(textView);
    }
    refreshTentativeTarget?.();
  }
  /** A pointer position in the pane, in CSS pixels. */
  function inPane(event: { clientX: number; clientY: number }, box = pane.getBoundingClientRect()): [number, number] {
    return [event.clientX - box.left - pane.clientLeft, event.clientY - box.top - pane.clientTop];
  }
  function layout() {
    const [width, height] = doc.size, scale = viewport.scale, [x, y] = viewport.origin;
    const style = surface.style;
    style.position = 'absolute';
    style.left = x + 'px';
    style.top = y + 'px';
    style.width = width * scale + 'px';
    style.height = height * scale + 'px';
    // Magnified, the film shows the pixels it has. The outline over it stays sharp.
    style.imageRendering = viewport.zoom > 1 ? 'pixelated' : '';
    if (bridge.setPictureTarget && targetFrame === undefined)
      targetFrame = requestAnimationFrame(syncPictureTarget);
    refreshHud();
    textEdit?.layout();
    refreshPointer?.();
    const zoom = { level: viewport.zoom, fitted: viewport.fitted };
    if (announced?.level !== zoom.level || announced.fitted !== zoom.fitted) options.onZoom?.(announced = zoom);
  }
  const reload = new LiveReload(reopenDocument, {
    onError: options.onError,
    onBusy: updateBusy,
  });
  const timeline = new TimelineController(
    doc.snapshot,
    requestSeek,
    (frame, source) => {
      const sample = source ?? (frame === null ? timeline.sourceSample(timeline.previewFrame) : undefined);
      preview.showSource(sample);
      if (frame === null) preview.clearSkim();
      else if (!sample) preview.skim(frame);
    },
    editor && {
      select(target) {
        const revision = doc.revision;
        void runEditor(() => Array.isArray(target) ? {op: 'select', revision, targets: target} : {op: 'select', revision, target})
          .catch(options.onError);
      },
      enterScope(scope) {
        const revision = doc.revision;
        void runEditor(() => ({op: 'enterScope', revision, scope})).catch(options.onError);
      },
      setTrackEnabled(scope, track, enabled) {
        void runEditor(revision => ({op: 'setTrackEnabled', revision, scope, track, enabled}), true).catch(options.onError);
      },
      addMarker(scope, occurrence, span, label) {
        return runEditor(revision => ({op: 'addMarker', revision, scope, occurrence, span, label}));
      },
      setMarker(marker, span, label) {
        const sessionId = doc.sessionId;
        return runEditor(revision => {
          if (doc.sessionId !== sessionId) throw new Error('Viewer session changed');
          const current = requireCurrentMarker(timeline, marker);
          return {op: 'setMarker', revision, file: current.file, markerId: current.id, span, label};
        });
      },
      ...placementEdits.actions,
      moveKey(layer, property, frame, to) {
        // Settled once the timeline has the keys the move left, or the ones it had.
        return runEditor(revision => ({op: 'moveKey', revision, layer, property, frame, to}), true)
          .catch(options.onError).then(showKeys);
      },
    },
  );
  timeline.usePlotLayout();
  function readState(): EditorCommandState {
    const loopPlayback = commandState?.loopPlayback();
    return { frame: timeline.cursor, playing, canUndo: editor?.canUndo ?? false, canRedo: editor?.canRedo ?? false,
      ...(loopPlayback !== undefined && { loopPlayback }) };
  }
  let publishedState: EditorCommandState | undefined;
  let publishing = false;
  function publishState() {
    if (!commandState || publishing || disposed) return;
    // Installing a native result can change both the controller and history.
    publishing = true;
    queueMicrotask(() => {
      publishing = false;
      if (disposed) return;
      const state = readState();
      if (publishedState?.frame === state.frame && publishedState.playing === state.playing &&
          publishedState.loopPlayback === state.loopPlayback && publishedState.canUndo === state.canUndo &&
          publishedState.canRedo === state.canRedo) return;
      publishedState = Object.freeze(state);
      commandState.publish(publishedState);
    });
  }
  if (commandState)
    abort.signal.addEventListener('abort', timeline.subscribe(publishState), { once: true });
  const shownDiagnostics = new Set<string>();
  let diagnosticsRevision = pictureRevision;
  function reportPicture(picture: import('../client/types.ts').RenderResult) {
    if (diagnosticsRevision !== pictureRevision) {
      diagnosticsRevision = pictureRevision;
      shownDiagnostics.clear();
    }
    for (const diagnostic of picture.diagnostics ?? []) {
      const key = JSON.stringify([diagnostic.code, diagnostic.source, diagnostic.recovery, diagnostic.message]);
      if (shownDiagnostics.has(key)) continue;
      shownDiagnostics.add(key);
      options.onNotice?.(diagnostic.message);
    }
  }
  const preview = mountPreview(options.preview, bridge, doc, {
    rendered: reportPicture,
    sourcePreview() {
      displayedFrame = undefined;
      refreshHud();
      publishPointControls();
    },
    picture(frame, running, revision) {
      displayedFrame = frame;
      displayedRevision = revision;
      if (running) timeline.setPlaybackFrame(frame);
      refreshHud();
      if (!running) refreshPointer?.();
      if (!running) publishPointControls();
      followPlayhead();
      options.onPicture?.(frame, running, doc);
    },
    playback(active, startFrame, ended) {
      playing = active;
      if (active) publishPropertyPreview(undefined);
      else refreshPointer?.();
      attachment?.view.setPlaying(active);
      if (startFrame !== undefined) timeline.setPlaybackFrame(startFrame);
      else if (ended) timeline.finishPlayback();
      if (active && parkedInSource) {
        parkedInSource = false;
        propertiesChanged();
      }
      publishState();
      timeline.setSkimmingEnabled(!active && !reload.busy && !editing && !editor?.textEdit);
      refreshHud();
      publishPointControls();
      options.onPlayback?.(active);
    },
    seeking(active) {
      seeking = active;
      attachment?.view.setSeeking(active);
      publishPointControls();
    },
    error(error, origin) {
      // Accepting a reload can supersede a seek from the previous revision.
      if (reload.busy || editing || disposed) return;
      const report = origin === 'parkedPicture' && displayedFrame === undefined
        ? options.onFirstPictureError ?? options.onError : options.onError;
      report(error);
    },
  });
  let clipDragPreview: {
    drag: PlacementEdit;
    attempted?: { revision: number; offset: number };
    shownOffset?: number;
  } | undefined;
  let clipDragRequestPending = false;
  function syncClipDragPreview() {
    const sample = timeline.movingPicture, drag = placementEdits.active;
    if (disposed || !sample || !drag) {
      clipDragPreview = undefined;
      if (preview.showingClipDrag) {
        preview.showClipDrag();
        if (!disposed) refreshHud();
      }
      return;
    }
    if (clipDragPreview?.drag !== drag) clipDragPreview = { drag };
    const held = clipDragPreview;
    const { sessionId, revision } = doc;
    // The timeline can publish the new occurrence just before the document installs it.
    if (clipDragRequestPending || sample.path !== drag.path || held.shownOffset === sample.offset ||
        (held.attempted?.revision === revision && held.attempted.offset === sample.offset)) return;
    held.attempted = { revision, offset: sample.offset };
    clipDragRequestPending = true;
    void (async () => {
      try {
        const picture = await bridge.thumbnail(sample.frame, 0, sample.path);
        const latest = timeline.movingPicture;
        if (disposed || clipDragPreview !== held || doc.sessionId !== sessionId || !latest ||
            picture?.revision !== revision || picture.frame !== sample.frame) return;
        if (latest.offset !== sample.offset && latest.offset === held.shownOffset) return;
        held.shownOffset = sample.offset;
        preview.showClipDrag(picture);
        refreshHud();
      } catch {
        // A newer filmstrip or revision can supersede this optional sample.
      } finally {
        clipDragRequestPending = false;
        syncClipDragPreview();
      }
    })();
  }
  abort.signal.addEventListener('abort', timeline.subscribe(syncClipDragPreview), { once: true });
  const media = ({ waveforms, sessionId }: ViewerDocument) => ({
    waveforms,
    thumbnail: async (placement: Placement, frame: number) => {
      const requested = doc.revision;
      const first = pictureRevision;
      const picture = await bridge.thumbnail(frame, 0, placement.path);
      const last = first === pictureRevision ? doc.revision : requested;
      if (!picture || sessionId !== doc.sessionId || picture.revision < first || picture.revision > last) return null;
      reportPicture(picture);
      return imageData(picture);
    },
  });
  if (options.editing) timeline.editing = options.editing;
  function attachTimeline({ timeline: element, timelineGutterWidth, timelineHeights, mountMarkerDetails, timelineSkimHold }: TimelineOptions) {
    if (attachment) throw new Error('Editor already has a mounted timeline');
    timeline.setHeights(timelineHeights);
    timeline.setGutterWidth(timelineGutterWidth ?? 0);
    const view = mountTimelineView(element, timeline, media(doc), options.onError, mountMarkerDetails ?? options.mountMarkerDetails,
      { playing, seeking, refreshing }, timelineSkimHold);
    disposePreviewMarkers();
    attachment = { element, view, abort: new AbortController() };
    bindTimelineDrop?.(attachment);
    return timeline;
  }

  function disposePreviewMarkers() {
    const prior = previewMarkers;
    previewMarkers = undefined;
    prior?.abort.abort();
  }

  function openMarkerDetails(marker: MarkerIdentity) {
    if (disposed) return false;
    if (attachment) return attachment.view.openMarkerDetails(marker);
    if (!previewMarkers) {
      if (!options.mountMarkerDetails || !editableMarker(timeline, marker)) return false;
      const abort = new AbortController();
      previewMarkers = { open: mountMarkerEditor(pane, timeline, abort.signal, options.mountMarkerDetails), abort };
    }
    return previewMarkers.open(marker);
  }

  async function detachTimeline() {
    const prior = attachment;
    if (!prior) return;
    attachment = undefined;
    prior.abort.abort();
    const settling = prior.view.dispose();
    if (!disposed) await Promise.all([settling, editorQueue]);
  }

  let hudSubject: { state: EditorState; key: string | undefined; selected: boolean } | undefined;
  function refreshHud() {
    if (!hud) return;
    if (!editor || editor.textEdit || playing || preview.showingClipDrag || displayedFrame === undefined) {
      hud.clear();
      return;
    }
    // An accepted edit can update state and layout just before its picture
    // is painted. Wait for that paint before asking for its HUD.
    if (displayedRevision !== doc.revision || editor.revision !== doc.revision ||
        editor.sessionId !== doc.sessionId) return;
    if (hudSubject?.state !== editor) {
      const layers = editor.selections.filter(target => target.kind === 'layer');
      const selected = layers.length > 0;
      const targets = selected ? layers : editor.hover ? [editor.hover] : [];
      const key = targets.length
        ? JSON.stringify([editor.scope, selected, targets.map(layer => [layer.occurrence, layer.layers])])
        : undefined;
      hudSubject = { state: editor, key, selected };
    }
    if (hudSubject.key === undefined) hud.clear();
    else hud.draw({
      sessionId: doc.sessionId, revision: displayedRevision, frame: displayedFrame,
      hudVersion: editor.hudVersion, view: viewport.view,
      subject: hudSubject.key, selected: hudSubject.selected,
      transform: editor.frame === displayedFrame ? editor.transform ?? undefined : undefined,
    });
  }

  function acceptState(state: EditorState, { installed = false, keepPlayhead = false, finalValues }: {
    installed?: boolean; keepPlayhead?: boolean; finalValues?: TransformPropertyValues[];
  } = {}) {
    if (publishedEditor?.sessionId === state.sessionId && publishedEditor.hudVersion >= state.hudVersion) return;
    const scopeChanged = state.scope !== timeline.shownScope;
    if (scopeChanged) {
      if (playing) preview.pause();
      preview.showSource();
    }
    editor = state;
    if (resizeMode && resizeInterval) {
      resizeMode.value = state.resizeMode ?? 'scale';
      resizeMode.disabled = Boolean(state.viewportGesture || state.transform || state.textEdit);
      const interval = state.transform?.affectedFrames;
      const label = interval ? `Affected film frames ${interval[0]}–${interval[1] - 1}` : '';
      resizeInterval.hidden = !interval;
      if (resizeInterval.value !== label) resizeInterval.value = label;
    }
    publishedEditor = state;
    acceptViewportState?.(state, installed);
    acceptTextView(state, installed);
    if (!lead.grab) showCursor(state.textEdit ? 'text' : handleCursor(state.handle));
    timeline.setEditorState(state, { keepPlayhead: keepPlayhead || playing });
    if (scopeChanged) {
      const [start, end] = timeline.layout().scope;
      if (timeline.cursor < start || timeline.cursor >= end) seek(Math.max(start, Math.min(end - 1, timeline.cursor)));
    }
    loadSceneKeys();
    publishState();
    options.onEditorState?.(state);
    refreshHud();
    // A layer has other values after an edit, and another layer has its own.
    const shown = JSON.stringify([state.sessionId, state.revision, state.scope, state.selections]);
    const changed = shown !== propertiesOf;
    propertiesOf = shown;
    publishPointControls();
    showPropertyPreview(state, shown, installed, finalValues);
    if (changed) propertiesChanged();
  }

  function propertyPointControls(): PropertyPointControls {
    const parked = editor?.frame === displayedFrame && editor?.frame === timeline.cursor &&
      editor?.revision === displayedRevision;
    return {
      selection: editor?.selection ?? null,
      controls: editor?.pointControls,
      tool: editor?.pointTool,
      busy: !parked || playing || seeking || refreshing ||
        Boolean(editor?.viewportGesture || editor?.transform || editor?.textEdit || editor?.placementMove),
    };
  }

  function publishPointControls() {
    const state = propertyPointControls();
    const pivot = state.controls?.pivot;
    if (editPivot) {
      editPivot.hidden = !pivot;
      editPivot.disabled = !pivot?.editable || state.busy;
      editPivot.title = pivot?.reason ?? 'Move the pivot without moving the artwork';
      editPivot.setAttribute('aria-pressed', String(state.tool === 'pivot'));
    }
    for (const listener of pointControlsListeners) listener(state);
  }

  function runPointCommand(
    command: (revision: number) => Extract<ViewerEditorCommand, { op: 'setPointTool' | 'centerPivot' | 'setGeometryAnchor' }>,
    changesPicture = false,
  ) {
    const pressed = editor;
    return runEditor(revision => {
      if (!pressed || !editor || editor.sessionId !== pressed.sessionId || editor.scope !== pressed.scope ||
          !sameEditorTarget(editor.selection, pressed.selection) || editor.frame !== pressed.frame ||
          (changesPicture && propertyPointControls().busy)) return;
      return command(revision);
    }, changesPicture);
  }

  function setPointTool(tool?: PointTool) {
    return runPointCommand(revision => ({ op: 'setPointTool', revision, tool })).finally(() => refreshPointer?.());
  }

  function presentTextPicture(held: TextView) {
    const picture = held.arrived;
    if (textView !== held || !picture || doc.sessionId !== picture.sessionId ||
        doc.revision !== picture.revision || displayedFrame !== picture.frame) return;
    const chrome = held.chrome.get(picture.sequence);
    if (!chrome || !preview.drawTentative(picture)) return;
    held.arrived = undefined;
    held.shown = chrome;
    textEdit?.draw(chrome);
  }

  function receiveTextPicture(held: TextView) {
    if (textView !== held || disposed || playing || reload.busy || !bridge.editorPreview ||
        displayedFrame !== held.frame || displayedRevision !== held.revision ||
        held.receiving || held.after >= held.sequence) return;
    const asked = held.sequence;
    const sampling = preview.pictureTargetGeneration;
    held.receiving = true;
    const fail = (error: unknown) => {
      if (sampling !== preview.pictureTargetGeneration) return;
      held.after = Math.max(held.after, asked);
      if (textView === held && !finishingText && !reload.busy) options.onError(error);
    };
    void bridge.editorPreview(held.revision, held.frame, held.id, held.after).then(picture => {
      if (sampling !== preview.pictureTargetGeneration || (picture && !preview.matchesTarget(picture))) return;
      if (!picture) {
        held.after = Math.max(held.after, asked);
        return;
      }
      if (picture.gesture !== held.id || picture.sequence <= held.after)
        throw new Error('Mismatched text preview sequence');
      held.after = picture.sequence;
      if (textView !== held) return;
      held.arrived = picture;
      presentTextPicture(held);
    }).catch(fail).finally(() => {
      held.receiving = false;
      receiveTextPicture(held);
    });
  }

  function acceptTextView(state: EditorState, installed: boolean) {
    if (!textEdit) return;
    const edit = state.textEdit;
    textEdit.sync(edit);
    if (edit?.error !== textNotice) {
      textNotice = edit?.error;
      if (textNotice) (options.onNotice ?? (text => options.onError(new Error(text))))(textNotice);
    }
    if (!edit || edit.detached) {
      if (!textView) return;
      textView = undefined;
      clearTextPointer?.();
      textEdit.draw(undefined);
      if (!installed) preview.clearTentative();
      updateBusy();
      return;
    }
    let held = textView;
    if (!held || held.id !== edit.session || held.docSession !== state.sessionId ||
        held.revision !== state.revision || held.frame !== state.frame) {
      if (held) {
        clearTextPointer?.();
        textEdit.draw(undefined);
      }
      held = textView = {
        docSession: state.sessionId, revision: state.revision, frame: state.frame, id: edit.session,
        sequence: edit.sequence, after: 0, receiving: false, chrome: new Map(),
      };
      updateBusy();
    }
    held.sequence = edit.sequence;
    held.chrome.set(edit.sequence, edit);
    // A slow compositor can skip samples. Keep a short overlap for the picture on its way.
    if (held.chrome.size > 16) held.chrome.delete(held.chrome.keys().next().value!);
    if (held.shown?.sequence === edit.sequence) {
      held.shown = edit;
      textEdit.draw(edit);
    }
    presentTextPicture(held);
    receiveTextPicture(held);
  }

  function sendTextAction(action: TextEditAction) {
    flushTextPointer?.();
    resetTextClicks?.();
    const active = editor?.textEdit;
    if (!active) return;
    void runEditor(revision => editor?.textEdit?.session === active.session
      ? { op: 'textEditInput', revision, session: active.session, action }
      : undefined).catch(options.onError);
  }

  function finishText(commit: boolean): Promise<void> {
    if (finishingText) return finishingText;
    const active = editor?.textEdit;
    if (!active) return Promise.resolve();
    flushTextPointer?.();
    const finish = () => runEditor(revision => editor?.textEdit?.session === active.session
      ? { op: 'finishTextEdit', revision, session: active.session, commit }
      : undefined, commit);
    const settling = textEdit?.settleComposition();
    finishingText = (settling ? settling.then(finish) : finish()).catch(error => {
      deferredSeek = undefined;
      if (editor?.textEdit?.session === active.session) textEdit?.focus();
      throw error;
    }).finally(() => { finishingText = undefined; });
    return finishingText;
  }

  function publishPropertyPreview(next: typeof propertyPreview) {
    if (propertyPreview === next) return;
    propertyPreview = next;
    for (const listener of propertyPreviewListeners) listener(next);
  }

  function showPropertyPreview(state: EditorState, of: string, installed: boolean, finalValues?: TransformPropertyValues[]) {
    const { frame, transform, textEdit } = state;
    if (playing || reload.busy || state.sessionId !== doc.sessionId || state.revision !== doc.revision ||
        frame !== timeline.cursor || (deferredSeek !== undefined && frame !== deferredSeek)) {
      publishPropertyPreview(undefined);
      return;
    }
    if (installed && finalValues?.length) {
      publishPropertyPreview({ of, frame, values: finalValues, held: false });
    } else if (textEdit && !textEdit.detached && frame === displayedFrame) {
      const value = propertyPreview?.values[0]?.values.copy;
      if (propertyPreview?.of !== of || value !== textEdit.text) {
        publishPropertyPreview({
          of, frame, values: [{ layer: textEdit.layer, values: { copy: textEdit.text } }], held: true,
        });
      }
    } else if (transform && frame === displayedFrame &&
        (!state.viewportGesture || state.viewportGesture.pointer !== cancelledPropertyPointer)) {
      const { gesture, sequence, previewValues } = transform;
      if (propertyPreview?.of === of && propertyPreview.gesture === gesture &&
          propertyPreview.sequence !== undefined && sequence <= propertyPreview.sequence) return;
      publishPropertyPreview({ of, frame, values: previewValues ?? [], held: true, gesture, sequence });
    } else if (propertyPreview && (propertyPreview.held || propertyPreview.of !== of || propertyPreview.frame !== frame)) {
      publishPropertyPreview(undefined);
    }
  }

  function propertiesChanged() {
    for (const listener of propertyListeners) listener();
    void showKeys();
  }

  /**
   * Keyed values follow the playhead. A plain text layer can also become
   * editable on the canvas at a new parked frame. Keep one request in flight
   * so a fast playhead skips intermediate frames.
   */
  function followPlayhead() {
    if ((keyedShown || (plainCopySelected && !playing)) &&
        listsWaiting === 0 && listing?.frame !== timeline.cursor) propertiesChanged();
  }

  /**
   * What each selected layer has at the playhead. One question answers the
   * pane and the timeline, until an edit, the selection or the playhead moves on.
   */
  function listProperties(): Promise<PropertyList | undefined> {
    const frame = timeline.cursor;
    if (timeline.sourceSample(timeline.previewFrame)) return Promise.resolve({ frame, easings: [], layers: [] });
    const of = propertiesOf + ' ' + frame;
    if (listing?.of === of) return listing.list;
    const release = propertyPreview?.held === false && propertyPreview.of === propertiesOf && propertyPreview.frame === frame
      ? propertyPreview : undefined;
    let listed: PropertyList | undefined;
    // After the edits already asked for, so it names the revision they leave.
    const next = editorQueue.then(async () => {
      if (disposed || !editor || !bridge.editor) return;
      if (!editor.selections.some(target => target.kind === 'layer')) {
        listed = { frame, easings: [], layers: [] };
        return;
      }
      const asked = doc.revision;
      try {
        const reply = await bridge.editor({op: 'properties', revision: asked, frame});
        if ('result' in reply) listed = reply.result;
        else if (reply.error.code !== 'staleRevision') throw new Error(reply.error.message);
      } catch (error) {
        // A reload from outside overtook the question. The change it brings asks again.
        if (doc.revision === asked && !/stale revision/i.test(String(error))) throw error;
      }
    });
    editorQueue = next.catch(() => {});
    listsWaiting++;
    const list = next.then(() => {
      if (listed && listing?.of === of) {
        keyedShown = listed.layers.some(layer => layer.properties.some(property => property.state === 'keyed'));
        plainCopySelected = !!textEdit && listed.layers.length === 1 &&
          listed.layers[0].properties.some(property => property.name === 'copy' && property.state === 'written');
        // Subscribers switch from the release values when they render this list.
        if (release && propertyPreview === release) propertyPreview = undefined;
      }
      return listed;
    }).finally(() => {
      listsWaiting--;
      if (!disposed) followPlayhead();
    });
    listing = { of, frame, list };
    return list;
  }

  function keyedLayer({ layer, properties }: PropertyList['layers'][number]): KeyedLayer {
    return {
      layer,
      properties: properties.filter(property => property.keys?.length).map(property => ({
        name: property.name,
        label: labelOf(property.name),
        frames: property.keys!.map(key => key.frame),
      })),
    };
  }

  /** Give the timeline the keys of the selected layers, which it draws under their clips. */
  async function showKeys() {
    if (!editor || timeline.sourceSample(timeline.previewFrame)) return;
    const list = await listProperties().catch(() => undefined);
    if (!list || disposed) return;
    timeline.setLayerKeys(list.layers.map(keyedLayer));
  }

  function loadSceneKeys() {
    if (!editor || !bridge.editor) return;
    const { sessionId, revision } = doc;
    const scope = timeline.shownScope;
    if (sceneKeyRequest?.sessionId === sessionId && sceneKeyRequest.revision === revision && sceneKeyRequest.scope === scope) return;
    const request = sceneKeyRequest = { sessionId, revision, scope };
    const layers = timeline.sceneLayerTargets();
    if (!layers.length) return;
    const current = () => !disposed && sceneKeyRequest === request && doc.sessionId === sessionId &&
      doc.revision === revision && timeline.shownScope === scope;
    // Only one layer read can be in flight. New scopes and revisions skip stale reads.
    sceneKeyReads = sceneKeyReads.then(async () => {
      const keys: KeyedLayer[] = [];
      const frame = timeline.cursor;
      for (const layer of layers) {
        if (!current()) return;
        const reply = await bridge.editor!({ op: 'properties', revision, frame, layer });
        if (!current()) return;
        if ('result' in reply) keys.push(...reply.result.layers.map(keyedLayer));
        else if (reply.error.code === 'staleRevision') return;
        else if (reply.error.code !== 'invalidTarget' && reply.error.code !== 'notEditable') throw new Error(reply.error.message);
      }
      timeline.setSceneLayerKeys(keys);
    }).catch(error => { if (current()) options.onError(error); });
  }

  function updateBusy() {
    // One busy span covers a whole drag, so controls do not flicker on every step.
    const busy = reload.busy || editing || placementEdits.active !== undefined || lead.grab !== undefined || scrubs > 0;
    if (reload.busy) publishPropertyPreview(undefined);
    refreshing = busy;
    publishPointControls();
    attachment?.view.setRefreshing(busy);
    if (busy) preview.pause();
    timeline.setSkimmingEnabled(!busy && !playing && !editor?.textEdit);
    if (!busy && textView) receiveTextPicture(textView);
    if (!busy && !editor?.textEdit && deferredSeek !== undefined) {
      const frame = deferredSeek;
      deferredSeek = undefined;
      timeline.seekTo(frame);
    }
    options.onRefreshing?.(busy);
  }

  function requestSeek({ frame, phase, source }: SeekIntent) {
    if (disposed) return;
    const position = source ? timeline.previewFrame : frame;
    if (editor?.textEdit) {
      deferredSeek = position;
      if (!finishingText) void finishText(true).catch(options.onError);
      return;
    }
    if (propertyPreview && propertyPreview.frame !== position) publishPropertyPreview(undefined);
    if (reload.busy || editing || lead.grab) {
      deferredSeek = position;
      return;
    }
    preview.showSource(source);
    if (parkedInSource !== !!source) {
      parkedInSource = !!source;
      propertiesChanged();
    }
    if (source) return;
    if (phase === 'exact' && playing) preview.jump(frame);
    else preview.seek(frame, phase);
  }

  function seek(frame: number) {
    if (disposed) return;
    if (!Number.isSafeInteger(frame)) throw new RangeError('Expected an integer project frame');
    timeline.seekTo(frame);
  }

  /** `own` is an edit this viewer asked for. Only a change from outside is pointed out. */
  function installDocument(result: ReopenedDocument, state?: EditorState, own = false, finalValues?: TransformPropertyValues[],
                           drag?: PlacementEdit) {
    const { parked, change, ...accepted } = result;
    const transition = continuesSession(doc, accepted, change) ? change : undefined;
    let carried: OwnSlide | undefined;
    // A step of this viewer's own move: the clips already follow the pointer, so
    // carry their filmstrips to the new addresses and skip the change marks.
    if (!drag) timeline.replace(accepted.snapshot, own ? undefined : transition);
    else {
      const from = drag.path;
      // A cancelled move returns to the address it started from.
      const to = state?.placementMove?.occurrence ?? drag.origin;
      const before = timeline.siblings(from);
      timeline.replace(accepted.snapshot, undefined, to);
      carried = carryFilmstrips(before, timeline.siblings(to), from, to, state?.placementMove);
      drag.path = to;
    }
    if (doc.sessionId !== accepted.sessionId || doc.size[0] !== accepted.size[0] || doc.size[1] !== accepted.size[1]) {
      displayedRevision = undefined;
      hud?.clear();
    }
    doc = accepted;
    sceneKeyRequest = undefined;
    pictureRevision = doc.revision;
    viewport.setPicture(doc.size);
    if (state) acceptState(state, { installed: true, finalValues });
    loadSceneKeys();
    layout();
    attachment?.view.setMedia(media(doc), transition?.timeline, carried, own);
    if (!state && deferredSeek === undefined && timeline.cursor !== parked.frame) deferredSeek = timeline.cursor;
    preview.replace(doc, parked);
    syncClipDragPreview();
    // A reload can follow files that came or went.
    if (!own) mediaChanged();
    options.onRefresh?.(doc, change);
  }

  function runEditor(command: (revision: number) => ViewerEditorCommand | undefined, changesPicture = false) {
    const next = editorQueue.then(async () => {
      if (disposed || !editor || !bridge.editor) return;
      const request = command(doc.revision);
      if (!request) return;
      if (editor.textEdit && request.op !== 'textEditInput' && request.op !== 'textEditPoint' &&
          request.op !== 'finishTextEdit' && request.op !== 'reload') {
        timeline.setEditorState(editor);
        return;
      }
      const replacesPreview = changesPicture || mayReplacePreview(request, editor);
      if (replacesPreview) {
        editing = true;
        updateBusy();
      }
      try {
        if (disposed) return;
        const reply = await bridge.editor(request);
        if (disposed) {
          if ((request.op === 'beginTextEdit' || (request.op === 'viewportInput' && request.phase === 'up')) &&
              'result' in reply && 'state' in reply.result) {
            await discardTextEdit(reply.result.state).catch(() => {});
          }
          return;
        }
        if ('error' in reply) {
          if ((request.op === 'setHover' || request.op === 'clearHover') && reply.error.code === 'staleRevision') return;
          if (request.op === 'nudgeSelection' && reply.error.code === 'notTransformable') return;
          if (request.op === 'beginTextEdit' && reply.error.code === 'notEditable') return;
          if (reply.error.code === 'diskConflict' || reply.error.code === 'stepLost') {
            const current = await bridge.editor({op: 'getState'});
            if (!disposed && 'result' in current) {
              acceptState(current.result, { keepPlayhead: reply.error.code === 'stepLost' });
            }
          }
          throw requestError(reply.error.message, reply.error.diagnostics);
        }
        const state = 'state' in reply.result ? reply.result.state : reply.result;
        const finalValues = 'transformValues' in reply.result ? reply.result.transformValues : undefined;
        if (reply.transition) {
          const { parked } = reply.transition;
          if (request.op === 'viewportInput' && request.phase === 'up' && finalValues?.length &&
              editor.transform && editor.viewportGesture?.pointer === request.pointer) {
            hud?.commitTransform(editor.transform.gesture, parked.revision, parked.frame);
          }
          const drag = request.op === 'updatePlacementMove' || request.op === 'cancelPlacementMove' ? placementEdits.active : undefined;
          installDocument(reply.transition, state, request.op !== 'reload', finalValues, drag);
        } else if (reply.metadata) {
          const { change, ...accepted } = reply.metadata;
          doc = accepted;
          preview.advanceMetadata(doc.revision);
          if (displayedRevision !== undefined) {
            displayedRevision = doc.revision;
            options.preview.dataset.revision = String(doc.revision);
          }
          timeline.updateMetadata(doc.snapshot);
          // Metadata replies carry the frame when they ran. Presentation still owns the playhead.
          acceptState(state, { installed: true, keepPlayhead: true });
          options.onRefresh?.(doc, change);
        } else {
          const keepPlayhead = request.op === 'renameTimeline' || request.op === 'addMarker' || request.op === 'setMarker' ||
            request.op === 'undo' || request.op === 'redo' || request.op === 'setResizeMode' ||
            request.op === 'setPointTool' || request.op === 'setHover' || request.op === 'clearHover';
          acceptState(state, { keepPlayhead });
        }
        if ('feedback' in reply.result && reply.result.feedback) options.onEditorFeedback?.(reply.result.feedback);
        const notice = 'notice' in reply.result ? reply.result.notice : undefined;
        if (notice) (options.onNotice ?? (text => options.onError(new Error(text))))(notice);
      } finally {
        if (replacesPreview && !disposed) {
          editing = false;
          updateBusy();
        }
      }
    });
    editorQueue = next.catch(() => {});
    return next;
  }

  async function discardTextEdit(owner: EditorState) {
    const edit = owner.textEdit;
    if (!edit || !bridge.editor) return;
    const current = await bridge.editor({ op: 'getState' });
    if ('result' in current && current.result.sessionId === owner.sessionId &&
        current.result.textEdit?.session === edit.session) {
      await bridge.editor({ op: 'finishTextEdit', revision: current.result.revision, session: edit.session, commit: false });
    }
  }

  async function reopenDocument() {
    try {
      if (editor) await runEditor(revision => ({op: 'reload', revision}));
      else {
        const result = await bridge.reopen(timeline.cursor);
        if (!disposed) installDocument(result);
      }
    } catch (error) {
      const reason = error instanceof Error ? error.message : String(error);
      throw new Error('Showing the last valid revision. ' + reason, { cause: error });
    }
    return doc;
  }

  {
    const { signal } = abort;
    const measure = (size: [number, number], device?: [number, number]) => {
      viewport.resize(size, window.devicePixelRatio, device);
      layout();
    };
    const observer = new ResizeObserver(entries => {
      const entry = entries[entries.length - 1];
      const device = entry.devicePixelContentBoxSize?.[0];
      measure([entry.contentRect.width, entry.contentRect.height], device && [device.inlineSize, device.blockSize]);
    });
    // The pane's size in screen pixels also changes when the window moves to another display.
    try { observer.observe(pane, { box: 'device-pixel-content-box' }); } catch { observer.observe(pane); }
    function observeDensity() {
      if (signal.aborted) return;
      window.matchMedia?.(`(resolution: ${window.devicePixelRatio}dppx)`).addEventListener('change', () => {
        measure([pane.clientWidth, pane.clientHeight]);
        observeDensity();
      }, { once: true, signal });
    }
    observeDensity();
    signal.addEventListener('abort', () => {
      observer.disconnect();
      if (targetFrame !== undefined) cancelAnimationFrame(targetFrame);
      // Hand the canvas back as it was given.
      for (const property of ['position', 'left', 'top', 'width', 'height', 'image-rendering'])
        surface.style.removeProperty(property);
    }, { once: true });
    measure([pane.clientWidth, pane.clientHeight]);
    if (targetFrame !== undefined) cancelAnimationFrame(targetFrame);
    syncPictureTarget();
    // A pinch, or the wheel with Control or Command, zooms about the pointer. The wheel alone pans.
    pane.addEventListener('wheel', event => {
      event.preventDefault();
      if (event.ctrlKey || event.metaKey) {
        const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
        const delta = Math.max(-50, Math.min(50, event.deltaY * lines));
        viewport.zoomBy(Math.exp(-delta * 0.01), inPane(event));
      } else viewport.pan(-event.deltaX, -event.deltaY);
      layout();
    }, { passive: false, signal });
    // The middle button drags the picture.
    let grip: { id: number; x: number; y: number } | undefined;
    pane.addEventListener('pointerdown', event => {
      if (event.button !== 1 || grip) return;
      event.preventDefault();
      grip = { id: event.pointerId, x: event.clientX, y: event.clientY };
      pane.setPointerCapture(event.pointerId);
    }, { signal });
    pane.addEventListener('pointermove', event => {
      if (grip?.id !== event.pointerId) return;
      viewport.pan(event.clientX - grip.x, event.clientY - grip.y);
      grip.x = event.clientX;
      grip.y = event.clientY;
      layout();
    }, { signal });
    const release = (event: PointerEvent) => {
      if (grip?.id === event.pointerId) grip = undefined;
    };
    for (const type of ['pointerup', 'pointercancel', 'lostpointercapture'] as const)
      pane.addEventListener(type, release, { signal });
  }

  if (editor) {
    acceptState(editor);
    const { signal } = abort;
    // The rectangle follows the pointer over the whole pane, not only over the picture.
    const band = mountMarquee(pane);
    signal.addEventListener('abort', () => band.dispose(), { once: true });
    type Cursor = Pick<MouseEvent, 'clientX' | 'clientY' | 'shiftKey' | 'ctrlKey' | 'metaKey' | 'altKey'>;
    type Input = ViewportPosition & { client: [number, number]; shift: boolean; alt: boolean };
    type HeldInput = Extract<ViewportInputEvent, { pointer: number }>;
    type PendingPicture = {
      gesture: number; sequence: number; after: number; receiving: boolean; resting?: ReturnType<typeof setTimeout>;
    };
    type Gesture = {
      id: number; pointer: number; session: string; scope: string; revision: number; frame: number;
      start: Input; last: Input; travel: number;
      press: Extract<HeldInput, { phase: 'down' }>;
      route?: EditorState['viewportGesture']; sending?: Input;
      picture?: PendingPicture;
      busy: boolean; waiting: Input[]; end?: 'up' | 'cancel'; time: number;
    };
    let gesture: Gesture | undefined;
    // A second tap can arrive while the first tap's release is still in the sidecar.
    let queuedPress: Gesture | undefined;
    let cursor: Cursor | undefined;
    function position(event: Cursor, box?: DOMRect): Input {
      return { point: viewport.toPicture(inPane(event, box)), client: [event.clientX, event.clientY],
        shift: event.shiftKey, alt: event.altKey };
    }
    const deepest = (event: Cursor) => event.metaKey || event.ctrlKey;

    type IdleHover = ViewportInput | Extract<EditorCommand, {op: 'setHover' | 'clearHover'}>;
    let addressedHover: (Revision & {scope: string; layer: LayerRef}) | undefined;
    // Both sources share a command queue and keep only the newest idle hover sample.
    let hover: {command: IdleHover; sessionId: string; scope: string} | undefined;
    let hoverVersion = 0;
    let hoverScheduled = 0;
    let hovering = false;
    function scheduleHover() {
      if (!hover || hoverScheduled || hovering || signal.aborted) return;
      hoverScheduled = requestAnimationFrame(() => {
        hoverScheduled = 0;
        const sample = hover;
        hover = undefined;
        if (!sample) return;
        const { command, sessionId, scope } = sample;
        const version = hoverVersion;
        hovering = true;
        void runEditor(revision => version === hoverVersion && !gesture && !editor?.textEdit && !playing && !reload.busy &&
          editor?.sessionId === sessionId && editor.scope === scope && revision === command.revision &&
          (!('frame' in command) || displayedFrame === command.frame && displayedRevision === revision) ? command : undefined)
          .catch(options.onError).finally(() => {
            hovering = false;
            scheduleHover();
          });
      });
    }
    function queueHover(command: IdleHover) {
      if (!editor) return;
      hoverVersion++;
      hover = {command, sessionId: editor.sessionId, scope: editor.scope};
      scheduleHover();
    }
    function resetHover() {
      hoverVersion++;
      hover = undefined;
      cancelAnimationFrame(hoverScheduled);
      hoverScheduled = 0;
    }
    refreshPointer = () => {
      if (!editor || gesture || editor.textEdit || playing || reload.busy || editing ||
          displayedFrame === undefined || displayedRevision !== doc.revision) return;
      if (addressedHover) {
        if (addressedHover.sessionId === editor.sessionId && addressedHover.scope === editor.scope &&
            addressedHover.revision === doc.revision) {
          queueHover({op: 'setHover', revision: doc.revision, frame: displayedFrame, layer: addressedHover.layer});
          return;
        }
        addressedHover = undefined;
      }
      const base = { op: 'viewportInput', revision: doc.revision, frame: displayedFrame } as const;
      const box = pane.getBoundingClientRect();
      queueHover(cursor && cursor.clientX >= box.left && cursor.clientX < box.right &&
        cursor.clientY >= box.top && cursor.clientY < box.bottom
        ? { ...base, phase: 'hover', point: position(cursor, box).point, pixel: 1 / viewport.scale,
          deep: deepest(cursor), alt: cursor.altKey }
        : { ...base, phase: 'leave' });
    };
    setAddressedHover = layer => {
      if (!hud || !editor || disposed || !doc.supportsAddressedHover) return;
      resetHover();
      addressedHover = layer ? {
        sessionId: editor.sessionId, revision: doc.revision, scope: editor.scope,
        layer: {occurrence: layer.occurrence, layers: [...layer.layers]},
      } : undefined;
      if (layer || cursor) refreshPointer?.();
      else queueHover({op: 'clearHover', revision: doc.revision});
    };
    signal.addEventListener('abort', resetHover, { once: true });

    function close(held: Gesture, refresh = true, restore = true) {
      if (gesture !== held) return;
      const capture = queuedPress?.id ?? held.id;
      gesture = refresh ? queuedPress : undefined;
      queuedPress = undefined;
      band.hide();
      if (!gesture && pane.hasPointerCapture(capture)) pane.releasePointerCapture(capture);
      const wasHolding = !!lead.grab;
      lead.grab = lead.base = lead.estimate = undefined;
      if (restore) preview.clearTentative();
      hud?.lead();
      if (editor) showCursor(editor.textEdit ? 'text' : handleCursor(editor.handle));
      if (refresh) {
        if (wasHolding) updateBusy();
        if (gesture) sendGesture(gesture, gesture.press);
        else refreshPointer?.();
      }
    }
    function showGesture(held: Gesture) {
      const route = held.route;
      if (!held.end && (route?.kind === 'marquee' || (route?.marqueeOnDrag && held.travel >= route.dragThreshold)))
        band.show(held.start.client, held.last.client, pane.getBoundingClientRect());
      if (lead.grab && held.end !== 'cancel') {
        if (lead.grab.kind === 'resizeGeometry' || lead.grab.kind === 'editPivot' || !lead.grab.matrix) {
          showCursor(handleCursor(editor?.handle));
          return;
        }
        const guess = gestureMatrix(lead.grab, held.last.point, held.last.shift, held.last.alt);
        const back = lead.estimate && inverse(lead.estimate);
        const preview = lead.base ? (back ? after(after(guess, back), lead.base) : lead.base) : guess;
        hud?.lead({ gesture: lead.grab.gesture, matrix: preview });
        const cursorPose = editor?.transform?.hasSnapGuides ? lead.base ?? preview : preview;
        showCursor(handleCursor(editor?.handle, after(cursorPose, fromRows(lead.grab.matrix))));
      }
    }

    function restoreGesturePreview(held: Gesture) {
      cancelledPropertyPointer = held.pointer;
      if (propertyPreview?.held) publishPropertyPreview(undefined);
      preview.clearTentative();
    }

    function needsIntermediateSamples(held: Gesture) {
      // Keep the path until the engine identifies the gesture. Rotation needs
      // it to unwrap the angle, and resize can hold a prior representable pose.
      return !held.route || (held.route.kind === 'transform' && editor?.transform?.kind !== 'move');
    }

    function queueSample(held: Gesture, sample: Input) {
      if (!needsIntermediateSamples(held)) held.waiting.length = 0;
      held.waiting.push(sample);
    }

    /** Pictures of a moving layer can be drafts. One that rests gets its finished picture, too. */
    function receivePicture(held: Gesture, rests = false) {
      const pending = held.picture;
      if (gesture !== held || held.end || !bridge.editorPreview || !pending ||
          pending.receiving || (!rests && pending.after >= pending.sequence)) return;
      clearTimeout(pending.resting);
      const requested = pending.sequence;
      const after = rests ? requested - 1 : pending.after;
      const sampling = preview.pictureTargetGeneration;
      const timing = options.onTransformPreviewTiming;
      const requestedAt = timing ? performance.now() : 0;
      pending.receiving = true;
      void bridge.editorPreview(held.revision, held.frame, pending.gesture, after, !!timing, !rests).then(picture => {
        const receivedAt = timing ? performance.now() : 0;
        if (sampling !== preview.pictureTargetGeneration || (picture && !preview.matchesTarget(picture))) return;
        if (!picture) {
          pending.after = requested;
          return;
        }
        if (picture.gesture !== pending.gesture || picture.sequence <= after)
          throw new Error('Mismatched transform picture sequence');
        pending.after = picture.sequence;
        if (!rests && isDraft(picture)) pending.resting = setTimeout(() => receivePicture(held, true), REST_MS);
        if (gesture !== held || held.end || held.picture !== pending ||
            reload.busy || doc.sessionId !== picture.sessionId || doc.revision !== picture.revision ||
            displayedFrame !== picture.frame || editor?.transform?.gesture !== picture.gesture) return;
        const submittingAt = timing ? performance.now() : 0;
        if (preview.drawTentative(picture) && timing) timing({
          gesture: picture.gesture,
          sequence: picture.sequence,
          native: picture.timing,
          bridgePullMs: receivedAt - requestedAt,
          canvasSubmitMs: performance.now() - submittingAt,
        });
      }).catch(error => {
        if (sampling !== preview.pictureTargetGeneration) return;
        pending.after = Math.max(pending.after, requested);
        if (gesture === held && !held.end && !reload.busy) options.onError(error);
      }).finally(() => {
        pending.receiving = false;
        receivePicture(held);
      });
    }

    refreshTentativeTarget = () => {
      if (!gesture?.picture) return;
      gesture.picture.after = 0;
      receivePicture(gesture);
    };

    acceptViewportState = (state, installed) => {
      const held = gesture;
      if (!held) return;
      const route = state.viewportGesture;
      if (state.sessionId !== held.session || state.scope !== held.scope ||
          (held.route && route?.pointer !== held.pointer)) {
        close(held, true, !installed);
        return;
      }
      if (route?.pointer !== held.pointer) return;
      held.route = route;
      if (!needsIntermediateSamples(held) && held.waiting.length > 1)
        held.waiting.splice(0, held.waiting.length - 1);
      if (state.transform) {
        if (!lead.grab) {
          lead.grab = state.transform;
          updateBusy();
        }
        // Resolve the HUD's pose from this input while the picture arrives independently.
        if (held.sending && (installed || state.transform.previewMatrix)) {
          const { point, shift, alt } = held.sending;
          lead.estimate = gestureMatrix(lead.grab, point, shift, alt);
          lead.base = state.transform.previewMatrix ? fromRows(state.transform.previewMatrix) : lead.estimate;
        } else if (!lead.base && state.transform.previewMatrix) {
          lead.base = fromRows(state.transform.previewMatrix);
          lead.estimate = lead.base;
        }
        const { gesture, sequence } = state.transform;
        if (held.picture?.gesture === gesture) held.picture.sequence = sequence;
        else held.picture = { gesture, sequence, after: 0, receiving: false };
        receivePicture(held);
      }
      showGesture(held);
    };

    /** Preserve input order independently of the pictures sampled by the worker. */
    function sendGesture(held: Gesture, input: HeldInput, step?: Input) {
      held.busy = true;
      const { phase } = input;
      const terminal = phase === 'up' || phase === 'cancel';
      let sent = false;
      const changesPicture = terminal &&
        (held.route?.kind === 'transform' || (held.route?.kind === 'pending' && !held.route.marqueeOnDrag));
      void runEditor(revision => {
        if (gesture !== held || editor?.sessionId !== held.session || editor.scope !== held.scope) return;
        if (phase === 'down' && (held.end === 'cancel' || revision !== held.revision || displayedFrame !== held.frame)) return;
        if (phase !== 'down' && editor.viewportGesture?.pointer !== held.pointer) return;
        held.sending = step;
        sent = true;
        return { op: 'viewportInput', revision, frame: held.frame, ...input };
      }, changesPicture).then(() => {
        if (!sent || terminal || !held.route) close(held);
      }).catch(error => {
        options.onError(error);
        if (phase !== 'cancel' && held.route) {
          held.end = 'cancel';
          restoreGesturePreview(held);
        }
        else close(held);
      }).finally(() => {
        held.sending = undefined;
        held.busy = false;
        pump(held);
      });
    }
    function pump(held: Gesture) {
      if (gesture !== held || held.busy || !held.route) return;
      const { pointer, end, last, travel, time, waiting } = held;
      if (end === 'cancel') {
        waiting.length = 0;
        sendGesture(held, { phase: 'cancel', pointer });
        return;
      }
      const batch = waiting.splice(0, 128);
      const toSample = ({ point, shift, alt }: Input): ViewportPosition => ({ point, shift, alt });
      if (end === 'up' && !waiting.length) {
        sendGesture(held, { phase: 'up', pointer, ...toSample(last), travel, time,
          ...(batch.length && needsIntermediateSamples(held) && { samples: batch.map(toSample) }) }, last);
      } else if (batch.length) {
        const step = batch.pop()!;
        sendGesture(held, { phase: 'move', pointer, ...toSample(step), travel,
          ...(batch.length && { samples: batch.map(toSample) }) }, step);
      }
    }

    function remember(held: Gesture, event: PointerEvent, terminal = false) {
      const box = pane.getBoundingClientRect(), [x, y] = held.start.client;
      const keepPath = needsIntermediateSamples(held), previousTravel = held.travel;
      function trackTravel(sample: PointerEvent) {
        held.travel = Math.max(held.travel, Math.hypot(sample.clientX - x, sample.clientY - y));
      }
      function retain(sample: PointerEvent, queue: boolean) {
        const last = position(sample, box);
        const previous = held.last;
        held.last = last;
        trackTravel(sample);
        if (queue && (last.point[0] !== previous.point[0] || last.point[1] !== previous.point[1] ||
            last.shift !== previous.shift || last.alt !== previous.alt)) queueSample(held, last);
      }
      // Chromium can combine a turn or a move out and back in one pointermove.
      for (const sample of event.getCoalescedEvents?.() ?? []) {
        if (keepPath) retain(sample, true);
        else trackTravel(sample);
      }
      retain(event, !terminal);
      if (!terminal && !keepPath && held.travel > previousTravel && !held.waiting.length)
        queueSample(held, held.last);
    }

    type TextPointInput = { point: [number, number]; session: number; sequence: number; extend: boolean; clickCount?: number };
    let textPointer: { id: number; start: TextPointInput; client: [number, number]; last: [number, number]; dragged: boolean } | undefined;
    let textClick: { client: [number, number]; time: number; count: number } | undefined;
    let waitingTextPoint: TextPointInput | undefined;
    let textPointQueued = false;
    resetTextClicks = () => { textClick = undefined; };
    function textPoint(sample: TextPointInput | undefined, revision: number) {
      if (sample && editor?.textEdit?.session === sample.session)
        return { op: 'textEditPoint', revision, ...sample } as const;
    }
    function queueTextPoint() {
      if (!waitingTextPoint || textPointQueued) return;
      textPointQueued = true;
      void runEditor(revision => {
        const sample = waitingTextPoint;
        waitingTextPoint = undefined;
        return textPoint(sample, revision);
      }).catch(options.onError).finally(() => {
        textPointQueued = false;
        queueTextPoint();
      });
    }
    function trackTextPoint(event: PointerEvent) {
      const held = textPointer;
      if (!held || held.id !== event.pointerId) return;
      if (!held.dragged) {
        const [x, y] = held.client;
        const moved = (sample: PointerEvent) => Math.hypot(sample.clientX - x, sample.clientY - y) >= 4;
        if (!moved(event) && !event.getCoalescedEvents?.().some(moved)) return;
        held.dragged = true;
        textClick = undefined;
        void runEditor(revision => textPoint(held.start, revision)).catch(options.onError);
      }
      const point = viewport.toPicture(inPane(event));
      if (point[0] === held.last[0] && point[1] === held.last[1]) return;
      held.last = point;
      waitingTextPoint = { ...held.start, point, extend: true };
      queueTextPoint();
    }
    function tapTextPoint(held: NonNullable<typeof textPointer>, event: PointerEvent) {
      const { clientX, clientY, timeStamp } = event;
      const previous = textClick;
      const continues = !held.start.extend && previous && timeStamp >= previous.time &&
        timeStamp - previous.time < 500 && Math.hypot(clientX - previous.client[0], clientY - previous.client[1]) < 5;
      const clickCount = continues ? previous.count % 4 + 1 : 1;
      textClick = held.start.extend ? undefined : { client: [clientX, clientY], time: timeStamp, count: clickCount };
      const sample = { ...held.start, point: viewport.toPicture(inPane(event)), clickCount };
      void runEditor(revision => textPoint(sample, revision)).catch(options.onError);
    }
    flushTextPointer = () => {
      const sample = waitingTextPoint;
      waitingTextPoint = undefined;
      if (sample) void runEditor(revision => textPoint(sample, revision)).catch(options.onError);
    };
    function releaseTextPointer() {
      const pointer = textPointer;
      textPointer = undefined;
      if (pointer && pane.hasPointerCapture(pointer.id)) pane.releasePointerCapture(pointer.id);
    }
    clearTextPointer = () => {
      waitingTextPoint = undefined;
      textClick = undefined;
      releaseTextPointer();
    };
    pane.addEventListener('pointerdown', event => {
      const active = editor?.textEdit;
      if (active && event.button === 0) {
        event.preventDefault();
        if (textPointer || finishingText) return;
        const geometry = textView?.shown ?? active;
        const point = viewport.toPicture(inPane(event));
        if (!inTextBounds(point, geometry.bounds)) {
          void finishText(true).catch(options.onError);
          return;
        }
        if (geometry.sequence !== active.sequence || active.composing || active.detached || textEdit?.composing) return;
        textEdit?.focus();
        const start = { point, session: active.session, sequence: geometry.sequence, extend: event.shiftKey };
        textPointer = { id: event.pointerId, start, client: [event.clientX, event.clientY], last: point, dragged: false };
        pane.setPointerCapture(event.pointerId);
        return;
      }
      if (event.button !== 0 || queuedPress || (gesture && gesture.end !== 'up') || displayedFrame === undefined ||
          reload.busy || (editing && !gesture) || !editor) return;
      const start = position(event);
      event.preventDefault();
      pane.dataset.nothingPointerFocus = '';
      pane.focus({ preventScroll: true });
      addressedHover = undefined;
      resetHover();
      if (event.pointerType !== 'touch') cursor = event;
      const pointer = ++viewportPointerSequence;
      const held: Gesture = {
        id: event.pointerId, pointer, session: editor.sessionId, scope: editor.scope,
        revision: doc.revision, frame: displayedFrame, start, last: start, travel: 0, busy: false, waiting: [], time: event.timeStamp,
        press: { phase: 'down', pointer, point: start.point, shift: start.shift, alt: start.alt,
          deep: deepest(event), pixel: 1 / viewport.scale, time: event.timeStamp,
          ...(!textEdit && {skipTextEdit: true}) },
      };
      if (playing) preview.pause();
      pane.setPointerCapture(event.pointerId);
      if (gesture) queuedPress = held;
      else {
        gesture = held;
        sendGesture(held, held.press);
      }
    }, { signal });
    pane.addEventListener('pointermove', event => {
      if (editor?.textEdit) {
        trackTextPoint(event);
        return;
      }
      const held = queuedPress ?? gesture;
      if (held) {
        if (held.id !== event.pointerId || held.end) return;
        remember(held, event);
        if (held === gesture) {
          showGesture(held);
          pump(held);
        }
      } else if (event.pointerType !== 'touch' && !event.buttons) {
        cursor = event;
        refreshPointer?.();
      }
    }, { signal });
    pane.addEventListener('pointerleave', () => {
      cursor = undefined;
      refreshPointer?.();
    }, { signal });
    pane.addEventListener('pointerup', event => {
      if (textPointer?.id === event.pointerId) {
        const held = textPointer;
        trackTextPoint(event);
        if (held.dragged) flushTextPointer?.();
        else tapTextPoint(held, event);
        releaseTextPointer();
        return;
      }
      const held = queuedPress ?? gesture;
      if (held?.id !== event.pointerId || held.end) return;
      remember(held, event, true);
      held.end = 'up';
      held.time = event.timeStamp;
      if (event.pointerType !== 'touch') cursor = event;
      band.hide();
      if (held === gesture) {
        showGesture(held);
        pump(held);
      }
    }, { signal });
    function cancel() {
      const held = queuedPress ?? gesture;
      if (!held || held.end) return;
      held.end = 'cancel';
      if (held === gesture) restoreGesturePreview(held);
      band.hide();
      if (pane.hasPointerCapture(held.id)) pane.releasePointerCapture(held.id);
      pump(held);
    }
    function lost(event: PointerEvent) {
      if (textPointer?.id === event.pointerId) {
        clearTextPointer?.();
        return;
      }
      if ((queuedPress ?? gesture)?.id === event.pointerId) cancel();
    }
    pane.addEventListener('pointercancel', lost, { signal });
    pane.addEventListener('lostpointercapture', lost, { signal });
    pane.ownerDocument.addEventListener('pointerdown', event => {
      if (event.button !== 0 || !editor?.textEdit || pane.contains(event.target as Node)) return;
      void finishText(true).catch(options.onError);
    }, { capture: true, signal });
    window.addEventListener('blur', () => {
      cursor = undefined;
      clearTextPointer?.();
      if (gesture) cancel();
      else if (addressedHover) setAddressedHover?.(null);
      else refreshPointer?.();
    }, { signal });
    // Pointer focus survives nudges. Tab switches back to keyboard navigation.
    const clearPointerFocus = () => { delete pane.dataset.nothingPointerFocus; };
    pane.addEventListener('blur', clearPointerFocus, { signal });
    signal.addEventListener('abort', clearPointerFocus, { once: true });
    for (const phase of ['keydown', 'keyup'] as const) {
      window.addEventListener(phase, event => {
        if (phase === 'keydown' && event.key === 'Tab') clearPointerFocus();
        if (event.key !== 'Control' && event.key !== 'Meta' && event.key !== 'Shift' && event.key !== 'Alt') return;
        if (cursor) cursor = { clientX: cursor.clientX, clientY: cursor.clientY,
          shiftKey: event.shiftKey, ctrlKey: event.ctrlKey, metaKey: event.metaKey, altKey: event.altKey };
        const held = queuedPress ?? gesture;
        if (held && !held.end && (held.last.shift !== event.shiftKey || held.last.alt !== event.altKey)) {
          held.last = { ...held.last, shift: event.shiftKey, alt: event.altKey };
          queueSample(held, held.last);
          if (held === gesture) {
            showGesture(held);
            pump(held);
          }
        } else if (cursor) refreshPointer?.();
      }, { signal });
    }
    if (!pane.hasAttribute('tabindex')) {
      pane.tabIndex = 0;
      signal.addEventListener('abort', () => pane.removeAttribute('tabindex'), { once: true });
    }
    // The preview owns layer nudges while focused. Timeline arrows still move its playhead.
    pane.addEventListener('keydown', event => {
      if (event.target !== pane || event.defaultPrevented || event.metaKey || event.ctrlKey ||
          !editor || editor.textEdit || playing || gesture || reload.busy || placementEdits.active !== undefined ||
          scrubs || displayedFrame === undefined || displayedRevision !== doc.revision) return;
      const { selections, scope, sessionId } = editor;
      if (!selections.length || selections.some(target => target.kind !== 'layer')) return;
      if (event.key === 'Enter' && selections.length === 1 && !event.shiftKey && !event.altKey) {
        if (!textEdit) return;
        event.preventDefault();
        const frame = displayedFrame, layer = selections[0];
        void runEditor(revision => displayedFrame === frame && editor?.sessionId === sessionId &&
          sameEditorTarget(editor.selection, layer)
          ? { op: 'beginTextEdit', revision, frame }
          : undefined).catch(options.onError);
        return;
      }
      const step = event.shiftKey ? 10 : 1;
      let delta: [number, number];
      switch (event.key) {
        case 'ArrowLeft': delta = [-step, 0]; break;
        case 'ArrowRight': delta = [step, 0]; break;
        case 'ArrowUp': delta = [0, -step]; break;
        case 'ArrowDown': delta = [0, step]; break;
        default: return;
      }
      event.preventDefault();
      const frame = displayedFrame;
      void runEditor(revision => {
        const current = editor;
        if (displayedFrame !== frame || current?.sessionId !== sessionId || current.scope !== scope ||
            selections.length !== current.selections.length ||
            selections.some((target, index) => !sameEditorTarget(target, current.selections[index]))) return;
        return { op: 'nudgeSelection', revision, frame, delta };
      }, true).catch(options.onError).finally(() => refreshPointer?.());
    }, { signal });
    window.addEventListener('keydown', event => {
      const held = queuedPress ?? gesture;
      if (event.key !== 'Escape' || held?.end || event.defaultPrevented ||
          (!held && (!editor?.pointTool || (event.target !== pane && event.target !== editPivot)))) return;
      event.preventDefault();
      event.stopPropagation();
      if (held) cancel();
      else void setPointTool().catch(options.onError);
    }, { capture: true, signal });
    disposePointer = () => {
      const held = gesture;
      const session = editor?.sessionId;
      if (!bridge.editor || (!held && !hover && !hovering && !editor?.hover)) return;
      if (held) close(held, false);
      // A request already handed off can settle after this presenter is disposed.
      return editorQueue.then(async () => {
        const current = await bridge.editor!({ op: 'getState' });
        if ('error' in current || current.result.sessionId !== session) return;
        if (held && current.result.viewportGesture?.pointer === held.pointer)
          await bridge.editor!({ op: 'viewportInput', phase: 'cancel', pointer: held.pointer,
            revision: current.result.revision, frame: held.frame });
        else if (current.result.hover)
          await bridge.editor!({ op: 'clearHover', revision: current.result.revision });
      }).catch(() => {});
    };
    // Delete and Backspace remove what is selected, wherever the focus is, except where they edit text.
    // Shift asks for the other way of removing a shot, as it does in Final Cut Pro and Resolve, and
    // Option does too, as in Premiere.
    window.addEventListener('keydown', event => {
      if ((event.key !== 'Delete' && event.key !== 'Backspace') || event.metaKey || event.ctrlKey || event.repeat) return;
      if (gesture || editor?.textEdit || typesText(event.target) || !removable()) return;
      event.preventDefault();
      void removeSelected(event.shiftKey || event.altKey).catch(options.onError);
    }, { signal });
  }

  /** Whether a key pressed on this element goes into text. */
  function typesText(target: EventTarget | null) {
    if (!(target instanceof HTMLElement)) return false;
    if (target.isContentEditable || target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
    return target instanceof HTMLInputElement &&
      !['button', 'checkbox', 'radio', 'range', 'submit', 'reset', 'color', 'file', 'image'].includes(target.type);
  }
  /** A clip or a layer is selected. A track is switched off and never removed. */
  function removable() {
    return !timeline.hasMarqueeKeySelection && editor?.selections.some(target => target.kind !== 'track') === true;
  }
  /**
   * Remove the selected clips and layers as one edit. The editing model says
   * whether the film closes up behind a shot and whether what is attached to it goes too.
   */
  function removeSelected(alternate = false) {
    // A key held on the timeline goes before the layer it belongs to.
    const key = timeline.heldKey;
    if (key && !reload.busy && !editing && !lead.grab) {
      const { layer, property, frame } = key;
      return runEditor(revision => ({op: 'removeKey', revision, layer, property, frame}), true);
    }
    if (!removable() || reload.busy || editing || placementEdits.active !== undefined || lead.grab) return Promise.resolve();
    const choice = alternate ? timeline.editing.removeAlternate : timeline.editing.remove;
    return runEditor(revision => {
      const targets = editor?.selections.filter(target => target.kind !== 'track') ?? [];
      return targets.length ? {op: 'remove', revision, targets, ...choice} : undefined;
    });
  }

  /**
   * Bringing media in. Where a dragged entry would land is drawn at once from
   * what this view knows, and redrawn when the engine has said where it lands.
   */
  function mountMedia(): MediaSource & { importFiles(files: string[]): Promise<MediaItem[]> } {
    const { signal } = abort;
    const listeners = mediaListeners;
    const box = document.createElement('div');
    box.className = 'nothing-media-ghost';
    box.dataset.role = 'media-ghost';
    box.hidden = true;
    pane.append(box);
    signal.addEventListener('abort', () => box.remove(), { once: true });
    // One question to the engine at a time, and only the latest is worth an answer.
    type Landing = { key: string; item: MediaItem; drop: MediaDrop; attachment?: TimelineAttachment };
    let shown: Landing | undefined;
    let refused = false;
    let asking = false;
    let wanted: Landing | undefined;
    type Pointer = { clientX: number; clientY: number };
    function inside(element: HTMLElement, { clientX, clientY }: Pointer) {
      const area = element.getBoundingClientRect();
      return clientX >= area.left && clientX < area.right && clientY >= area.top && clientY < area.bottom;
    }
    /** What letting `item` go here asks for, and where to draw it until the engine answers. */
    function aim(item: MediaItem, pointer: Pointer, alternate: boolean) {
      if (reload.busy || editing || placementEdits.active !== undefined || lead.grab) return;
      const model = timeline.editing;
      if (attachment && inside(attachment.element, pointer)) {
        const { x, y } = attachment.view.point(pointer);
        const spot = timeline.dropAt(x, y);
        if (spot) {
          const drop = trackDrop(item, spot, alternate ? model.dropAlternate : model.drop);
          return { drop, attachment, ghosts: guessedLanding(item, drop, spot, timeline.insertCut(spot.film), timeline.fps) };
        }
      }
      if (!inside(pane, pointer) || displayedFrame === undefined) return;
      // Over the picture it starts at the frame shown, in the scope the timeline shows.
      const frame = displayedFrame - timeline.scopeZero;
      if (frame < 0) return;
      const point = viewport.toPicture(inPane(pointer));
      const drop: MediaDrop = { source: item.source, scope: timeline.shownScope, frame, point };
      return { drop, picture: pictureBox(item, point, doc.size) };
    }
    function clear() {
      shown = wanted = undefined;
      refused = false;
      box.hidden = true;
      attachment?.view.setGhosts([]);
    }
    async function ask() {
      if (asking || !wanted || !bridge.editor) return;
      const asked = wanted;
      const { item, drop } = asked;
      wanted = undefined;
      asking = true;
      try {
        const reply = await bridge.editor({op: 'landMedia', revision: doc.revision, ...drop});
        if (disposed || shown !== asked) return;
        if ('error' in reply) {
          // A stale revision says nothing about the drop. Anything else says it cannot go there.
          if (reply.error.code !== 'staleRevision') {
            refused = true;
            box.hidden = true;
            asked.attachment?.view.setGhosts([]);
          }
        } else asked.attachment?.view.setGhosts(landedGhosts(item, reply.result, timeline.scopeZero));
      } catch (error) {
        if (!disposed && shown === asked) options.onError(error);
      } finally {
        asking = false;
        void ask();
      }
    }
    function dragOver(item: MediaItem, pointer: Pointer, alternate: boolean) {
      const aimed = aim(item, pointer, alternate);
      if (!aimed) {
        clear();
        return false;
      }
      const key = JSON.stringify(aimed.drop);
      const changed = key !== shown?.key || aimed.attachment !== shown?.attachment;
      if (changed) refused = false;
      if (aimed.picture) {
        const scale = viewport.scale, [left, top] = viewport.origin;
        box.style.left = left + aimed.picture.left * scale + 'px';
        box.style.top = top + aimed.picture.top * scale + 'px';
        box.style.width = aimed.picture.width * scale + 'px';
        box.style.height = aimed.picture.height * scale + 'px';
        box.hidden = refused;
        attachment?.view.setGhosts([]);
      } else box.hidden = true;
      if (changed) {
        if (aimed.ghosts) aimed.attachment?.view.setGhosts(aimed.ghosts);
        shown = wanted = { key, item, drop: aimed.drop, attachment: aimed.attachment };
        void ask();
      }
      return !refused;
    }
    async function drop(item: MediaItem, pointer: Pointer, alternate: boolean) {
      const aimed = aim(item, pointer, alternate);
      clear();
      if (!aimed) return;
      if (playing) preview.pause();
      await runEditor(revision => ({op: 'placeMedia', revision, ...aimed.drop}), true);
    }
    async function list() {
      if (!bridge.editor) return [];
      const reply = await bridge.editor({op: 'listMedia'});
      if ('error' in reply) throw new Error(reply.error.message);
      return reply.result.items;
    }
    async function importFiles(files: string[]) {
      if (!bridge.editor || !files.length) return [];
      const reply = await bridge.editor({op: 'importMedia', files});
      if ('error' in reply) throw new Error(reply.error.message);
      const sources = new Set(reply.result.sources);
      mediaChanged();
      return (await list()).filter(item => sources.has(item.source));
    }
    // Files dragged in from outside the window. What they are is not known
    // until they are let go, so only that they can be dropped is shown.
    const fromOutside = (event: DragEvent) => event.dataTransfer?.types.includes('Files') === true;
    function bindDrop(zone: HTMLElement, signal: AbortSignal) {
      zone.addEventListener('dragover', event => {
        if (!fromOutside(event)) return;
        event.preventDefault();
        event.dataTransfer!.dropEffect = 'copy';
      }, { signal });
      zone.addEventListener('drop', event => {
        if (!fromOutside(event)) return;
        event.preventDefault();
        const files = [...event.dataTransfer!.files].map(file => bridge.pathForFile?.(file) ?? '').filter(Boolean);
        const pointer = { clientX: event.clientX, clientY: event.clientY }, alternate = event.altKey;
        // Every file is brought in, and the first is placed where they were let go.
        void importFiles(files).then(items => {
          if (!signal.aborted && items[0]) return drop(items[0], pointer, alternate);
        }).catch(error => { if (!signal.aborted) options.onError(error); });
      }, { signal });
    }
    bindDrop(pane, signal);
    bindTimelineDrop = mounted => {
      const { signal } = mounted.abort;
      bindDrop(mounted.element, signal);
      signal.addEventListener('abort', () => { if (shown?.attachment === mounted) clear(); }, { once: true });
    };
    // An entry skimmed in the media pane shows over the film, as a browser
    // clip shows in the viewer. Letting go of it shows the film again.
    const skim = document.createElement('canvas');
    skim.className = 'nothing-media-skim';
    skim.dataset.role = 'media-skim';
    skim.hidden = true;
    skim.setAttribute('aria-hidden', 'true');
    pane.append(skim);
    signal.addEventListener('abort', () => skim.remove(), { once: true });
    const skimContext = skim.getContext('2d');
    function show(item: MediaItem | null, picture: MediaPicture | null) {
      showingMedia = item !== null && picture !== null && skimContext !== null;
      if (!item || !picture || !skimContext) {
        skim.hidden = true;
        delete skim.dataset.source;
        delete skim.dataset.frame;
        return;
      }
      if (skim.width !== picture.width) skim.width = picture.width;
      if (skim.height !== picture.height) skim.height = picture.height;
      reportPicture(picture);
      skimContext.putImageData(imageData(picture), 0, 0);
      skim.dataset.source = item.source;
      skim.dataset.frame = String(picture.frame);
      skim.hidden = false;
    }
    return {
      get fps() { return timeline.fps; },
      /** Wide enough to fill the picture pane, within what the engine draws. */
      get pictureWidth() { return Math.min(1024, Math.round(pane.clientWidth * (window.devicePixelRatio || 1))); },
      picture: bridge.mediaPicture ? (item, frame, width) => bridge.mediaPicture!(item.source, frame, width) : undefined,
      show,
      list, importFiles, dragOver, drop,
      dragEnd: clear,
      onChange(listener) {
        listeners.add(listener);
        return () => { listeners.delete(listener); };
      },
    };
  }
  const mediaSource = editor ? mountMedia() : undefined;

  /**
   * The values of the selected layer. The engine says what a layer has and
   * takes a value by its name: nothing here knows a kind of layer.
   */
  function mountProperties(): PropertySource {
    return {
      canvasTextEditing: !!textEdit,
      list: listProperties,
      onChange(listener) {
        propertyListeners.add(listener);
        return () => { propertyListeners.delete(listener); };
      },
      onPreview(listener) {
        propertyPreviewListeners.add(listener);
        listener(propertyPreview);
        return () => { propertyPreviewListeners.delete(listener); };
      },
      onPointControls(listener) {
        pointControlsListeners.add(listener);
        listener(propertyPointControls());
        return () => { pointControlsListeners.delete(listener); };
      },
      setPointTool,
      centerPivot() {
        return runPointCommand(revision => ({ op: 'centerPivot', revision }), true);
      },
      setGeometryAnchor(anchor) {
        return runPointCommand(revision => ({ op: 'setGeometryAnchor', revision, anchor }), true);
      },
      set(layer, property, value) {
        return runEditor(revision => timeline.sourceSample(timeline.previewFrame) ? undefined :
          ({op: 'setProperty', revision, layer, property, value, frame: timeline.cursor}), true);
      },
      setKeyed(layer, property, keyed) {
        return runEditor(revision => timeline.sourceSample(timeline.previewFrame) ? undefined :
          ({op: 'setKeyed', revision, layer, property, keyed, frame: timeline.cursor}), true);
      },
      removeKey(layer, property, frame) {
        return runEditor(revision => ({op: 'removeKey', revision, layer, property, frame}), true);
      },
      setEasing(layer, property, frame, easing) {
        return runEditor(revision => ({op: 'setEasing', revision, layer, property, frame, easing}), true);
      },
      run(layer, property): PropertyRun {
        if (timeline.sourceSample(timeline.previewFrame)) return { to() {}, async end() {} };
        // One value on its way and the newest waiting behind it, as a drag on the timeline is sent.
        let waiting: PropertyValue | undefined;
        let last: PropertyValue | undefined;
        let sending = false;
        let ended: (() => void) | undefined;
        // A keyed value is dragged at the frame the drag began on.
        const frame = timeline.cursor;
        scrubs++;
        updateBusy();
        const pump = () => {
          if (sending) return;
          if (waiting === undefined) {
            const done = ended;
            ended = undefined;
            done?.();
            return;
          }
          const value = waiting;
          waiting = undefined;
          sending = true;
          void runEditor(revision => ({op: 'setProperty', revision, layer, property, value, continues: true, frame}), true)
            .catch(options.onError)
            .finally(() => {
              sending = false;
              pump();
            });
        };
        return {
          to(value) {
            waiting = last = value;
            pump();
          },
          end() {
            return new Promise<void>(resolve => {
              ended = () => {
                // The engine hears that the run is over, and writes what it left.
                const closed = last === undefined ? Promise.resolve()
                  : runEditor(revision => ({op: 'endRun', revision})).catch(options.onError);
                void closed.finally(() => {
                  scrubs--;
                  updateBusy();
                  resolve();
                });
              };
              pump();
            });
          },
        };
      },
    };
  }
  const propertySource = editor ? mountProperties() : undefined;

  function inspectView(): EditorViewInspection {
    function acceptedDocument(): EditorViewSnapshot | undefined {
      if (disposed || !editor || reload.busy || editing || scrubs || lead.grab ||
          editor.sessionId !== doc.sessionId || editor.revision !== doc.revision || editor.dirty || editor.conflict ||
          editor.textEdit || editor.transform || editor.placementMove || editor.viewportGesture || editor.marquee) return;
      return {
        sessionId: doc.sessionId, revision: doc.revision, scope: editor.scope,
        frame: timeline.cursor, fps: doc.snapshot.fps, selections: editor.selections,
      };
    }
    function isCurrent({ sessionId, revision }: Revision) {
      return !disposed && !reload.busy && !!editor && !editor.dirty && !editor.conflict &&
        sessionId === doc.sessionId && revision === doc.revision;
    }
    return {
      document: acceptedDocument,
      isCurrent,
      preview() {
        const document = acceptedDocument(), picture = preview.displayedPicture;
        if (!document || !picture || picture.revision !== document.revision || showingMedia) return;
        const box = pane.getBoundingClientRect(), [x, y] = viewport.origin, scale = viewport.scale;
        const paneLeft = box.left + pane.clientLeft, paneTop = box.top + pane.clientTop;
        const left = paneLeft + x, top = paneTop + y;
        const minX = Math.max(paneLeft, left), minY = Math.max(paneTop, top);
        const [width, height] = doc.size;
        const maxX = Math.min(paneLeft + pane.clientWidth, left + width * scale);
        const maxY = Math.min(paneTop + pane.clientHeight, top + height * scale);
        return {
          ...document, frame: picture.frame, picture, pictureSize: [width, height],
          bounds: new DOMRect(minX, minY, Math.max(0, maxX - minX), Math.max(0, maxY - minY)),
          toPicture: ([u, v]): ViewPoint => [(u - left) / scale, (v - top) / scale],
          pixel: 1 / scale,
        };
      },
      async hitPreview(snapshot, point) {
        if (!isCurrent(snapshot) || !bridge.editor) return;
        const { revision, frame, pixel } = snapshot;
        const reply = await bridge.editor({ op: 'hitTest', revision, frame, point, pixel });
        if ('error' in reply) {
          if (reply.error.code === 'staleRevision') return;
          throw new Error(reply.error.message);
        }
        if (isCurrent(snapshot)) return reply.result;
      },
      timelineAt([clientX, clientY]) {
        const document = acceptedDocument();
        if (!document || !attachment || timeline.dragging) return;
        const { x, y } = attachment.view.point({ clientX, clientY });
        const hit = timeline.hitTest(x, y);
        if (hit) return { document, hit, frame: timeline.frameAt(x) };
      },
    };
  }

  let disposal: Promise<void> | undefined;
  function dispose() {
    if (disposal) return disposal;
    disposed = true;
    syncClipDragPreview();
    const owner = editor;
    const moving = placementEdits.active !== undefined;
    const scrubbing = scrubs > 0;
    const pointer = disposePointer?.();
    clearTextPointer?.();
    textEdit?.dispose();
    abort.abort();
    disposePreviewMarkers();
    hud?.dispose();
    unsubscribe?.();
    const refreshing = reload.dispose();
    const stopping = preview.dispose();
    const timelineRemoved = detachTimeline();
    const edits = editorQueue.then(async () => {
      await pointer;
      if (!owner) return;
      if (owner.textEdit) await discardTextEdit(owner);
      if ((moving || scrubbing) && bridge.editor) {
        const current = await bridge.editor({ op: 'getState' });
        if ('result' in current && current.result.sessionId === owner.sessionId) {
          const state = current.result;
          if (moving && state.placementMove)
            await bridge.editor({ op: 'cancelPlacementMove', revision: state.revision });
          else if (scrubbing)
            await bridge.editor({ op: 'endRun', revision: state.revision });
        }
      }
    }).catch(() => {});
    return disposal = Promise.all([edits, refreshing, stopping, timelineRemoved]).then(() => {});
  }

  if (options.timeline) {
    try { attachTimeline({ ...options, timeline: options.timeline }); }
    catch (error) { void dispose(); throw error; }
  }
  seek(options.frame ?? 0);
  const previewView = {
    reopen: () => reload.refresh(),
    /** Highlight the addressed layer in the preview HUD, or release it with null. */
    setHover: (layer: LayerRef | null) => setAddressedHover?.(layer),
    /** Present an editable marker in the active scope. Returns false if unavailable. */
    openMarkerDetails,
    /** Enable or disable audio during paused timeline hover. */
    setAudioSkimming: (enabled: boolean) => preview.setAudioSkimming(enabled),
    /** Zoom of the preview. A level of one shows the picture at true size. */
    zoom: {
      get level() { return viewport.zoom; },
      get fitted() { return viewport.fitted; },
      fit() { viewport.fit(); layout(); },
      to(level: number) { viewport.zoomTo(level); layout(); },
      step(direction: 1 | -1) { viewport.step(direction); layout(); },
    },
    /** What the film can place, and what dragging one of those over this viewer does. For a media pane. */
    media: mediaSource,
    /** What the selected layer has, and how a value of it is set. For a properties pane. */
    properties: propertySource,
    /** Read accepted edit and view state without changing the film or selection. */
    inspect: editor ? inspectView() : undefined,
  };
  const viewer = {
    ...previewView,
    get document() { return doc; },
    get playing() { return playing; },
    timeline,
    /** Reread the mounted timeline's CSS palette on the next animation frame. */
    refreshTimelinePalette() { attachment?.view.refreshPalette(); },
    /** Move the timeline skim at client coordinates, or clear it with null. */
    setTimelineSkim(client: ViewPoint | null) { attachment?.view.setSkim(client); },
    seek,
    async play() {
      if (editor?.textEdit) await finishText(true).catch(options.onError);
      if (reload.busy || editing || lead.grab || editor?.textEdit) return;
      const { scope } = timeline.layout();
      const range = scope[0] === 0 && scope[1] === doc.snapshot.duration ? undefined : scope;
      if (range && !doc.supportsPlaybackRange) {
        options.onError(new Error('Bounded playback is unavailable'));
        return;
      }
      const start = timeline.previewFrame;
      preview.showSource();
      await preview.play(start, timeline.skimFrame ?? undefined, range);
    },
    pause() {
      preview.pause();
      timeline.clearSkim();
    },
    editor: editor && {
      undo: () => runEditor(revision => ({op: 'undo', revision})),
      renameTimeline: (name: string, scope?: string) => runEditor(revision => ({op: 'renameTimeline', revision, name, scope})),
      /** What Delete does. `alternate` is what Shift-Delete does. */
      remove: removeSelected,
      redo: () => runEditor(revision => ({op: 'redo', revision})),
      // A save writes the artwork a drop created, which can then be placed again.
      save: () => runEditor(revision => ({op: 'save', revision})).then(mediaChanged),
    },
    dispose() { void dispose(); },
  };
  return { viewer, preview: previewView, readState, publishState, attachTimeline, detachTimeline, dispose,
    externalChange: () => reload.changed() };
}
