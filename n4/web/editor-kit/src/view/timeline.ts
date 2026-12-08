import { headerHeight, rowHeight } from '../timeline/index.ts';
import type { Placement, TimelineController, TimelineLayout } from '../timeline/index.ts';
import type { TimelineChange } from '../client/types.ts';
import { planThumbnails, thumbnailKey } from '../timeline/thumbnails.ts';
import { formatTimelineTime, rulerMarks } from '../timeline/time.ts';
import { waveLevel } from '../timeline/wave.ts';
import { mountMarkers, type MountMarkerDetails } from './timeline-markers.ts';
import { createTimelineControls } from './timeline-controls.ts';
import { ThumbnailCache } from './thumbnail-cache.ts';
import { mountMarquee } from './marquee.ts';
import { bindSkimPointer, type SkimHold } from './skim-pointer.ts';
export type { SkimHold } from './skim-pointer.ts';

/** An accepted step of the viewer's own move: where each occurrence was and where it is now. */
export interface OwnSlide {
  moved: { from: string; to: string; delta: number }[];
}

export interface TimelineMedia {
  /** Peaks from 0 to 255 for each sound placement, by its address. */
  waveforms?: Readonly<Record<string, readonly number[]>>;
  thumbnail?: (placement: Placement, frame: number) => Promise<ImageData | null>;
}

/** Where something dragged over the timeline would land, in film frames. */
export interface TimelineGhost { track: string; start: number; end: number; label?: string }

const thumbnailCacheLimit = 64;
const rulerLabelInset = 4;
const rulerFontSize = 12;

/**
 * The colours the canvas draws with. A host sets them as custom properties on
 * the timeline or above it, the same way it styles the rest of the surface,
 * and may give each colour scheme its own. The canvas reads them again when
 * the system switches schemes or the host requests a palette refresh.
 */
const paletteDefaults = {
  background: '#18181b',
  ruler: '#222225',
  tick: '#52525b',
  tickText: '#b4b4bc',
  laneLine: '#27272a',
  shot: '#303035',
  composition: '#303035',
  overlay: '#303035',
  sound: '#303035',
  wave: '#71717a',
  clipText: '#ededf0',
  selection: '#aad2f5',
  accent: '#aad2f5',
  key: '#a1a1aa',
  range: '#3f3f46',
};
type Palette = typeof paletteDefaults;
function readPalette(element: Element): Palette {
  const style = getComputedStyle(element);
  const palette = { ...paletteDefaults };
  for (const name of Object.keys(palette) as (keyof Palette)[]) {
    const property = '--n4-timeline-' + name.replace(/[A-Z]/g, c => '-' + c.toLowerCase());
    const value = style.getPropertyValue(property).trim();
    if (value) palette[name] = value;
  }
  return palette;
}
/** The fill of a clip, by what it places. */
function clipColor(palette: Palette, placement: Placement) {
  if (!placement.track.startsWith('V')) return palette.sound;
  if (placement.children?.length) return palette.composition;
  return placement.track === 'V1' ? palette.shot : palette.overlay;
}

export function mountTimeline(
  mount: HTMLElement,
  controller: TimelineController,
  initial: TimelineMedia = {},
  onError: (error: unknown) => void = console.error,
  mountMarkerDetails?: MountMarkerDetails,
  presentation?: { refreshing: boolean; playing: boolean; seeking: boolean },
  skimHold?: SkimHold,
) {
  const abort = new AbortController();
  const { signal } = abort;
  const controls = createTimelineControls(controller, signal);
  const { root, plot, canvas, handle } = controls;
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('The timeline requires a 2D canvas');
  const g = ctx;
  mount.append(root);
  // Read at draw time so the host's stylesheet has applied.
  let palette = paletteDefaults;
  let paletteStale = true;
  let media = initial;
  let ghosts: TimelineGhost[] = [];
  let active = true;
  let raf = 0;
  let drag: { pointer: number; target: HTMLElement; offset: number } | null = null;
  let layout: TimelineLayout | undefined;
  let drawnTimeUnit = controller.timeUnit;
  let selection = controller.selection;
  let thumbnailLayout: TimelineLayout | undefined;
  let thumbnails = planThumbnails(controller.layout());
  let pending = thumbnails.wanted.values();
  let busy = false;
  let { refreshing = false, playing = false, seeking = false } = presentation ?? {};
  root.toggleAttribute('data-playing', playing);
  const bitmaps = new ThumbnailCache<HTMLCanvasElement>(thumbnailCacheLimit);
  const band = mountMarquee(plot);
  const markers = mountMarkers(root, plot, controller, signal, onError, mountMarkerDetails);

  function invalidate() {
    if (active && !raf) raf = requestAnimationFrame(draw);
  }

  function updateThumbnails(next: TimelineLayout) {
    if (thumbnailLayout === next) return;
    thumbnailLayout = next;
    thumbnails = planThumbnails(next);
    pending = thumbnails.wanted.values();
    bitmaps.trim(thumbnails.wanted);
  }

  async function sample() {
    if (busy || !active || refreshing || playing || seeking || controller.dragging || !media.thumbnail) return;
    updateThumbnails(controller.layout());
    let request = pending.next();
    while (!request.done && bitmaps.has(request.value.key)) request = pending.next();
    if (request.done) return;
    const { key, placement, frame, start, end } = request.value;
    const entry = bitmaps.begin(key, placement.path, frame, start, end);
    busy = true;
    try {
      const data = await media.thumbnail(placement, frame);
      if (!active || !bitmaps.accepts(entry)) return;
      if (data) {
        const tile = document.createElement('canvas');
        tile.width = data.width;
        tile.height = data.height;
        tile.getContext('2d')!.putImageData(data, 0, 0);
        bitmaps.complete(entry, tile);
      } else bitmaps.complete(entry, null);
    } catch {
      if (active) bitmaps.complete(entry, null);
    } finally {
      busy = false;
      bitmaps.trim(thumbnails.wanted);
      invalidate();
      // Each completed request can start the next visible sample even if the
      // window is occluded and Chromium has suspended paint callbacks.
      void sample();
    }
  }

  function text(s: string, x: number, y: number, color: string, maxWidth?: number) {
    if (maxWidth !== undefined && g.measureText(s).width > maxWidth) {
      if (maxWidth < g.measureText('…').width) return;
      const chars = Array.from(s);
      let first = 0;
      let last = chars.length;
      while (first < last) {
        const count = Math.ceil((first + last) / 2);
        const candidate = chars.slice(0, count).join('') + '…';
        if (g.measureText(candidate).width <= maxWidth) first = count;
        else last = count - 1;
      }
      s = chars.slice(0, first).join('') + '…';
    }
    g.fillStyle = color;
    g.fillText(s, x, y);
  }

  function draw() {
    raf = 0;
    if (paletteStale) {
      palette = readPalette(root);
      paletteStale = false;
    }
    if (!active) return;
    const l = controller.layout();
    updateThumbnails(l);
    const { width: w, height: h, gutter, bodyTop } = l;
    const plotWidth = w - gutter;
    const plotHeight = Math.max(1, h - headerHeight);
    const ratio = window.devicePixelRatio || 1;
    const bw = Math.max(1, Math.round(plotWidth * ratio));
    const bh = Math.max(1, Math.round(plotHeight * ratio));
    if (canvas.width !== bw) canvas.width = bw;
    if (canvas.height !== bh) canvas.height = bh;
    // Keep hit testing in mount coordinates. The bitmap holds only the plot.
    const scaleX = bw / plotWidth;
    const scaleY = bh / plotHeight;
    const snapX = (x: number) => gutter + Math.round((x - gutter) * scaleX) / scaleX;
    g.setTransform(scaleX, 0, 0, scaleY, -gutter * scaleX, -headerHeight * scaleY);
    g.fillStyle = palette.background;
    g.fillRect(gutter, headerHeight, plotWidth, plotHeight);
    g.fillStyle = palette.ruler;
    g.fillRect(gutter, headerHeight, plotWidth, l.heights.ruler);
    const tail = Math.max(gutter, snapX(controller.frameToX(l.scope[1])));
    if (tail < w) {
      g.fillStyle = 'rgb(0 0 0 / 8%)';
      g.fillRect(tail, headerHeight, w - tail, plotHeight);
    }
    g.textBaseline = 'middle';
    g.font = `${rulerFontSize}px system-ui, sans-serif`;
    drawnTimeUnit = controller.timeUnit;
    // A full em per digit or separator bounds the ink of the longest time label.
    const labelLength = formatTimelineTime(Math.ceil(l.visible[1] - l.scope[0]), controller.fps, drawnTimeUnit).length;
    const leadingPixels = rulerFontSize * labelLength;
    const { ticks, subticks } = rulerMarks(l.visible, l.scope[0], controller.fps, plotWidth, leadingPixels, drawnTimeUnit);
    const tickHeight = Math.min(10, l.heights.ruler);
    const subtickHeight = Math.min(5, l.heights.ruler);
    g.fillStyle = palette.tick;
    g.globalAlpha = 0.5;
    for (const frame of subticks) {
      g.fillRect(snapX(controller.frameToX(frame)), bodyTop - subtickHeight, 1, subtickHeight);
    }
    g.globalAlpha = 1;
    for (const { frame } of ticks) {
      g.fillRect(snapX(controller.frameToX(frame)), bodyTop - tickHeight, 1, tickHeight);
    }
    g.save();
    g.beginPath();
    g.rect(gutter + rulerLabelInset, headerHeight, Math.max(0, plotWidth - 2 * rulerLabelInset), l.heights.ruler);
    g.clip();
    const labelY = bodyTop - Math.min(8, l.heights.ruler / 2);
    for (const { frame, label } of ticks) {
      text(label, controller.frameToX(frame) + rulerLabelInset, labelY, palette.tickText);
    }
    g.restore();
    g.save();
    g.beginPath();
    g.rect(gutter, bodyTop, plotWidth, Math.max(0, h - bodyTop));
    g.clip();
    for (const row of l.rows) {
      const y = row.top,
        mid = y + row.height / 2;
      const clipInset = Math.min(3, (row.height - 1) / 2);
      const selected = row.selected || row.id === controller.selection?.id;
      g.fillStyle = palette.laneLine;
      g.fillRect(gutter, y + row.height - 1, plotWidth, 1);
      g.save();
      g.beginPath();
      g.rect(gutter, y, plotWidth, row.height);
      g.clip();
      for (const clip of row.clips) {
        const { placement, x } = clip;
        const cw = Math.max(1, clip.right - x - 1);
        const top = y + clipInset;
        const height = row.height - 2 * clipInset;
        const isPicture = placement.track.startsWith('V');
        const isSelected = clip.selected || placement.path === controller.selection?.id;
        if (placement.enabled === false) g.globalAlpha = 0.42;
        // Each clip is a rounded card in the colour of what it places.
        g.save();
        g.beginPath();
        g.roundRect(x, top, cw, height, Math.min(4, cw / 2));
        g.clip();
        g.fillStyle = clipColor(palette, placement);
        g.fillRect(x, top, cw, height);
        if (isPicture) {
          // The name rides above the filmstrip.
          const labelHeight = Math.min(18, height);
          const posterHeight = height - labelHeight;
          const posterTop = top + labelHeight;
          const clipTiles = thumbnails.tiles.get(placement.path);
          if (clipTiles && posterHeight > 0) {
            // A clip trimmed in the hand shows only the part of its filmstrip it keeps.
            g.save();
            g.beginPath();
            g.rect(x, posterTop, cw, posterHeight);
            g.clip();
            for (const sample of clipTiles) {
              const tile = bitmaps.forDisplay(sample.key, placement.path, sample.frame, sample.start, sample.end);
              if (!tile) continue;
              // A sliding clip carries its filmstrip with it.
              const shift = clip.shift ?? 0;
              // Align adjacent tile edges in bitmap space to avoid seams.
              const left = snapX(controller.frameToX(sample.start + shift));
              const divider = sample.end === placement.project[1] ? 1 : 0;
              const width = snapX(controller.frameToX(sample.end + shift) - divider) - left;
              if (width <= 0) continue;
              const scale = Math.max(width / tile.width, posterHeight / tile.height);
              const sourceWidth = width / scale;
              const sourceHeight = posterHeight / scale;
              g.drawImage(tile, (tile.width - sourceWidth) / 2, (tile.height - sourceHeight) / 2,
                sourceWidth, sourceHeight, left, posterTop, width, posterHeight);
            }
            g.restore();
          }
          text(placement.name, x + 6, top + labelHeight / 2, palette.clipText, cw - 12);
        } else {
          const peaks = media.waveforms?.[placement.path];
          if (peaks?.length && height > 18) {
            // The sound stays on its film frames under a trimmed edge and rides a sliding clip.
            const [first, end] = placement.project;
            const start = first + (clip.shift ?? 0);
            // The wave stands on the bottom of the clip and rises towards the name, as editors draw one.
            const nameHeight = 18;
            const floor = top + height - 1;
            const reach = Math.max(1, height - nameHeight - 2);
            g.fillStyle = palette.wave;
            // Include every bucket spanned by a column so a short transient survives zoom-out.
            for (let column = Math.ceil(x); column < x + cw; column += 2) {
              const at = (controller.frameAtExact(column) - start) / (end - first);
              const next = (controller.frameAtExact(column + 2) - start) / (end - first);
              if (next <= 0 || at >= 1) continue;
              const a = Math.max(0, Math.floor(at * peaks.length));
              const b = Math.min(peaks.length, Math.max(a + 1, Math.ceil(next * peaks.length)));
              let peak = 0;
              for (let i = a; i < b; ++i) peak = Math.max(peak, peaks[i]!);
              const tall = Math.max(1, waveLevel(peak) * reach);
              // Columns meet, so the wave reads as one filled shape.
              g.fillRect(column, floor - tall, 2, tall);
            }
          }
          text(placement.name, x + 6, top + Math.min(11, height / 2), palette.clipText, cw - 12);
        }
        g.restore();
        g.globalAlpha = 1;
        const radius = Math.min(4, cw / 2);
        if (clip.trimEdge) {
          const inward = clip.trimEdge === 'start' ? 1 : -1;
          const stroke = Math.min(4, cw, height);
          const inset = stroke / 2;
          const edge = clip.trimEdge === 'start' ? x + inset : x + cw - inset;
          const upper = top + inset;
          const lower = top + height - inset;
          const arm = Math.min(14, cw - stroke);
          const corner = Math.min(radius, arm, (lower - upper) / 2);
          g.strokeStyle = '#ffd400';
          g.lineWidth = stroke;
          g.beginPath();
          g.moveTo(edge + inward * arm, upper);
          g.arcTo(edge, upper, edge, lower, corner);
          g.arcTo(edge, lower, edge + inward * arm, lower, corner);
          g.lineTo(edge + inward * arm, lower);
          g.stroke();
        } else if (isSelected) {
          // A selected clip is outlined all round, as an editor marks it.
          g.strokeStyle = palette.selection;
          g.lineWidth = 2;
          g.beginPath();
          g.roundRect(x + 1, top + 1, Math.max(0, cw - 2), Math.max(0, height - 2), radius);
          g.stroke();
        } else if (clip.lifted) {
          // The clip in the hand stands out from the ones making room.
          g.strokeStyle = palette.accent;
          g.lineWidth = 1;
          g.beginPath();
          g.roundRect(x + 0.5, top + 0.5, cw - 1, height - 1, radius);
          g.stroke();
        }
      }
      if (row.range) {
        const x = controller.frameToX(row.range[0]),
          right = controller.frameToX(row.range[1]);
        g.fillStyle = selected ? palette.selection : palette.range;
        g.fillRect(x, mid - 3, right - x, 6);
      }
      for (const k of row.keys) {
        g.fillStyle = k.held || (selected && controller.selection?.frame === k.frame) ? palette.selection : palette.key;
        g.beginPath();
        g.moveTo(k.x, mid - 5);
        g.lineTo(k.x + 5, mid);
        g.lineTo(k.x, mid + 5);
        g.lineTo(k.x - 5, mid);
        g.closePath();
        g.fill();
      }
      g.restore();
    }
    for (const ghost of ghosts) {
      const row = l.rows.find(row => row.id === 'lane/' + ghost.track);
      // A track that has no clip yet has no row: video opens above the rows and sound below them.
      const below = l.rows.reduce((bottom, row) => Math.max(bottom, row.top + row.height), bodyTop);
      const inset = row ? Math.min(3, (row.height - 1) / 2) : 0;
      const top = row ? row.top + inset : ghost.track.startsWith('V') ? bodyTop + 1 : Math.min(below + 1, h - 15);
      const height = row ? row.height - 2 * inset : 14;
      const x = controller.frameToX(ghost.start);
      const width = Math.max(2, controller.frameToX(ghost.end) - x - 1);
      g.globalAlpha = 0.22;
      g.fillStyle = palette.accent;
      g.fillRect(x, top, width, height);
      g.globalAlpha = 1;
      g.strokeStyle = palette.accent;
      g.lineWidth = 1;
      g.strokeRect(x + 0.5, top + 0.5, width - 1, height - 1);
      const label = row ? ghost.label : ghost.track + (ghost.label ? ' · ' + ghost.label : '');
      if (label) text(label, x + 6, top + Math.min(11, height / 2), palette.clipText, width - 12);
    }
    g.restore();
    const paths = [...thumbnails.wanted.keys()];
    // The presentation benchmark starts after the visible samples settle.
    const readyText = String(paths.some((id) => bitmaps.get(id)) && paths.every((id) => bitmaps.get(id) !== undefined));
    if (canvas.dataset.thumbnailsReady !== readyText) canvas.dataset.thumbnailsReady = readyText;
    void sample();
  }

  function point({ clientX, clientY }: { clientX: number; clientY: number }) {
    const box = root.getBoundingClientRect();
    return { x: clientX - box.left, y: clientY - box.top };
  }
  let overEdge = false;
  let skimPosition: number | null = null;
  function skim([clientX, clientY]: [number, number], inverted: boolean) {
    if (drag) return;
    const { x, y } = point({ clientX, clientY });
    overEdge = controller.hitTest(x, y)?.kind === 'edge';
    showCursor();
    skimPosition = controller.frameAtExact(x);
    controller.skimAt(x, inverted);
    // Pointer movement inside a frame still moves the line without requesting a picture.
    controls.skim(controller.layout(), skimPosition);
  }
  function showCursor() {
    const cursor = controller.blockedMove ? 'not-allowed'
      : controller.trimming || controller.movingKey || (overEdge && !controller.moving) ? 'ew-resize'
      : controller.moving ? 'grabbing' : '';
    if (canvas.style.cursor !== cursor) canvas.style.cursor = cursor;
  }
  function clearSkim() {
    skimPosition = null;
    controller.clearSkim();
  }
  const inputWindow = plot.ownerDocument.defaultView ?? window;
  const setSkim = bindSkimPointer(inputWindow, plot, skimHold, {
    modifier: inputWindow.navigator.platform.startsWith('Mac') ? 'Meta' : 'Control',
    skim,
    clear: clearSkim,
    invertSnap: held => controller.setSkimSnapInverted(held),
  }, signal);
  function refreshPalette() {
    paletteStale = true;
    invalidate();
  }
  matchMedia('(prefers-color-scheme: dark)').addEventListener('change', refreshPalette, { signal });
  if (document.readyState !== 'complete') window.addEventListener('load', refreshPalette, { once: true, signal });
  function capture(target: HTMLElement, pointer: number, offset: number) {
    drag = { pointer, target, offset };
    target.setPointerCapture(pointer);
  }
  canvas.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || drag) return;
    const { x, y } = point(e);
    canvas.focus({ preventScroll: true });
    // Option or Alt asks for the other edit on a shot's edge.
    if (controller.pointerDown(x, y, e.altKey, playing)) capture(canvas, e.pointerId, 0);
  }, { signal });
  handle.addEventListener('pointerdown', (e) => {
    if (e.button !== 0 || drag) return;
    e.preventDefault();
    canvas.focus({ preventScroll: true });
    const { x } = point(e);
    // Preserve the grab offset from the playhead line that snaps to targets.
    const playheadX = controller.frameToX(controller.playheadPosition);
    controller.beginScrub(playheadX, playing);
    capture(handle, e.pointerId, playheadX - x);
  }, { signal });
  root.addEventListener('pointermove', (e) => {
    if (!drag || e.pointerId !== drag.pointer) return;
    const { x, y } = point(e);
    controller.pointerMove(x + drag.offset, y);
  }, { signal });
  root.addEventListener('pointerup', (e) => {
    if (!drag || e.pointerId !== drag.pointer) return;
    const { offset } = drag;
    const { x, y } = point(e);
    drag = null;
    controller.pointerUp(x + offset, y, e.timeStamp);
  }, { signal });
  function cancel(e: PointerEvent) {
    if (!drag || e.pointerId !== drag.pointer) return;
    drag = null;
    controller.pointerUp();
  }
  root.addEventListener('pointercancel', cancel, { signal });
  root.addEventListener('lostpointercapture', cancel, { signal });
  root.addEventListener('keydown', (e) => {
    if (markers.keyboard(e)) return;
    if (e.target instanceof HTMLButtonElement && (e.key === 'Enter' || e.key === ' ')) return;
    if (controller.keyboard(e.key, e.shiftKey, e.metaKey)) e.preventDefault();
  }, { signal });
  root.addEventListener('wheel', (e) => {
    e.preventDefault();
    const unit = e.deltaMode === 1 ? rowHeight : e.deltaMode === 2 ? root.clientHeight : 1;
    if (e.ctrlKey || e.metaKey)
      controller.zoomAt(
        Math.exp(Math.min(4, Math.max(-4, (e.deltaY * unit) / 160))),
        point(e).x,
      );
    else if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY))
      controller.pan((e.deltaX || e.deltaY) * unit);
    else controller.scrollRows(e.deltaY * (e.deltaMode === 1 ? controller.layout().heights.row : unit));
  }, { passive: false, signal });

  function update() {
    const next = controller.layout();
    const layoutChanged = next !== layout;
    if (layoutChanged) {
      controls.layout(next);
      markers.layout(next);
      layout = next;
    }
    if (layoutChanged || selection !== controller.selection) {
      controls.selection();
      selection = controller.selection;
      invalidate();
    }
    if (drawnTimeUnit !== controller.timeUnit) invalidate();
    controls.cursor(next);
    controls.skim(next, skimPosition);
    showCursor();
    const area = controller.marquee;
    if (area) {
      // The rectangle stays under the ruler and inside the plot.
      const b = root.getBoundingClientRect();
      const left = b.left + next.gutter, top = b.top + next.bodyTop;
      band.show([b.left + area[0], b.top + area[1]], [b.left + area[2], b.top + area[3]],
        new DOMRect(left, top, b.right - left, b.bottom - top));
    } else band.hide();
    // The controller publishes its state before dispatching a seek intent.
    if (!layoutChanged && !controller.dragging) queueMicrotask(sample);
  }
  const unsub = controller.subscribe(update);
  const resize = () => {
    const b = root.getBoundingClientRect();
    controller.resize(b.width, b.height);
    invalidate();
  };
  const observer = new ResizeObserver(resize);
  observer.observe(root);
  window.addEventListener('resize', resize, { signal });
  resize();
  /** `quiet` leaves out the marks that point out a change. The person who made it has seen it. */
  function setMedia(next: TimelineMedia, change?: TimelineChange, slide?: OwnSlide, quiet = false) {
    media = next;
    thumbnailLayout = undefined;
    if (slide?.moved.length) {
      bitmaps.move(slide.moved, thumbnailKey);
      // The engine reports a moved occurrence as new. Its isolated samples only changed address.
      const carried = new Set(slide.moved.map(({ to }) => to));
      if (change?.kind === 'known')
        change = { ...change, thumbnails: change.thumbnails.filter(({ path }) => !carried.has(path)) };
    }
    bitmaps.accept(change, (path, frame) => controller.containsSample(path, frame));
    controls.flashChanges(slide || quiet ? undefined : change);
    // Publish the first layout even if the window was mounted while occluded.
    cancelAnimationFrame(raf);
    draw();
  }
  setMedia(initial);
  return {
    /** Reread the timeline's CSS palette on the next animation frame. */
    refreshPalette,
    /** Present the current editable marker matching this owner file and ID. */
    openMarkerDetails: markers.openMarkerDetails,
    setMedia,
    /** Show where something dragged over the timeline would land. An empty list clears it. */
    setGhosts(next: TimelineGhost[]) {
      if (!ghosts.length && !next.length) return;
      ghosts = next;
      invalidate();
    },
    /** The pointer in the coordinates the controller lays the timeline out in. */
    point,
    /** Move the skim at client coordinates, including while hover is held. */
    setSkim,
    setRefreshing(value: boolean) {
      refreshing = value;
      if (!value) queueMicrotask(sample);
    },
    setPlaying(value: boolean) {
      playing = value;
      root.toggleAttribute('data-playing', value);
      if (!value) queueMicrotask(sample);
    },
    setSeeking(value: boolean) {
      seeking = value;
      if (!value) queueMicrotask(sample);
    },
    dispose() {
      active = false;
      observer.disconnect();
      abort.abort();
      unsub();
      controller.clearSkim();
      controller.setSkimSnapInverted(false);
      if (drag?.target.hasPointerCapture(drag.pointer))
        drag.target.releasePointerCapture(drag.pointer);
      const settling = controller.cancelDrag();
      cancelAnimationFrame(raf);
      bitmaps.clear();
      drag = null;
      band.dispose();
      root.remove();
      return settling;
    },
  };
}
