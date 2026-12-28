// The list of what a film can place, shown as a browser of pictures. An entry
// can be selected, skimmed by moving over it, or dragged onto the timeline
// or the picture, where the viewer says what letting go means.
import type { MediaItem, MediaKind, MediaPicture } from '../client/types.ts';
import { formatElapsedTime } from '../timeline/time.ts';
import { imageData } from './preview.ts';

/** What the pane needs of a viewer. `mountViewer` returns one as `media`. */
export interface MediaSource {
  fps: [number, number];
  list(): Promise<MediaItem[]>;
  /** The list may have changed: something was brought in, or the film was reloaded. */
  onChange(listener: () => void): () => void;
  /** Draw where the entry would land with the pointer here. False where it cannot go. */
  dragOver(item: MediaItem, pointer: { clientX: number; clientY: number }, alternate: boolean): boolean;
  drop(item: MediaItem, pointer: { clientX: number; clientY: number }, alternate: boolean): Promise<void>;
  dragEnd(): void;
  /** A picture of an entry at one of its frames, at most `width` pixels wide. Null where it has none. */
  picture?(item: MediaItem, frame: number, width: number): Promise<MediaPicture | null>;
  /** How wide a skimmed picture is asked for, so it can fill the viewer. */
  pictureWidth?: number;
  /** Show a skimmed entry in the viewer, or the film again with nulls. */
  show?(item: MediaItem | null, picture: MediaPicture | null): void;
}

const groups: [MediaKind, string][] = [
  ['composition', 'Compositions'], ['artwork', 'Artwork'], ['movie', 'Movies'], ['image', 'Images'], ['sound', 'Sounds'],
];
/** Pointer travel that turns a press on an entry into a drag. */
const dragThreshold = 4;
/** The width a poster is drawn at, in device pixels. */
const posterWidth = 320;

function detail(item: MediaItem) {
  const parts: string[] = [];
  if (item.size) parts.push(item.size[0] + '×' + item.size[1]);
  if (item.sound) parts.push('sound');
  return parts.join(' · ');
}

function displayName(item: MediaItem) {
  if (item.kind === 'composition') return item.name;
  const filename = item.source.split('/').at(-1) ?? '';
  const dot = filename.lastIndexOf('.');
  const extension = dot > 0 ? filename.slice(dot) : '';
  return extension && item.name.length > extension.length && item.name.toLowerCase().endsWith(extension.toLowerCase())
    ? item.name.slice(0, -extension.length) : item.name;
}

function draw(canvas: HTMLCanvasElement, picture: MediaPicture) {
  const context = canvas.getContext('2d');
  if (!context) return;
  if (canvas.width !== picture.width) canvas.width = picture.width;
  if (canvas.height !== picture.height) canvas.height = picture.height;
  context.putImageData(imageData(picture), 0, 0);
  canvas.dataset.frame = String(picture.frame);
}

interface Tile {
  item: MediaItem;
  row: HTMLElement;
  canvas: HTMLCanvasElement;
}

/** A request for a picture: a poster, or the frame under the pointer. */
interface Job {
  tile: Tile;
  frame: number;
  width: number;
  skim: boolean;
  /** How many times a poster was asked for and not drawn. */
  tries?: number;
}
/** A poster that fails is asked for again this many times, after an edit has settled. */
const posterTries = 3;

export function mountMediaPane(mount: HTMLElement, media: MediaSource, onError: (error: unknown) => void) {
  const root = document.createElement('div');
  root.className = 'nothing-media';
  const header = document.createElement('div');
  header.className = 'nothing-media-header';
  const heading = document.createElement('span');
  heading.className = 'nothing-media-title';
  heading.textContent = 'Media';
  const count = document.createElement('span');
  count.className = 'nothing-media-count';
  header.append(heading, count);
  const list = document.createElement('div');
  list.className = 'nothing-media-list';
  list.setAttribute('role', 'listbox');
  list.setAttribute('aria-label', 'Media');
  root.append(header, list);
  mount.append(root);
  const abort = new AbortController();
  const { signal } = abort;
  let disposed = false;
  let asked = 0;
  let drag: { item: MediaItem; pointer: number; from: [number, number]; row: HTMLElement;
    chip?: HTMLElement; over: boolean } | undefined;

  // Pictures come one at a time. The frame under the pointer goes before any
  // poster, and only the latest one is worth drawing.
  const posters = new Map<string, MediaPicture | null>();
  let tiles: Tile[] = [];
  let queue: Job[] = [];
  let skimJob: Job | undefined;
  let skimming: Tile | undefined;
  let skimmedFrame: number | undefined;
  let selected: string | undefined;
  let busy = false;
  let idle = false;
  // A poster waits for an entry in view and for a quiet moment, so it never
  // holds up an edit the person is making. The frame being skimmed does not wait.
  const inView = new Set<HTMLElement>();
  const watcher = new IntersectionObserver(seen => {
    for (const entry of seen) {
      if (entry.isIntersecting) inView.add(entry.target as HTMLElement);
      else inView.delete(entry.target as HTMLElement);
    }
    void pump();
  }, { root: list, rootMargin: '200px 0px' });
  function nextJob() {
    if (skimJob) {
      const job = skimJob;
      skimJob = undefined;
      return job;
    }
    if (!idle) {
      requestIdleCallback(() => { idle = true; void pump(); }, { timeout: 500 });
      return undefined;
    }
    const at = queue.findIndex(job => inView.has(job.tile.row));
    if (at < 0) return undefined;
    idle = false;
    return queue.splice(at, 1)[0];
  }
  async function pump() {
    if (busy || disposed || !media.picture) return;
    const job = nextJob();
    if (!job) return;
    busy = true;
    try {
      const picture = await media.picture(job.tile.item, job.frame, job.width);
      if (disposed) return;
      if (!job.skim) {
        posters.set(job.tile.item.source, picture);
        // A poster that arrives while the entry is skimmed waits under the frame shown.
        if (picture && skimming !== job.tile) draw(job.tile.canvas, picture);
        job.tile.row.dataset.picture = picture ? 'shown' : 'none';
        if (picture) job.tile.row.dataset.frames = String(picture.frames);
      } else if (skimming === job.tile && picture) {
        draw(job.tile.canvas, picture);
        skimmedFrame = picture.frame;
        media.show?.(job.tile.item, picture);
      }
    } catch (error) {
      // An edit can land while a poster is drawn, and the poster is asked for
      // again. An entry the engine still cannot draw keeps its blank tile.
      if (job.skim) {
        if (!/stale revision/.test(String(error))) onError(error);
      } else if ((job.tries ?? 0) + 1 < posterTries) {
        queue.push({ ...job, tries: (job.tries ?? 0) + 1 });
      } else job.tile.row.dataset.picture = 'none';
    } finally {
      busy = false;
      void pump();
    }
  }
  function poster(tile: Tile) {
    const known = posters.get(tile.item.source);
    if (known) {
      draw(tile.canvas, known);
      tile.row.dataset.picture = 'shown';
      tile.row.dataset.frames = String(known.frames);
    } else if (known === undefined && tile.item.kind !== 'sound' && media.picture) {
      queue.push({ tile, frame: 0, width: posterWidth, skim: false });
    }
  }
  function stopSkim() {
    const tile = skimming;
    if (!tile) return;
    skimming = undefined;
    skimmedFrame = undefined;
    skimJob = undefined;
    delete tile.row.dataset.skimming;
    const known = posters.get(tile.item.source);
    if (known) draw(tile.canvas, known);
    media.show?.(null, null);
  }
  function skim(tile: Tile, event: PointerEvent) {
    const frames = Number(tile.row.dataset.frames);
    if (!media.picture || !(frames > 1)) return;
    if (skimming && skimming !== tile) stopSkim();
    const area = tile.canvas.parentElement!.getBoundingClientRect();
    const fraction = Math.min(1, Math.max(0, (event.clientX - area.left) / area.width));
    // The line follows the pointer at once. The picture follows when the engine has drawn it.
    tile.row.style.setProperty('--nothing-media-skim', fraction * 100 + '%');
    tile.row.dataset.skimming = '';
    skimming = tile;
    const frame = Math.min(frames - 1, Math.floor(fraction * frames));
    skimJob = { tile, frame, width: media.pictureWidth ?? posterWidth, skim: true };
    void pump();
  }

  function selectedTile() {
    return tiles.find(tile => tile.item.source === selected);
  }
  function markSelection() {
    const chosen = selectedTile();
    for (const tile of tiles) {
      tile.row.tabIndex = tile === (chosen ?? tiles[0]) ? 0 : -1;
      tile.row.setAttribute('aria-selected', String(tile === chosen));
    }
  }
  function select(tile: Tile) {
    selected = tile.item.source;
    markSelection();
    tile.row.focus({ preventScroll: true });
  }

  let listed = '';
  let waiting: MediaItem[] | undefined;
  function render(items: MediaItem[]) {
    // An entry in the hand keeps its tile. The list catches up when it is let go.
    if (drag) {
      waiting = items;
      return;
    }
    const next = JSON.stringify(items);
    if (next === listed) return;
    listed = next;
    const focused = tiles.find(tile => tile.row === document.activeElement)?.item.source;
    stopSkim();
    queue = [];
    tiles = [];
    watcher.disconnect();
    inView.clear();
    list.replaceChildren();
    count.textContent = String(items.length);
    for (const [kind, title] of groups) {
      const of = items.filter(item => item.kind === kind);
      if (!of.length) continue;
      const group = document.createElement('div');
      group.className = 'nothing-media-group';
      group.setAttribute('aria-hidden', 'true');
      const name = document.createElement('span');
      name.textContent = title;
      const size = document.createElement('span');
      size.className = 'nothing-media-count';
      size.textContent = String(of.length);
      group.append(name, size);
      const grid = document.createElement('div');
      grid.className = 'nothing-media-grid';
      list.append(group, grid);
      for (const item of of) grid.append(entry(item));
    }
    if (!selectedTile()) selected = undefined;
    markSelection();
    if (focused) tiles.find(tile => tile.item.source === focused)?.row.focus({ preventScroll: true });
    if (!items.length) {
      const empty = document.createElement('div');
      empty.className = 'nothing-media-empty';
      empty.textContent = 'Drop files here or on the film to bring them in.';
      list.append(empty);
    }
    root.dataset.items = String(items.length);
    void pump();
  }
  function entry(item: MediaItem) {
    const row = document.createElement('div');
    row.className = 'nothing-media-item';
    row.setAttribute('role', 'option');
    row.dataset.kind = item.kind;
    row.dataset.source = item.source;
    row.title = item.source;
    const label = displayName(item);
    if (item.kind === 'composition' || /\.nothing$/i.test(item.source)) {
      row.setAttribute('data-composite', '');
      row.setAttribute('aria-label', `${label}, composition`);
    }
    const frame = document.createElement('div');
    frame.className = 'nothing-media-poster';
    const canvas = document.createElement('canvas');
    canvas.className = 'nothing-media-picture';
    canvas.width = canvas.height = 1;
    const line = document.createElement('i');
    line.className = 'nothing-media-skimmer';
    frame.append(canvas, line);
    if (item.frames !== undefined) {
      const length = document.createElement('span');
      length.className = 'nothing-media-length';
      length.textContent = formatElapsedTime(item.frames, media.fps);
      frame.append(length);
    }
    const name = document.createElement('span');
    name.className = 'nothing-media-name';
    name.textContent = label;
    const facts = document.createElement('span');
    facts.className = 'nothing-media-detail';
    facts.textContent = detail(item);
    row.append(frame, name, facts);
    const tile = { item, row, canvas };
    tiles.push(tile);
    watcher.observe(row);
    poster(tile);
    row.addEventListener('pointerdown', event => {
      if (event.button !== 0 || drag) return;
      event.preventDefault();
      stopSkim();
      drag = { item, pointer: event.pointerId, from: [event.clientX, event.clientY], row, over: false };
      row.setPointerCapture(event.pointerId);
    }, { signal });
    row.addEventListener('pointermove', event => {
      if (!drag && event.buttons === 0) skim(tile, event);
    }, { signal });
    row.addEventListener('pointerleave', () => { if (skimming === tile) stopSkim(); }, { signal });
    return row;
  }

  async function refresh() {
    const turn = ++asked;
    try {
      const items = await media.list();
      if (!disposed && turn === asked) render(items);
    } catch (error) {
      if (!disposed) onError(error);
    }
  }

  function end(commit: boolean, event?: PointerEvent) {
    const held = drag;
    if (!held) return;
    drag = undefined;
    if (held.row.hasPointerCapture(held.pointer)) held.row.releasePointerCapture(held.pointer);
    held.chip?.remove();
    delete root.dataset.dragging;
    if (waiting) {
      const items = waiting;
      waiting = undefined;
      render(items);
    }
    if (!held.chip) {
      const tile = commit && tiles.find(tile => tile.item.source === held.item.source);
      if (tile) select(tile);
      return;
    }
    const dropped = commit && event && held.over ? media.drop(held.item, event, event.altKey) : undefined;
    media.dragEnd();
    dropped?.catch(onError);
  }
  root.addEventListener('pointermove', event => {
    if (drag?.pointer !== event.pointerId) return;
    if (!drag.chip) {
      if (Math.hypot(event.clientX - drag.from[0], event.clientY - drag.from[1]) < dragThreshold) return;
      // The name goes with the pointer. Where it would land is drawn by what it is over.
      const chip = document.createElement('div');
      chip.className = 'nothing-media-chip';
      chip.textContent = displayName(drag.item);
      document.body.append(chip);
      drag.chip = chip;
      root.dataset.dragging = drag.item.source;
    }
    drag.chip.style.left = event.clientX + 12 + 'px';
    drag.chip.style.top = event.clientY + 12 + 'px';
    drag.over = media.dragOver(drag.item, event, event.altKey);
    drag.chip.dataset.over = String(drag.over);
  }, { signal });
  root.addEventListener('pointerup', event => {
    if (drag?.pointer === event.pointerId) end(true, event);
  }, { signal });
  const lost = (event: PointerEvent) => {
    if (drag?.pointer === event.pointerId) end(false);
  };
  root.addEventListener('pointercancel', lost, { signal });
  root.addEventListener('lostpointercapture', lost, { signal });
  list.addEventListener('keydown', event => {
    const index = tiles.findIndex(tile => tile.row === event.target);
    if (index < 0) return;
    // A focused media item must not send a removal key to the film selection.
    if (event.key === 'Delete' || event.key === 'Backspace') {
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    if (drag || event.isComposing || event.metaKey || event.ctrlKey || event.altKey) return;
    const next = event.key === 'Home' ? 0 : event.key === 'End' ? tiles.length - 1
      : event.key === 'ArrowLeft' || event.key === 'ArrowUp' ? Math.max(0, index - 1)
      : event.key === 'ArrowRight' || event.key === 'ArrowDown' ? Math.min(tiles.length - 1, index + 1)
      : event.key === 'Enter' ? index : undefined;
    if (next === undefined) return;
    event.preventDefault();
    const tile = tiles[next];
    select(tile);
    tile.row.scrollIntoView({ block: 'nearest' });
  }, { signal });
  window.addEventListener('keydown', event => {
    if (event.key !== 'Escape' || !drag?.chip) return;
    event.preventDefault();
    event.stopPropagation();
    end(false);
  }, { capture: true, signal });
  // Files an agent or the Finder put in the folder show up when the window is used again.
  window.addEventListener('focus', () => void refresh(), { signal });
  const unsubscribe = media.onChange(() => {
    // A save or a reload can change what an entry shows, so its poster is drawn again.
    posters.clear();
    queue = [];
    for (const tile of tiles) poster(tile);
    void pump();
    void refresh();
  });
  void refresh();
  return {
    refresh,
    /** Read the tile at the pointer and the source frame actually shown there. */
    itemAt(client: [number, number]) {
      if (drag) return;
      const row = document.elementFromPoint(...client)?.closest('.nothing-media-item');
      const tile = tiles.find(tile => tile.row === row);
      if (tile) return {
        item: tile.item,
        sourceFrame: tile === skimming ? skimmedFrame : undefined,
      };
    },
    dispose() {
      disposed = true;
      end(false);
      stopSkim();
      watcher.disconnect();
      abort.abort();
      unsubscribe();
      root.remove();
    },
  };
}
