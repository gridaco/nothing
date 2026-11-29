// Browser entry for a parent that wants both N4 surfaces in its own layout.
import type { EditorCommand, EditorState, PlacementDestination, ReopenedDocument, RevisionChange, TransformState, ViewerBridge, ViewerDocument } from '../client/types.ts';
import { continuesSession, LiveReload } from '../client/live-reload.ts';
import { TimelineController, magneticEditing, type EditingModel, type Placement } from '../timeline/index.ts';
import { mountPreview, imageData, type PreviewEvents } from './preview.ts';
import { mountTimeline, type OwnSlide } from './timeline.ts';
import { mountEditorHud } from './editor-hud.ts';
import { mountMarquee } from './marquee.ts';
import { PreviewViewport } from './viewport.ts';
import { gestureMatrix, handleCursor, type Matrix } from './transform-preview.ts';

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
    'beginTransform' | 'updateTransform' | 'finishTransform' | 'cancelTransform'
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
    },
  );
  const preview = mountPreview(options.preview, bridge, doc, {
    picture(frame, running) {
      displayedFrame = frame;
      if (running) timeline.setPlaybackFrame(frame);
      refreshHud();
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
    // What the pointer would hold shows in its cursor. A held layer keeps the cursor it was taken with.
    if (!lead.grab) pane.style.cursor = handleCursor(state.handle);
    timeline.setEditorState(state);
    options.onEditorState?.(state);
    refreshHud();
  }

  function updateBusy() {
    // One busy span covers a whole drag, so controls do not flicker on every step.
    const busy = reload.busy || editing || slide.path !== undefined || lead.grab !== undefined;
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
      mode: 'pending' | 'marquee' | 'transform'; released?: boolean; cancelled?: boolean;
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
  }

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
    editor: editor && {
      undo: () => runEditor(revision => ({op: 'undo', revision}), true),
      redo: () => runEditor(revision => ({op: 'redo', revision}), true),
      save: () => runEditor(revision => ({op: 'save', revision})),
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
