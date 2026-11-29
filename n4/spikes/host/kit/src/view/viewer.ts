// Browser entry for a parent that wants both N4 surfaces in its own layout.
import type { EditorCommand, EditorState, MediaDrop, MediaItem, MediaPicture, PlacementDestination, PropertyList, PropertyValue, ReopenedDocument, RevisionChange, TransformState, ViewerBridge, ViewerDocument } from '../client/types.ts';
import { continuesSession, LiveReload } from '../client/live-reload.ts';
import { TimelineController, magneticEditing, type EditingModel, type Placement } from '../timeline/index.ts';
import { mountPreview, imageData, type PreviewEvents } from './preview.ts';
import { mountTimeline, type OwnSlide } from './timeline.ts';
import { mountEditorHud } from './editor-hud.ts';
import { mountMarquee } from './marquee.ts';
import { PreviewViewport } from './viewport.ts';
import { gestureMatrix, handleCursor, type Matrix } from './transform-preview.ts';
import { guessedLanding, landedGhosts, pictureBox, trackDrop } from './media-drop.ts';
import type { MediaSource } from './media-pane.ts';
import type { PropertyRun, PropertySource } from './properties-pane.ts';
import { labelOf } from './property-fields.ts';

/** `level` counts screen pixels for one picture pixel, so one is true size. */
export interface PreviewZoom { level: number; fitted: boolean }

export interface ViewerOptions {
  /**
   * The canvas that shows the film. The viewer places it inside its parent
   * element, which is the pane the picture is zoomed and panned in. The pane
   * should be positioned and should hide what overflows it.
   */
  preview: HTMLCanvasElement;
  /** A canvas that covers the same pane. The outline is drawn on it in screen pixels. */
  hud?: HTMLCanvasElement;
  timeline: HTMLElement;
  frame?: number;
  onPicture?: (frame: number, playing: boolean, document: ViewerDocument) => void;
  onPlayback?: (playing: boolean) => void;
  onRefreshing?: (refreshing: boolean) => void;
  onRefresh?: (document: ViewerDocument, change: RevisionChange) => void;
  onEditorState?: (state: EditorState) => void;
  onZoom?: (zoom: PreviewZoom) => void;
  /**
   * What dragging the edge of a shot does. `magneticEditing` ripples, as Final Cut
   * Pro does. `trackEditing` moves the edge alone, as Premiere and Resolve do.
   */
  editing?: EditingModel;
  /** Something a person should be told that is no failure. Without this it goes to `onError`. */
  onNotice?: (text: string) => void;
  onError: PreviewEvents['error'];
}

export async function mountViewer(bridge: ViewerBridge, options: ViewerOptions) {
  // A save may arrive between opening the native session and mounting its surfaces.
  let changedWhileOpening = false;
  let onChange = () => { changedWhileOpening = true; };
  const unsubscribe = bridge.onProjectChange?.(() => onChange());
  try {
    const initial = await bridge.inspect();
    let editor: EditorState | undefined;
    if (initial.editable && bridge.editor) {
      const response = await bridge.editor({op: 'getState'});
      if ('error' in response) throw new Error(response.error.message);
      editor = response.result;
    }
    const { viewer, externalChange } = mountDocument(bridge, options, initial, editor, unsubscribe);
    onChange = externalChange;
    if (changedWhileOpening) externalChange();
    return viewer;
  } catch (error) {
    unsubscribe?.();
    throw error;
  }
}

type ViewerEditorCommand = Extract<EditorCommand, {
  op: 'select' | 'enterScope' | 'setTrackEnabled' | 'undo' | 'redo' | 'save' | 'reload' |
    'beginPlacementMove' | 'updatePlacementMove' | 'finishPlacementMove' | 'cancelPlacementMove' |
    'beginMarquee' | 'updateMarquee' | 'finishMarquee' | 'cancelMarquee' | 'hoverAt' | 'clearHover' |
    'beginTransform' | 'updateTransform' | 'finishTransform' | 'cancelTransform' | 'setProperty' | 'endRun' | 'setKeyed' | 'moveKey' |
    'removeKey' | 'setEasing' | 'placeMedia' | 'remove'
}>;

function mountDocument(
  bridge: ViewerBridge, options: ViewerOptions, initial: ViewerDocument,
  startingEditor?: EditorState, unsubscribe?: () => void,
) {
  let doc = initial;
  let editor = startingEditor;
  let publishedEditor: EditorState | undefined;
  let playing = false;
  let disposed = false;
  let editing = false;
  let deferredSeek: number | undefined;
  let displayedFrame: number | undefined;
  let editorQueue = Promise.resolve();
  /** Told when what the film can place may have changed. */
  const mediaListeners = new Set<() => void>();
  const mediaChanged = () => { for (const listener of mediaListeners) listener(); };
  /** Told when the selection, a value of a layer or the playhead under a keyed value may have changed. */
  const propertyListeners = new Set<() => void>();
  let propertiesOf: string | undefined;
  /** The last list of the selection's values, asked once for the pane and the timeline. */
  let listing: { of: string; frame: number; list: Promise<PropertyList | undefined> } | undefined;
  /** Whether that list has a keyed value, which is another value at another frame. */
  let keyedShown = false;
  /** Lists asked for and not yet answered. A film that plays asks for one at a time. */
  let listsWaiting = 0;
  /** Values being dragged. One busy span covers each run. */
  let scrubs = 0;
  // A drag keeps one install in flight and replaces the position waiting behind it.
  // `path` follows the moving placement's address and `origin` is where it started.
  const slide: { waiting?: PlacementDestination; busy: boolean; path?: string; origin?: string } = { busy: false };
  function endSlide() {
    slide.path = slide.origin = undefined;
    updateBusy();
  }
  function sendSlide(to: PlacementDestination) {
    return runEditor(revision => ({op: 'updatePlacementMove', revision, ...to}), true).catch(options.onError);
  }
  function pumpSlide() {
    if (slide.busy || slide.waiting === undefined) return;
    const to = slide.waiting;
    slide.waiting = undefined;
    slide.busy = true;
    void sendSlide(to).finally(() => {
      slide.busy = false;
      pumpSlide();
    });
  }
  /**
   * A layer held by a handle. The outline is drawn from `now` at once. `base`
   * is the change the engine has installed, and `sending` the one on its way.
   */
  const lead: { grab?: TransformState; now?: Matrix; base?: Matrix; sending?: Matrix } = {};
  /** Lets go of a held layer when the engine says the gesture is over. */
  let gestureOver: (() => void) | undefined;
  const hud = editor && options.hud && bridge.hud ? mountEditorHud(options.hud, bridge, options.onError) : undefined;
  const abort = new AbortController();
  const surface = options.preview;
  const parent = surface.parentElement;
  if (!parent) throw new Error('The preview canvas needs a parent element to be zoomed and panned in');
  const pane: HTMLElement = parent;
  // Zoom and pan belong to this view. The engine hears of them only as the view of an outline.
  const viewport = new PreviewViewport(doc.size);
  let announced: PreviewZoom | undefined;
  /** A pointer position in the pane, in CSS pixels. */
  function inPane(event: { clientX: number; clientY: number }): [number, number] {
    const box = pane.getBoundingClientRect();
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
    style.imageRendering = viewport.zoom >= 2 ? 'pixelated' : '';
    refreshHud();
    const zoom = { level: viewport.zoom, fitted: viewport.fitted };
    if (announced?.level !== zoom.level || announced.fitted !== zoom.fitted) options.onZoom?.(announced = zoom);
  }
  const reload = new LiveReload(reopenDocument, {
    onError: options.onError,
    onBusy: updateBusy,
  });
  const timeline = new TimelineController(
    doc.snapshot,
    intent => requestSeek(intent.frame, intent.phase),
    frame => {
      if (frame === null) preview.clearSkim();
      else preview.skim(frame);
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
      beginPlacementMove(occurrence, edge, mode) {
        slide.waiting = undefined;
        slide.path = slide.origin = occurrence;
        updateBusy();
        void runEditor(revision => ({op: 'beginPlacementMove', revision, occurrence, ...(edge && {edge, mode})}))
          .catch(options.onError);
      },
      updatePlacementMove(to) {
        slide.waiting = to;
        pumpSlide();
      },
      finishPlacementMove() {
        const to = slide.waiting;
        slide.waiting = undefined;
        if (to !== undefined) void sendSlide(to);
        return runEditor(revision => ({op: 'finishPlacementMove', revision})).catch(options.onError).finally(endSlide);
      },
      cancelPlacementMove() {
        slide.waiting = undefined;
        return runEditor(revision => ({op: 'cancelPlacementMove', revision}), true)
          .catch(options.onError).finally(endSlide);
      },
      moveKey(layer, property, frame, to) {
        // Settled once the timeline has the keys the move left, or the ones it had.
        return runEditor(revision => ({op: 'moveKey', revision, layer, property, frame, to}), true)
          .catch(options.onError).then(showKeys);
      },
    },
  );
  const preview = mountPreview(options.preview, bridge, doc, {
    picture(frame, running) {
      displayedFrame = frame;
      if (running) timeline.setPlaybackFrame(frame);
      refreshHud();
      followPlayhead();
      options.onPicture?.(frame, running, doc);
    },
    playback(active, startFrame) {
      playing = active;
      if (!disposed) view.setPlaying(active);
      if (startFrame !== undefined) timeline.setPlaybackFrame(startFrame);
      timeline.setSkimmingEnabled(!active && !reload.busy && !editing);
      refreshHud();
      options.onPlayback?.(active);
    },
    seeking(active) {
      view.setSeeking(active);
    },
    error(error) {
      // Accepting a reload can supersede a seek from the previous revision.
      if (!reload.busy && !editing && !disposed) options.onError(error);
    },
  });
  const media = ({ waveforms, revision }: ViewerDocument) => ({
    waveforms,
    thumbnail: async (placement: Placement, frame: number) => {
      const picture = await bridge.thumbnail(frame, 0, placement.path);
      return picture?.revision === revision ? imageData(picture) : null;
    },
  });
  timeline.editing = options.editing ?? magneticEditing;
  const view = mountTimeline(options.timeline, timeline, media(doc));

  function refreshHud() {
    if (!hud) return;
    const visible = editor && (editor.hover || editor.selections.some(target => target.kind === 'layer'));
    if (!editor || playing || displayedFrame === undefined || !visible) hud.clear();
    else hud.draw(doc, displayedFrame, editor.hudVersion, viewport.view, lead.grab && lead.base);
  }

  function acceptState(state: EditorState) {
    if (publishedEditor?.sessionId === state.sessionId && publishedEditor.hudVersion >= state.hudVersion) return;
    editor = state;
    publishedEditor = state;
    if (lead.grab && !state.transform) gestureOver?.();
    // What the pointer would hold shows in its cursor. A held layer keeps the cursor it was taken with.
    if (!lead.grab) pane.style.cursor = handleCursor(state.handle);
    timeline.setEditorState(state);
    options.onEditorState?.(state);
    refreshHud();
    // A layer has other values after an edit, and another layer has its own.
    const shown = state.revision + ' ' + JSON.stringify(state.selections);
    if (shown !== propertiesOf) {
      propertiesOf = shown;
      propertiesChanged();
    }
  }

  function propertiesChanged() {
    for (const listener of propertyListeners) listener();
    void showKeys();
  }

  /**
   * A keyed value is another value at another frame, so the list is asked
   * again where the playhead has moved on. While one answer is on its way
   * the next waits, so a film that plays faster than the engine answers
   * skips frames and leaves no line of questions behind it.
   */
  function followPlayhead() {
    if (keyedShown && listsWaiting === 0 && listing?.frame !== timeline.cursor) propertiesChanged();
  }

  /**
   * What each selected layer has at the playhead. One question answers the
   * pane and the timeline, until an edit, the selection or the playhead moves on.
   */
  function listProperties(): Promise<PropertyList | undefined> {
    const frame = timeline.cursor;
    const of = propertiesOf + ' ' + frame;
    if (listing?.of === of) return listing.list;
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
      if (listed && listing?.of === of)
        keyedShown = listed.layers.some(layer => layer.properties.some(property => property.state === 'keyed'));
      return listed;
    }).finally(() => {
      listsWaiting--;
      if (!disposed) followPlayhead();
    });
    listing = { of, frame, list };
    return list;
  }

  /** Give the timeline the keys of the selected layers, which it draws under their clips. */
  async function showKeys() {
    if (!editor) return;
    const list = await listProperties().catch(() => undefined);
    if (!list || disposed) return;
    timeline.setLayerKeys(list.layers.map(({ layer, properties }) => ({
      layer,
      properties: properties.filter(property => property.keys?.length).map(property => ({
        name: property.name,
        label: labelOf(property.name),
        frames: property.keys!.map(key => key.frame),
      })),
    })));
  }

  function updateBusy() {
    // One busy span covers a whole drag, so controls do not flicker on every step.
    const busy = reload.busy || editing || slide.path !== undefined || lead.grab !== undefined || scrubs > 0;
    view.setRefreshing(busy);
    if (busy) preview.pause();
    timeline.setSkimmingEnabled(!busy && !playing);
    if (!busy && deferredSeek !== undefined) {
      const frame = Math.min(deferredSeek, doc.snapshot.duration - 1);
      deferredSeek = undefined;
      timeline.setPlaybackFrame(frame);
      preview.seek(frame, 'exact');
    }
    options.onRefreshing?.(busy);
  }

  function requestSeek(frame: number, phase: 'scrub' | 'exact') {
    if (reload.busy || editing) deferredSeek = frame;
    else preview.seek(frame, phase);
  }

  function seek(frame: number) {
    if (disposed) return;
    if (!Number.isSafeInteger(frame)) throw new RangeError('Expected an integer project frame');
    timeline.setPlaybackFrame(Math.max(0, Math.min(doc.snapshot.duration - 1, frame)));
    requestSeek(timeline.cursor, 'exact');
  }

  /** `own` is an edit this viewer asked for. Only a change from outside is pointed out. */
  function installDocument(result: ReopenedDocument, state?: EditorState, own = false) {
    const { parked, change, ...accepted } = result;
    const transition = continuesSession(doc, accepted, change) ? change : undefined;
    let carried: OwnSlide | undefined;
    // A step of this viewer's own move: the clips already follow the pointer, so
    // carry their filmstrips to the new addresses and skip the change marks.
    const from = state ? slide.path : undefined;
    if (from === undefined) timeline.replace(accepted.snapshot, own ? undefined : transition);
    else {
      // A cancelled move returns to the address it started from.
      const to = state!.placementMove?.occurrence ?? slide.origin!;
      const before = timeline.siblings(from);
      timeline.replace(accepted.snapshot, undefined, to);
      const after = timeline.siblings(to);
      // The moved placement changes its address. A ripple moves clips on every
      // lane. The rest of each lane keeps its order, so they pair up in place.
      // A trimmed start or a rolled cut changes an address and leaves every
      // picture on its film frame, so those filmstrips are carried without a shift.
      const gesture = state!.placementMove;
      const still = gesture?.kind === 'roll' || (gesture?.kind === 'trim' && gesture.edge === 'start');
      const pair = (old?: Placement, now?: Placement) => old && now && old.path !== now.path
        ? [{ from: old.path, to: now.path, delta: still ? 0 : now.project[0] - old.project[0] }] : [];
      const lane = (scope: Placement[], track: string, held: string) =>
        scope.filter(placement => placement.track === track && placement.path !== held);
      const tracks = [...new Set(before.map(placement => placement.track))];
      carried = { moved: [
        ...pair(before.find(placement => placement.path === from), after.find(placement => placement.path === to)),
        // A lane that gained or lost a clip has no clip in its place to carry to.
        ...tracks.flatMap(track => {
          const was = lane(before, track, from), now = lane(after, track, to);
          return was.length === now.length ? was.flatMap((old, index) => pair(old, now[index])) : [];
        }),
      ] };
      slide.path = to;
    }
    doc = accepted;
    viewport.setPicture(doc.size);
    // This picture has the step of the gesture that was on its way.
    if (lead.grab && lead.sending) lead.base = lead.sending;
    if (state) acceptState(state);
    layout();
    view.setMedia(media(doc), transition?.timeline, carried, own);
    if (!state && deferredSeek === undefined && timeline.cursor !== parked.frame) deferredSeek = timeline.cursor;
    preview.replace(doc, parked);
    // A reload can follow files that came or went.
    if (!own) mediaChanged();
    options.onRefresh?.(doc, change);
  }

  function runEditor(command: (revision: number) => ViewerEditorCommand | undefined, changesPicture = false) {
    const next = editorQueue.then(async () => {
      if (disposed || !editor || !bridge.editor) return;
      const request = command(doc.revision);
      if (!request) return;
      if (changesPicture) {
        editing = true;
        updateBusy();
      }
      try {
        const reply = await bridge.editor(request);
        if (disposed) return;
        if ('error' in reply) {
          if (reply.error.code === 'diskConflict') {
            const current = await bridge.editor({op: 'getState'});
            if (!disposed && 'result' in current) acceptState(current.result);
          }
          throw new Error(reply.error.message);
        }
        const state = 'state' in reply.result ? reply.result.state : reply.result;
        if (reply.transition) installDocument(reply.transition, state, request.op !== 'reload');
        else acceptState(state);
        const notice = 'notice' in reply.result ? reply.result.notice : undefined;
        if (notice) (options.onNotice ?? (text => options.onError(new Error(text))))(notice);
      } finally {
        if (changesPicture && !disposed) {
          editing = false;
          updateBusy();
        }
      }
    });
    editorQueue = next.catch(() => {});
    return next;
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
    signal.addEventListener('abort', () => {
      observer.disconnect();
      // Hand the canvas back as it was given.
      for (const property of ['position', 'left', 'top', 'width', 'height', 'image-rendering'])
        surface.style.removeProperty(property);
    }, { once: true });
    measure([pane.clientWidth, pane.clientHeight]);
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
    type Input = { point: [number, number]; scale: number; client: [number, number]; constrain: boolean };
    /**
     * A press is `pending` until the engine says whether it holds a layer. It
     * then moves, turns or scales that layer, or draws a rectangle.
     */
    type Gesture = {
      id: number; revision: number; frame: number; start: Input; last?: Input;
      mode: 'pending' | 'marquee' | 'transform' | 'over'; released?: boolean; cancelled?: boolean;
    };
    let gesture: Gesture | undefined;
    let latest: ViewerEditorCommand | undefined;
    let scheduled = 0;
    let pending = false;
    /** `scale` is CSS pixels for one picture pixel: a pointer is as precise as one of those. */
    function pointer(event: PointerEvent) {
      const [w, h] = doc.size;
      const point = viewport.toPicture(inPane(event)), [x, y] = point;
      return {
        point, scale: viewport.scale, inside: x >= 0 && x < w && y >= 0 && y < h,
        client: [event.clientX, event.clientY] as [number, number], constrain: event.shiftKey,
      };
    }
    function send(command: ViewerEditorCommand) {
      return runEditor(revision => revision === command.revision ? command : undefined).catch(options.onError);
    }
    function schedulePointer(command: ViewerEditorCommand) {
      latest = command;
      schedule();
    }
    function schedule() {
      if (!latest || scheduled || pending || signal.aborted) return;
      scheduled = requestAnimationFrame(() => {
        scheduled = 0;
        if (!latest) return;
        const command = latest;
        latest = undefined;
        pending = true;
        void send(command).finally(() => {
          pending = false;
          schedule();
        });
      });
    }
    function resetPointer() {
      latest = undefined;
      cancelAnimationFrame(scheduled);
      scheduled = 0;
    }
    signal.addEventListener('abort', resetPointer, { once: true });
    const moved = (held: Gesture) => held.last !== undefined &&
      Math.hypot(held.last.client[0] - held.start.client[0], held.last.client[1] - held.start.client[1]) >= 4;
    function beginMarquee(held: Gesture) {
      const { revision, frame, start } = held;
      // The engine decides how forgiving a pick is. It only needs the size of a screen pixel.
      return send({op: 'beginMarquee', revision, frame, point: start.point, threshold: 4 / start.scale, pixel: 1 / start.scale});
    }
    function showBand(held: Gesture) {
      if (moved(held)) band.show(held.start.client, held.last!.client, pane.getBoundingClientRect());
    }

    // A drag keeps one step in flight and replaces the one waiting behind it,
    // as a move on the timeline does. Each step takes the revision it finds.
    const pull: { waiting?: Input; busy: boolean } = { busy: false };
    function sendPull(step: Input) {
      if (lead.grab) lead.sending = gestureMatrix(lead.grab, step.point, step.constrain);
      return runEditor(revision => ({op: 'updateTransform', revision, point: step.point, constrain: step.constrain}), true)
        .catch(options.onError);
    }
    function pumpPull() {
      if (pull.busy || !pull.waiting || !lead.grab) return;
      const step = pull.waiting;
      pull.waiting = undefined;
      pull.busy = true;
      void sendPull(step).finally(() => {
        pull.busy = false;
        pumpPull();
      });
    }
    function leadTo(step: Input) {
      if (!lead.grab) return;
      // The outline goes with the pointer now. The picture follows when the engine has drawn it.
      lead.now = gestureMatrix(lead.grab, step.point, step.constrain);
      hud?.lead(lead.now);
      pull.waiting = step;
      pumpPull();
    }
    // A change from outside ends a gesture in the engine, with what it had done kept.
    // The pointer is still down: it holds nothing from here, and letting go asks for nothing.
    gestureOver = () => {
      if (gesture?.mode === 'transform') gesture.mode = 'over';
      endPull();
    };
    function endPull() {
      lead.grab = lead.now = lead.base = lead.sending = undefined;
      pull.waiting = undefined;
      hud?.lead();
      if (editor) pane.style.cursor = handleCursor(editor.handle);
      updateBusy();
    }
    function finishPull() {
      const step = pull.waiting;
      pull.waiting = undefined;
      if (step) void sendPull(step);
      return runEditor(revision => ({op: 'finishTransform', revision})).catch(options.onError).finally(endPull);
    }
    function cancelPull() {
      pull.waiting = undefined;
      return runEditor(revision => ({op: 'cancelTransform', revision}), true).catch(options.onError).finally(endPull);
    }

    /** Ask the engine what the press holds, then carry on as the pointer has gone meanwhile. */
    async function hold(held: Gesture) {
      const { revision, frame, start } = held;
      await send({op: 'beginTransform', revision, frame, point: start.point, pixel: 1 / start.scale});
      if (signal.aborted) return;
      const grab = editor?.transform ?? undefined;
      if (grab) {
        lead.grab = grab;
        lead.now = lead.base = lead.sending = undefined;
        updateBusy();
        if (held.cancelled) void cancelPull();
        else if (held.released) {
          if (moved(held)) pull.waiting = held.last;
          void finishPull();
        } else {
          held.mode = 'transform';
          if (held.last) leadTo(held.last);
        }
        return;
      }
      // Nothing to hold. The press has selected what was under it, and a drag draws a rectangle.
      if (held.cancelled || (held.released && !moved(held))) return;
      await beginMarquee(held);
      if (held.released) void send({op: 'finishMarquee', revision, point: held.last!.point});
      else if (held.cancelled) void send({op: 'cancelMarquee', revision});
      else {
        held.mode = 'marquee';
        showBand(held);
        if (held.last) schedulePointer({op: 'updateMarquee', revision, point: held.last.point});
      }
    }

    pane.addEventListener('pointerdown', event => {
      if (event.button !== 0 || gesture || lead.grab || displayedFrame === undefined || reload.busy || editing) return;
      // A press beside the picture starts a rectangle too. The engine keeps its area inside the picture.
      const input = pointer(event);
      event.preventDefault();
      resetPointer();
      const frame = displayedFrame, revision = doc.revision;
      if (playing) preview.pause();
      // With Command or Control held, a press draws a rectangle even over a layer, as it does in Figma.
      const marquee = event.metaKey || event.ctrlKey;
      const held: Gesture = { id: event.pointerId, revision, frame, start: input, mode: marquee ? 'marquee' : 'pending' };
      gesture = held;
      pane.setPointerCapture(event.pointerId);
      if (marquee) void beginMarquee(held);
      else void hold(held);
    }, { signal });
    pane.addEventListener('pointermove', event => {
      const input = pointer(event);
      if (gesture) {
        if (gesture.id !== event.pointerId) return;
        gesture.last = input;
        if (gesture.mode === 'transform') leadTo(input);
        else if (gesture.mode === 'marquee') {
          showBand(gesture);
          schedulePointer({op: 'updateMarquee', revision: gesture.revision, point: input.point});
        }
      } else if (event.pointerType !== 'touch' && !event.buttons && !playing && !reload.busy && !editing && !lead.grab && displayedFrame !== undefined) {
        const revision = doc.revision;
        schedulePointer(input.inside
          ? {op: 'hoverAt', revision, frame: displayedFrame, point: input.point, pixel: 1 / input.scale}
          : {op: 'clearHover', revision});
      }
    }, { signal });
    pane.addEventListener('pointerleave', () => {
      if (!gesture && !lead.grab) schedulePointer({op: 'clearHover', revision: doc.revision});
    }, { signal });
    function cancel() {
      if (!gesture) return;
      const held = gesture;
      gesture = undefined;
      band.hide();
      resetPointer();
      if (pane.hasPointerCapture(held.id)) pane.releasePointerCapture(held.id);
      held.cancelled = true;
      if (held.mode === 'marquee') void send({op: 'cancelMarquee', revision: held.revision});
      else if (held.mode === 'transform') void cancelPull();
    }
    pane.addEventListener('pointerup', event => {
      if (gesture?.id !== event.pointerId) return;
      const held = gesture;
      held.last = pointer(event);
      held.released = true;
      gesture = undefined;
      band.hide();
      resetPointer();
      if (held.mode === 'marquee') void send({op: 'finishMarquee', revision: held.revision, point: held.last.point});
      else if (held.mode === 'transform') {
        if (moved(held)) pull.waiting = held.last;
        void finishPull();
      }
    }, { signal });
    function lost(event: PointerEvent) {
      if (gesture?.id === event.pointerId) cancel();
    }
    pane.addEventListener('pointercancel', lost, { signal });
    pane.addEventListener('lostpointercapture', lost, { signal });
    window.addEventListener('blur', () => {
      if (gesture) cancel();
      else if (!lead.grab) {
        resetPointer();
        void send({op: 'clearHover', revision: doc.revision});
      }
    }, { signal });
    window.addEventListener('keydown', event => {
      if (event.key !== 'Escape' || !gesture) return;
      event.preventDefault();
      event.stopPropagation();
      cancel();
    }, { capture: true, signal });
    // Delete and Backspace remove what is selected, wherever the focus is, except where they edit text.
    // Shift asks for the other way of removing a shot, as it does in Final Cut Pro and Resolve, and
    // Option does too, as in Premiere.
    window.addEventListener('keydown', event => {
      if ((event.key !== 'Delete' && event.key !== 'Backspace') || event.metaKey || event.ctrlKey || event.repeat) return;
      if (gesture || typesText(event.target) || !removable()) return;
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
    return editor?.selections.some(target => target.kind !== 'track') === true;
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
    if (!removable() || reload.busy || editing || slide.path !== undefined || lead.grab) return Promise.resolve();
    const choice = alternate ? timeline.editing.removeAlternate : timeline.editing.remove;
    if (playing) preview.pause();
    return runEditor(revision => {
      const targets = editor?.selections.filter(target => target.kind !== 'track') ?? [];
      return targets.length ? {op: 'remove', revision, targets, ...choice} : undefined;
    }, true);
  }

  /**
   * Bringing media in. Where a dragged entry would land is drawn at once from
   * what this view knows, and redrawn when the engine has said where it lands.
   */
  function mountMedia(): MediaSource & { importFiles(files: string[]): Promise<MediaItem[]> } {
    const { signal } = abort;
    const listeners = mediaListeners;
    const box = document.createElement('div');
    box.className = 'n4-media-ghost';
    box.dataset.role = 'media-ghost';
    box.hidden = true;
    pane.append(box);
    signal.addEventListener('abort', () => box.remove(), { once: true });
    // One question to the engine at a time, and only the latest is worth an answer.
    let shown: string | undefined;
    let refused: string | undefined;
    let asking = false;
    let wanted: { key: string; item: MediaItem; drop: MediaDrop } | undefined;
    type Pointer = { clientX: number; clientY: number };
    function inside(element: HTMLElement, { clientX, clientY }: Pointer) {
      const area = element.getBoundingClientRect();
      return clientX >= area.left && clientX < area.right && clientY >= area.top && clientY < area.bottom;
    }
    /** What letting `item` go here asks for, and where to draw it until the engine answers. */
    function aim(item: MediaItem, pointer: Pointer, alternate: boolean) {
      if (reload.busy || editing || slide.path !== undefined || lead.grab) return;
      const model = timeline.editing;
      const spot = inside(options.timeline, pointer) ? timeline.dropAt(view.point(pointer).x, view.point(pointer).y) : null;
      if (spot) {
        const drop = trackDrop(item, spot, alternate ? model.dropAlternate : model.drop);
        return { drop, ghosts: guessedLanding(item, drop, spot, timeline.insertCut(spot.film), timeline.fps) };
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
      shown = refused = wanted = undefined;
      box.hidden = true;
      view.setGhosts([]);
    }
    async function ask() {
      if (asking || !wanted || !bridge.editor) return;
      const { key, item, drop } = wanted;
      wanted = undefined;
      asking = true;
      try {
        const reply = await bridge.editor({op: 'landMedia', revision: doc.revision, ...drop});
        if (shown !== key) return;
        if ('error' in reply) {
          // A stale revision says nothing about the drop. Anything else says it cannot go there.
          if (reply.error.code !== 'staleRevision') {
            refused = key;
            box.hidden = true;
            view.setGhosts([]);
          }
        } else if (drop.track !== undefined) view.setGhosts(landedGhosts(item, reply.result, timeline.scopeZero));
      } catch (error) {
        options.onError(error);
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
      if (aimed.picture) {
        const scale = viewport.scale, [left, top] = viewport.origin;
        box.style.left = left + aimed.picture.left * scale + 'px';
        box.style.top = top + aimed.picture.top * scale + 'px';
        box.style.width = aimed.picture.width * scale + 'px';
        box.style.height = aimed.picture.height * scale + 'px';
        box.hidden = refused === key;
        view.setGhosts([]);
      } else box.hidden = true;
      if (key !== shown) {
        shown = key;
        refused = undefined;
        if (aimed.ghosts) view.setGhosts(aimed.ghosts);
        wanted = { key, item, drop: aimed.drop };
        void ask();
      }
      return refused !== key;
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
    for (const zone of [pane, options.timeline]) {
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
        void importFiles(files).then(items => items[0] && drop(items[0], pointer, alternate)).catch(options.onError);
      }, { signal });
    }
    // An entry skimmed in the media pane shows over the film, as a browser
    // clip shows in the viewer. Letting go of it shows the film again.
    const skim = document.createElement('canvas');
    skim.className = 'n4-media-skim';
    skim.dataset.role = 'media-skim';
    skim.hidden = true;
    skim.setAttribute('aria-hidden', 'true');
    pane.append(skim);
    signal.addEventListener('abort', () => skim.remove(), { once: true });
    const skimContext = skim.getContext('2d');
    function show(item: MediaItem | null, picture: MediaPicture | null) {
      if (!item || !picture || !skimContext) {
        skim.hidden = true;
        delete skim.dataset.source;
        delete skim.dataset.frame;
        return;
      }
      if (skim.width !== picture.width) skim.width = picture.width;
      if (skim.height !== picture.height) skim.height = picture.height;
      skimContext.putImageData(imageData({ ...picture, generation: 0, revision: doc.revision }), 0, 0);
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
      list: listProperties,
      onChange(listener) {
        propertyListeners.add(listener);
        return () => { propertyListeners.delete(listener); };
      },
      set(layer, property, value) {
        return runEditor(revision => ({op: 'setProperty', revision, layer, property, value, frame: timeline.cursor}), true);
      },
      setKeyed(layer, property, keyed) {
        return runEditor(revision => ({op: 'setKeyed', revision, layer, property, keyed, frame: timeline.cursor}), true);
      },
      removeKey(layer, property, frame) {
        return runEditor(revision => ({op: 'removeKey', revision, layer, property, frame}), true);
      },
      setEasing(layer, property, frame, easing) {
        return runEditor(revision => ({op: 'setEasing', revision, layer, property, frame, easing}), true);
      },
      run(layer, property): PropertyRun {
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

  seek(options.frame ?? 0);
  const viewer = {
    get document() { return doc; },
    get playing() { return playing; },
    timeline,
    seek,
    play() {
      return reload.busy || editing ? Promise.resolve() : preview.play(timeline.cursor, timeline.skimFrame ?? undefined);
    },
    pause() {
      preview.pause();
      timeline.clearSkim();
    },
    reopen: () => reload.refresh(),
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
    editor: editor && {
      undo: () => runEditor(revision => ({op: 'undo', revision}), true),
      /** What Delete does. `alternate` is what Shift-Delete does. */
      remove: removeSelected,
      redo: () => runEditor(revision => ({op: 'redo', revision}), true),
      // A save writes the artwork a drop created, which can then be placed again.
      save: () => runEditor(revision => ({op: 'save', revision})).then(mediaChanged),
    },
    dispose() {
      if (disposed) return;
      disposed = true;
      abort.abort();
      hud?.clear();
      unsubscribe?.();
      reload.dispose();
      preview.dispose();
      view.dispose();
    },
  };
  return { viewer, externalChange: () => reload.changed() };
}
