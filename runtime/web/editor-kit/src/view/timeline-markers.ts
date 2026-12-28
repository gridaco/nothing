import type { MarkerSpan, MarkerTime, TimelineMarker } from '../client/types.ts';
import type { TimelineController, TimelineLayout } from '../timeline/index.ts';

const markerHeight = 13;

/** Leave room for clip markers at the top of each lane. The tip meets the clip edge. */
export function clipTopInset(rowHeight: number, bottomInset: number) {
  return rowHeight > markerHeight ? markerHeight - 3 : bottomInset;
}

function showTime(time: MarkerTime) {
  if (time.kind === 'frames') return String(time.frame);
  return time.numerator + (time.denominator === 1 ? '' : '/' + time.denominator) + 's';
}

function readTime(text: string): MarkerTime {
  const input = text.trim();
  const frames = /^(\d+)f?$/.exec(input);
  const frame = Number(frames?.[1]);
  if (frames && Number.isSafeInteger(frame) && frame <= 0xffffffff) return {kind: 'frames', frame};
  const seconds = /^(\d+)(?:([/.])(\d+))?s$/.exec(input);
  if (seconds) {
    const [, whole, operator, tail = ''] = seconds;
    const numerator = Number(operator === '.' ? whole + tail : whole);
    const denominator = operator === '.' ? 10 ** tail.length : operator === '/' ? Number(tail) : 1;
    if (Number.isSafeInteger(numerator) && Number.isSafeInteger(denominator) && denominator > 0) {
      return {kind: 'seconds', numerator, denominator};
    }
  }
  throw new Error('Enter a nonnegative frame or time, such as 24f, 0.5s, or 1/48000s.');
}

function shiftTime(time: MarkerTime, frames: number, [rate, scale]: [number, number]): MarkerTime {
  if (!frames) return time;
  if (time.kind === 'frames') {
    const frame = time.frame + frames;
    if (frame >= 0 && frame <= 0xffffffff) return {kind: 'frames', frame};
  } else {
    const numerator = BigInt(time.numerator) * BigInt(rate) +
      BigInt(frames) * BigInt(scale) * BigInt(time.denominator);
    const denominator = BigInt(time.denominator) * BigInt(rate);
    if (numerator >= 0n) {
      let divisor = denominator;
      let remainder = numerator % denominator;
      while (remainder) [divisor, remainder] = [remainder, divisor % remainder];
      const n = Number(numerator / divisor);
      const d = Number(denominator / divisor);
      if (Number.isSafeInteger(n) && Number.isSafeInteger(d)) {
        return {kind: 'seconds', numerator: n, denominator: d};
      }
    }
  }
  throw new Error('That marker time is outside the supported range.');
}

function timeInFrames(time: MarkerTime, [rate, scale]: [number, number]) {
  return time.kind === 'frames' ? time.frame : time.numerator / time.denominator * rate / scale;
}

function sameNote(a: TimelineMarker, b: TimelineMarker) {
  return a.label === b.label && JSON.stringify(a.span) === JSON.stringify(b.span);
}

interface MarkerButton {
  element: HTMLButtonElement;
  caption: HTMLSpanElement;
  marker: TimelineMarker;
  range: [number, number];
  row: number;
  ignoreClick: boolean;
  clicks: number;
}

export interface MarkerFields {
  label: string;
  start: string;
  end: string;
}

export interface MarkerDetails extends MarkerFields {
  save(fields: MarkerFields): Promise<void>;
}

export type MarkerIdentity = Pick<TimelineMarker, 'file' | 'id'>;

export type MountMarkerDetails = (root: HTMLElement, signal: AbortSignal) => (details: MarkerDetails) => void;

export function editableMarker(controller: TimelineController, { file, id }: MarkerIdentity) {
  if (!controller.canSetMarker) return;
  return controller.markers.find(marker => !marker.projected && marker.file === file && marker.id === id);
}

export function requireCurrentMarker(controller: TimelineController, marker: TimelineMarker) {
  const current = editableMarker(controller, marker);
  if (!current || !sameNote(current, marker)) {
    throw new Error('This marker changed. Reopen it to edit the latest version.');
  }
  return current;
}

export function mountMarkerEditor(root: HTMLElement, controller: TimelineController, signal: AbortSignal,
                                  mountDetails?: MountMarkerDetails) {
  const showDetails = mountDetails?.(root, signal);
  return (identity: MarkerIdentity): boolean => {
    if (signal.aborted || !showDetails) return false;
    const marker = editableMarker(controller, identity);
    if (!marker) return false;
    const at = marker.span.kind === 'point' ? marker.span.at : marker.span.start;
    showDetails({
      label: marker.label ?? '',
      start: showTime(at),
      end: marker.span.kind === 'range' ? showTime(marker.span.end) : '',
      async save(fields) {
        if (signal.aborted) return;
        const current = requireCurrentMarker(controller, marker);
        const start = readTime(fields.start);
        const span: MarkerSpan = fields.end.trim()
          ? {kind: 'range', start, end: readTime(fields.end)}
          : {kind: 'point', at: start};
        await controller.setMarker(current, span, fields.label || undefined);
      },
    });
    return true;
  };
}

export function mountMarkers(
  root: HTMLElement,
  plot: HTMLElement,
  controller: TimelineController,
  signal: AbortSignal,
  onError: (error: unknown) => void,
  mountDetails?: MountMarkerDetails,
) {
  const overlay = document.createElement('div');
  overlay.className = 'nothing-timeline-markers';
  plot.append(overlay);

  function markerShape() {
    const shape = document.createElement('span');
    shape.className = 'nothing-timeline-marker-shape';
    return shape;
  }

  const draft = document.createElement('div');
  draft.className = 'nothing-timeline-marker nothing-timeline-marker-draft';
  draft.hidden = true;
  draft.append(markerShape());
  overlay.append(draft);
  let view: TimelineLayout | undefined;
  let held: {
    button: MarkerButton;
    marker: TimelineMarker;
    pointer: number;
    x: number;
    edge: boolean;
    moved: boolean;
    delta: number;
  } | undefined;

  const openMarkerDetails = mountMarkerEditor(root, controller, signal, mountDetails);
  signal.addEventListener('abort', () => {
    if (held?.button.element.hasPointerCapture(held.pointer))
      held.button.element.releasePointerCapture(held.pointer);
    finish();
  }, { once: true });
  function open(marker: TimelineMarker) {
    return marker.projected ? controller.canEditMarkers && controller.enter(marker.scope) : openMarkerDetails(marker);
  }

  function paint(element: HTMLElement, start: number, end: number | null, top: number) {
    const max = view!.width - view!.gutter;
    const anchor = controller.frameToX(start) - view!.gutter;
    const left = Math.max(0, Math.min(anchor - (end === null ? 6 : 0), max - 12));
    const right = end === null ? left + 12 : controller.frameToX(end) - view!.gutter;
    element.dataset.kind = end === null ? 'point' : 'range';
    element.style.left = left + 'px';
    element.style.width = Math.max(12, Math.min(max, right) - left) + 'px';
    element.style.top = top - (view!.bodyTop - view!.heights.ruler) + 1 + 'px';
    const compactRuler = !element.hasAttribute('data-on-clip') && view!.heights.ruler < 14;
    element.style.height = compactRuler ? (view!.heights.ruler - 1) + 'px' : '';
    element.style.overflow = compactRuler ? 'clip' : '';
  }

  function begin(event: PointerEvent, button: MarkerButton) {
    if (held || event.button !== 0 || !controller.canEditMarkers || button.marker.projected || controller.dragging) return;
    button.ignoreClick = false;
    const edge = (event.target instanceof HTMLElement && !!event.target.closest('[data-marker-edge=end]')) ||
      (event.altKey && button.marker.span.kind === 'point');
    held = {button, marker: button.marker, pointer: event.pointerId, x: event.clientX, edge, moved: false, delta: 0};
    button.element.setPointerCapture(event.pointerId);
  }

  function move(event: PointerEvent) {
    if (!held || event.pointerId !== held.pointer || !view) return;
    const {button, marker, x, edge} = held;
    if (!held.moved && Math.abs(event.clientX - x) < 4) return;
    held.moved = true;
    controller.clearSkim();
    const [lo, hi] = button.range;
    const delta = Math.round((event.clientX - x) / view.pixelsPerFrame);
    const [start, end] = [marker.start, marker.end ?? null];
    const authoredStart = marker.span.kind === 'point' ? marker.span.at : marker.span.start;
    const startFloor = Math.ceil(-timeInFrames(authoredStart, controller.fps));
    if (edge && end === null) {
      held.delta = Math.max(0, Math.min(delta, Math.floor(hi - start)));
    } else if (edge && end !== null) {
      const shortest = Math.min(0, Math.floor(start - end) + 1);
      held.delta = Math.max(shortest, Math.min(delta, Math.floor(hi - end)));
    } else {
      held.delta = Math.min(Math.max(0, Math.floor(hi - (end ?? start + 1))),
        Math.max(Math.min(0, Math.ceil(lo - start)), startFloor, delta));
    }
    button.element.dataset.dragging = 'true';
    draft.hidden = false;
    draft.toggleAttribute('data-on-clip', button.element.hasAttribute('data-on-clip'));
    paint(draft, edge ? start : start + held.delta, edge ? (end ?? start) + held.delta :
      end === null ? null : end + held.delta, button.row);
  }

  function finish(event?: PointerEvent, commit = false) {
    if (!held || (event && event.pointerId !== held.pointer)) return;
    const {button, marker, edge, delta, moved} = held;
    held = undefined;
    draft.hidden = true;
    delete button.element.dataset.dragging;
    if (!moved) return;
    button.ignoreClick = true;
    button.clicks = 0;
    if (!commit || !delta) return;
    // A projected view can change when another edit trims or moves the owner.
    if (button.marker.start !== marker.start || button.marker.end !== marker.end || !sameNote(button.marker, marker)) return;
    try {
      const shift = (time: MarkerTime) => shiftTime(time, delta, controller.fps);
      const original = marker.span;
      const span: MarkerSpan = edge
        ? original.kind === 'point'
          ? {kind: 'range', start: original.at, end: shift(original.at)}
          : {kind: 'range', start: original.start, end: shift(original.end)}
        : original.kind === 'point'
          ? {kind: 'point', at: shift(original.at)}
          : {kind: 'range', start: shift(original.start), end: shift(original.end)};
      void controller.setMarker(marker, span, marker.label ?? undefined)?.catch(reason => { if (!signal.aborted) onError(reason); });
    } catch (reason) {
      onError(reason);
    }
  }

  const buttons = new Map<string, MarkerButton>();
  return {
    openMarkerDetails,
    keyboard(event: KeyboardEvent) {
      if (event.key === 'Escape' && held) {
        event.preventDefault();
        finish();
        return true;
      }
      if (!controller.canEditMarkers || event.key.toLowerCase() !== 'm' ||
          event.metaKey || event.ctrlKey || event.altKey || event.shiftKey) return false;
      event.preventDefault();
      if (!event.repeat) void controller.addMarkerAtSkim().catch(error => { if (!signal.aborted) onError(error); });
      return true;
    },
    layout(next: TimelineLayout) {
      view = next;
      const used = new Set<string>();
      const clips = new Map(view.rows.flatMap(row => row.clips.map(clip => [clip.placement.path, {row, clip}] as const)));
      const max = view.width - view.gutter;
      const selected = controller.selectedMarker;
      const rulerMarkers: MarkerButton[] = [];
      for (const marker of controller.markers) {
        if (!marker.visible) continue;
        const placement = marker.clip ? clips.get(marker.clip) : undefined;
        const top = marker.clip ? placement?.row.top : next.bodyTop - next.heights.ruler;
        if (top === undefined || (placement && (top < view.bodyTop || placement.row.height <= markerHeight))) continue;
        const start = controller.frameToX(marker.start) - view.gutter;
        const end = marker.end == null ? start : controller.frameToX(marker.end) - view.gutter;
        if (end < 0 || start > max) continue;
        const key = [marker.file, marker.id, marker.occurrence, marker.clip].join('\0');
        used.add(key);
        let button = buttons.get(key);
        if (!button) {
          const element = document.createElement('button');
          element.type = 'button';
          element.className = 'nothing-timeline-marker';
          element.dataset.role = 'timeline-marker';
          const caption = document.createElement('span');
          caption.className = 'nothing-timeline-marker-label';
          caption.setAttribute('aria-hidden', 'true');
          const edge = document.createElement('span');
          edge.dataset.markerEdge = 'end';
          element.append(markerShape(), caption, edge);
          button = {element, marker, caption, range: view.scope, row: top, ignoreClick: false, clicks: 0};
          const entry = button;
          element.addEventListener('pointerdown', event => begin(event, entry), { signal });
          element.addEventListener('pointermove', move, { signal });
          element.addEventListener('pointerup', event => finish(event, true), { signal });
          element.addEventListener('pointercancel', event => finish(event), { signal });
          element.addEventListener('lostpointercapture', event => finish(event), { signal });
          element.addEventListener('click', event => {
            if (entry.ignoreClick && event.detail !== 0) {
              entry.ignoreClick = false;
              return;
            }
            entry.clicks = event.detail === 1 ? 1 : event.detail === 2 && entry.clicks === 1 ? 2 : 0;
            controller.selectMarker(entry.marker);
          }, { signal });
          element.addEventListener('dblclick', event => {
            if (entry.clicks === 2 || event.detail === 0) open(entry.marker);
          }, { signal });
          element.addEventListener('keydown', event => {
            if (event.key !== 'F2' && event.key !== 'Enter') return;
            if (open(entry.marker)) event.preventDefault();
          }, { signal });
          element.addEventListener('contextmenu', event => {
            if (!open(entry.marker)) return;
            event.preventDefault();
            event.stopPropagation();
          }, { signal });
          buttons.set(key, button);
          overlay.append(element);
        }
        button.marker = marker;
        button.range = placement?.clip.placement.project ?? view.scope;
        button.row = top;
        const el = button.element;
        const note = marker.label?.trim();
        el.dataset.markerId = marker.id;
        el.dataset.projected = String(marker.projected);
        el.toggleAttribute('data-on-clip', !!placement);
        el.toggleAttribute('data-end-clipped', end > max);
        el.title = note || 'Marker';
        if (marker.projected && controller.canEditMarkers) el.title += ' · Open its timeline';
        else if (!marker.projected && mountDetails && controller.canSetMarker) el.title += ' · Double-click to edit';
        el.setAttribute('aria-label', note || 'Marker');
        el.setAttribute('aria-pressed', String(selected?.file === marker.file && selected.id === marker.id));
        button.caption.textContent = placement ? '' : note ?? '';
        paint(el, marker.start, marker.end ?? null, top);
        if (!placement) rulerMarkers.push(button);
      }
      rulerMarkers.sort((a, b) => a.marker.start - b.marker.start);
      for (const [index, button] of rulerMarkers.entries()) {
        const left = Number.parseFloat(button.element.style.left);
        const next = rulerMarkers[index + 1];
        const right = next ? Number.parseFloat(next.element.style.left) : max;
        button.caption.style.maxWidth = button.marker.end != null ? '' :
          Math.max(0, Math.min(112, right - left - 16)) + 'px';
      }
      for (const [key, button] of buttons) {
        if (used.has(key)) continue;
        if (held?.button === button) finish();
        button.element.remove();
        buttons.delete(key);
      }
    },
  };
}
