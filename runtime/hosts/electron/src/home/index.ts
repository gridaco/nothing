import { unwrapRenderFailure } from '@nothing/host-kit/viewer';
import { createIcons, Folder, FolderOpen, Plus } from 'lucide';
import { coverTicksPerSecond, type HomeBridge, type RecentProject, type CoverPicture } from './types.ts';

declare global { interface Window { nothingHome: HomeBridge } }

const bridge = window.nothingHome;
const create = document.querySelector<HTMLButtonElement>('[data-role=home-create]')!;
const open = document.querySelector<HTMLButtonElement>('[data-role=home-open]')!;
const recent = document.querySelector<HTMLUListElement>('[data-role=home-recent]')!;
const empty = document.querySelector<HTMLElement>('[data-role=home-empty]')!;
const error = document.querySelector<HTMLElement>('[data-role=home-error]')!;
let busy = false;

interface Card {
  id: string;
  canvas: HTMLCanvasElement;
  visible: boolean;
  ready?: Promise<number>;
  posterRequest?: Promise<void>;
  poster?: ImageData;
}

const cards = new Map<Element, Card>();
const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
const ticksPerMs = coverTicksPerSecond / 1000;
const visibility = new IntersectionObserver(entries => {
  for (const entry of entries) {
    const card = cards.get(entry.target);
    if (card) card.visible = entry.isIntersecting;
  }
  void loadPosters();
});
let loadingPosters = false;
let hover: { card: Card; animation: number } | undefined;

function openPreview(card: Card) {
  card.ready ??= bridge.openPreview(card.id).then(value => unwrapRenderFailure<number>(value));
  return card.ready;
}

function coverNotice(card: Card, message: string, state: 'failed' | 'recovered') {
  card.canvas.parentElement!.dataset.coverState = state;
  card.canvas.parentElement!.title = message;
}

function pixels(picture: CoverPicture) {
  return new ImageData(new Uint8ClampedArray(picture.rgba.buffer, picture.rgba.byteOffset, picture.rgba.length),
    picture.width, picture.height);
}

function draw(card: Card, image: ImageData | undefined, tick: number) {
  const canvas = card.canvas;
  const context = canvas.getContext('2d');
  if (!context) return;
  if (!image) {
    canvas.hidden = true;
    delete canvas.dataset.tick;
    return;
  }
  if (canvas.width !== image.width) canvas.width = image.width;
  if (canvas.height !== image.height) canvas.height = image.height;
  context.putImageData(image, 0, 0);
  canvas.hidden = false;
  canvas.dataset.tick = String(tick);
}

function loadPoster(card: Card) {
  card.posterRequest ??= (async () => {
    const ready = openPreview(card);
    try {
      if (!await ready || card.ready !== ready) return;
      const picture = unwrapRenderFailure<CoverPicture | null>(await bridge.previewFrame(card.id, 0));
      if (!picture || card.ready !== ready) return;
      if (picture.diagnostics?.length) coverNotice(card, picture.diagnostics[0].message, 'recovered');
      card.poster = pixels(picture);
      if (hover?.card !== card || card.canvas.hidden) draw(card, card.poster, 0);
    } catch (cause) {
      if (card.ready === ready) coverNotice(card, errorMessage(cause), 'failed');
    }
  })();
  return card.posterRequest;
}

async function loadPosters() {
  if (loadingPosters || busy) return;
  loadingPosters = true;
  try {
    let card: Card | undefined;
    while (!busy && !hover && (card = [...cards.values()].find(candidate => candidate.visible && !candidate.posterRequest))) {
      await loadPoster(card);
    }
  } finally {
    loadingPosters = false;
  }
}

function stopHover() {
  if (!hover) return;
  const { card, animation } = hover;
  hover = undefined;
  cancelAnimationFrame(animation);
  draw(card, card.poster, 0);
  void bridge.cancelPreview(card.id).catch(() => {});
  queueMicrotask(() => void loadPosters());
}

async function startHover(card: Card) {
  if (busy || reducedMotion.matches || hover?.card === card) return;
  stopHover();
  const current = { card, animation: 0 };
  hover = current;
  const poster = loadPoster(card);
  const frames = await openPreview(card).catch(() => 0);
  await poster;
  if (hover !== current) return;
  if (frames <= 1) {
    stopHover();
    return;
  }

  const start = performance.now();
  let lastTick = 0;
  async function next(now: number) {
    if (hover !== current) return;
    const tick = Math.floor((now - start) * ticksPerMs);
    if (tick > lastTick) {
      lastTick = tick;
      try {
        const picture = unwrapRenderFailure<CoverPicture | null>(await bridge.previewFrame(card.id, tick));
        if (picture && hover === current) {
          if (picture.diagnostics?.length) coverNotice(card, picture.diagnostics[0].message, 'recovered');
          draw(card, pixels(picture), tick);
        }
      } catch (cause) {
        if (hover === current) {
          coverNotice(card, errorMessage(cause), 'failed');
          stopHover();
        }
        return;
      }
    }
    if (hover === current) current.animation = requestAnimationFrame(next);
  }
  current.animation = requestAnimationFrame(next);
}

function setError(message: string) {
  error.textContent = message;
  error.hidden = !message;
}

function errorMessage(cause: unknown) {
  const message = cause instanceof Error ? cause.message : String(cause);
  return message.replace(/^Error invoking remote method '[^']+': (?:Error: )?/, '');
}

function setBusy(value: boolean) {
  busy = value;
  create.disabled = open.disabled = value;
  for (const button of recent.querySelectorAll('button')) button.disabled = value;
}

async function perform(action: () => Promise<void>) {
  if (busy) return;
  const focused = document.activeElement;
  setBusy(true);
  stopHover();
  // Opening a project releases the Home cover worker. Keep any drawn posters.
  for (const card of cards.values()) {
    card.ready = undefined;
    if (!card.poster) card.posterRequest = undefined;
  }
  setError('');
  try {
    await action();
  } catch (cause) {
    setError(errorMessage(cause));
  } finally {
    setBusy(false);
    if (focused instanceof HTMLElement && document.activeElement === document.body) focused.focus();
    void loadPosters();
  }
}

function projectRow(project: RecentProject) {
  const item = document.createElement('li');
  const button = document.createElement('button');
  button.type = 'button';
  button.className = 'home-project';
  button.dataset.role = 'home-recent-project';
  button.dataset.path = project.path;
  button.title = project.path;
  button.disabled = busy;

  const thumbnail = document.createElement('span');
  thumbnail.className = 'home-thumbnail';
  thumbnail.setAttribute('aria-hidden', 'true');
  const icon = document.createElement('i');
  icon.dataset.lucide = 'folder';
  const canvas = document.createElement('canvas');
  canvas.dataset.role = 'home-preview';
  canvas.hidden = true;
  thumbnail.append(icon, canvas);
  const label = document.createElement('span');
  const name = document.createElement('span');
  name.className = 'home-project-name';
  name.textContent = project.name;
  const path = document.createElement('span');
  path.className = 'home-project-path';
  path.textContent = project.path;
  label.append(name, path);
  button.append(thumbnail, label);
  item.append(button);
  button.onclick = () => void perform(() => bridge.openRecent(project.id));
  const card: Card = { id: project.id, canvas, visible: false };
  cards.set(button, card);
  visibility.observe(button);
  button.onpointerenter = event => {
    if (event.pointerType === 'mouse' || event.pointerType === 'pen') void startHover(card);
  };
  button.onpointerleave = () => {
    if (hover?.card === card) stopHover();
  };
  return item;
}

async function loadRecentProjects() {
  try {
    const projects = await bridge.recent();
    empty.hidden = projects.length > 0;
    recent.hidden = projects.length === 0;
    recent.replaceChildren(...projects.map(projectRow));
    createIcons({ icons: { Folder }, attrs: { 'aria-hidden': 'true' } });
    empty.textContent = 'No recent projects';
  } catch (cause) {
    empty.hidden = true;
    setError(errorMessage(cause));
  }
}

createIcons({ icons: { FolderOpen, Plus }, attrs: { 'aria-hidden': 'true' } });
create.onclick = () => void perform(bridge.create);
open.onclick = () => void perform(bridge.open);
window.addEventListener('blur', stopHover);
reducedMotion.addEventListener('change', stopHover);
void loadRecentProjects();
