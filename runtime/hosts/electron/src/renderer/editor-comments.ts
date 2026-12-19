import { mountCanvasToolSwitch } from './canvas-tool-switch.tsx';
import type { MediaItem } from '@nothing/host-kit/types';
import { editorCommentLabel, maxEditorCommentLength, type AssistantLauncher, type EditorComment } from '../assistant/types.ts';
import { mountCommentOverlay } from './editor-comment-overlay.ts';

type Point = [number, number];
type Capture = Omit<EditorComment, 'text'>;
type Surface = 'preview' | 'timeline' | 'media';
type MediaTarget = { item: MediaItem; sourceFrame?: number };

interface CommentOptions<Anchor> {
  preview: HTMLElement;
  picture: HTMLCanvasElement;
  timeline: HTMLElement;
  media: HTMLElement;
  assistant: AssistantLauncher;
  previewStart(): Anchor | undefined;
  previewContext(from: Point, to?: Point, anchor?: Anchor): Promise<Capture | undefined>;
  timelineContext(at: Point): Capture | undefined;
  mediaContext(at: Point): MediaTarget | undefined;
  captureMedia(item: MediaItem, sourceFrame?: number): Capture | undefined;
  isCurrent(capture: Capture): boolean;
  preparePreview(): void;
  editingText(): boolean;
  typesText(target: EventTarget | null): boolean;
  notice(text: string): void;
}

const screenPoint = (event: MouseEvent): Point => [event.clientX, event.clientY];
const containsPoint = (box: DOMRect, [x, y]: Point) => x >= box.left && x < box.right && y >= box.top && y < box.bottom;

export function mountEditorComments<Anchor extends { bounds: DOMRect }>(options: CommentOptions<Anchor>) {
  const { preview, timeline, media, assistant } = options;
  const get = <T extends HTMLElement>(role: string) => document.querySelector<T>(`[data-role=${role}]`)!;
  const toolbar = get('canvas-tools');
  const action = get<HTMLButtonElement>('editor-comment-action');
  const menu = action.parentElement!;
  const abort = new AbortController();
  const { signal } = abort;
  const overlay = mountCommentOverlay(preview, options.picture, signal);
  const { composer } = overlay;
  const form = composer.querySelector('form')!;
  const input = get<HTMLTextAreaElement>('editor-comment-input');
  const send = get<HTMLButtonElement>('editor-comment-send');
  const open = get<HTMLButtonElement>('editor-comment-open');
  const label = get('editor-comment-context');
  const status = get('editor-comment-status');
  input.maxLength = maxEditorCommentLength;

  let menuAction: (() => void) | undefined;
  let draft: Capture | undefined;
  let returnFocus: HTMLElement | undefined;
  let sending = false;
  let hasChat: boolean | undefined;
  let chatCheck = 0;
  let lookup = 0;
  let capturing = false;
  let tool = false;
  let gesture: { pointer: number; pane: HTMLElement; from: Point } &
    ({ surface: 'preview'; anchor: Anchor } | { surface: 'timeline' | 'media'; capture: Capture }) | undefined;
  const panes = { preview, timeline, media };

  function placeMenu([x, y]: Point) {
    const gap = 6;
    const { offsetWidth: width, offsetHeight: height } = menu;
    const left = Math.max(gap, Math.min(x, window.innerWidth - width - gap));
    const top = y + height + gap * 2 <= window.innerHeight ? y + gap : y - gap - height;
    menu.style.left = `${left}px`;
    menu.style.top = `${Math.max(gap, Math.min(top, window.innerHeight - height - gap))}px`;
  }

  function activeSurface(target: EventTarget | null): Surface | undefined {
    if (!(target instanceof Node)) return;
    if (preview.contains(target)) return 'preview';
    if (timeline.contains(target)) return 'timeline';
    if (media.contains(target)) return 'media';
  }

  function captureItem(surface: 'timeline' | 'media', at: Point) {
    if (surface === 'timeline') return options.timelineContext(at);
    const item = options.mediaContext(at);
    return item && options.captureMedia(item.item, item.sourceFrame);
  }

  function rememberFocus() {
    if (document.activeElement instanceof HTMLElement && !composer.contains(document.activeElement))
      returnFocus = document.activeElement;
  }

  function hideMenu(restore = false) {
    if (!menu.matches(':popover-open')) return;
    menu.hidePopover();
    menuAction = undefined;
    if (restore) returnFocus?.focus({ preventScroll: true });
  }

  function showStatus(message = '') {
    status.textContent = message;
    status.hidden = !message;
  }

  function updateActions() {
    open.hidden = hasChat !== false;
    open.disabled = sending;
    send.disabled = sending || hasChat !== true || !input.value.trim();
    input.readOnly = sending;
  }

  async function checkChat() {
    const check = ++chatCheck;
    try {
      const available = await assistant.hasChat();
      if (check !== chatCheck || signal.aborted) return;
      hasChat = available;
      updateActions();
    } catch (error) {
      if (check === chatCheck && !signal.aborted) showStatus(messageOf(error));
    }
  }

  function closeComposer() {
    if (sending) return;
    ++lookup;
    capturing = false;
    ++chatCheck;
    overlay.clear();
    draft = undefined;
    input.value = '';
    showStatus();
    returnFocus?.focus({ preventScroll: true });
  }

  async function compose(at: Point, capture: Capture | Promise<Capture | undefined>) {
    const request = ++lookup;
    capturing = true;
    try {
      const next = await capture;
      if (request !== lookup || signal.aborted) return;
      if (!next || !options.isCurrent(next)) {
        overlay.restore();
        options.notice('The editor could not capture that target. Choose it again.');
        return;
      }
      draft = next;
      label.textContent = editorCommentLabel(next.context);
      input.title = label.textContent;
      hasChat = undefined;
      updateActions();
      showStatus();
      overlay.show(at, next.context);
      input.focus({ preventScroll: true });
      await checkChat();
    } catch (error) {
      if (request === lookup && !signal.aborted) {
        overlay.restore();
        options.notice(messageOf(error));
      }
    } finally {
      if (request === lookup) capturing = false;
    }
  }

  function releaseGesture(keepOutline = false) {
    const held = gesture;
    gesture = undefined;
    if (held?.pane.hasPointerCapture(held.pointer)) held.pane.releasePointerCapture(held.pointer);
    if (held && !keepOutline) overlay.restore();
  }

  function setTool(enabled: boolean) {
    releaseGesture();
    tool = enabled;
    toolSwitch.show(enabled);
    for (const pane of Object.values(panes)) pane.toggleAttribute('data-comment-tool', enabled);
  }

  const toolSwitch = mountCanvasToolSwitch(get('canvas-tool-switch'), setTool);
  toolbar.hidden = false;

  document.addEventListener('contextmenu', event => {
    if (event.defaultPrevented || sending || options.editingText() || options.typesText(event.target)) return;
    const surface = activeSurface(event.target);
    const at = screenPoint(event);
    let use: (() => Capture | Promise<Capture | undefined>) | undefined;
    if (surface === 'preview') {
      options.preparePreview();
      const anchor = options.previewStart();
      // A recent selection may still be settling when the menu opens. The menu can
      // already show its action while the accepted picture becomes ready to capture.
      if (containsPoint(anchor?.bounds ?? options.picture.getBoundingClientRect(), at)) {
        use = () => options.previewContext(at, undefined, anchor);
      }
    } else if (surface) {
      const capture = captureItem(surface, at);
      if (capture) use = () => capture;
    }
    if (!use) return;
    event.preventDefault();
    releaseGesture();
    ++lookup;
    capturing = false;
    overlay.restore();
    rememberFocus();
    menuAction = () => { void compose(at, use()); };
    menu.showPopover();
    placeMenu(at);
    action.focus({ preventScroll: true });
  }, { signal });

  action.addEventListener('click', () => {
    const choose = menuAction;
    hideMenu();
    choose?.();
  }, { signal });

  document.addEventListener('pointerdown', event => {
    const target = event.target;
    if (target instanceof Node) {
      if (!menu.contains(target)) hideMenu();
      if (!composer.contains(target) && !composer.hidden && !input.value.trim()) closeComposer();
    }
    if (!tool || sending || event.button !== 0 || options.editingText() || options.typesText(event.target)) return;
    const surface = activeSurface(event.target);
    if (!surface) return;
    const from = screenPoint(event), pane = panes[surface], pointer = event.pointerId;
    if (surface === 'preview') {
      event.preventDefault();
      event.stopImmediatePropagation();
      if (gesture) return;
      options.preparePreview();
      const anchor = options.previewStart();
      if (anchor === undefined) {
        options.notice('Wait for the preview to settle, then choose a point or region again.');
        return;
      }
      gesture = { surface, pane, pointer, from, anchor };
    } else {
      if (gesture) return;
      const capture = captureItem(surface, from);
      if (!capture) return;
      event.preventDefault();
      event.stopImmediatePropagation();
      gesture = { surface, pane, pointer, from, capture };
    }
    rememberFocus();
    pane.setPointerCapture(pointer);
  }, { capture: true, signal });

  window.addEventListener('keydown', event => {
    if (event.isComposing) return;
    if (event.key === 'Escape') {
      const menuVisible = menu.matches(':popover-open');
      if (!tool && !menuVisible && !draft && !capturing) return;
      if (tool) setTool(false);
      if (menuVisible) hideMenu(true);
      else if (draft) closeComposer();
      else if (capturing) {
        ++lookup;
        capturing = false;
        overlay.clear();
      }
      event.preventDefault();
      event.stopPropagation();
      return;
    }
    const toggle = event.code === 'KeyC';
    const exit = event.code === 'KeyV' && tool;
    if ((!toggle && !exit) || event.repeat || event.metaKey || event.ctrlKey || event.altKey || event.shiftKey ||
        sending || options.editingText() || options.typesText(event.target)) return;
    event.preventDefault();
    event.stopPropagation();
    hideMenu(true);
    setTool(toggle && !tool);
  }, { capture: true, signal });

  const dragged = (from: Point, to: Point) => Math.hypot(to[0] - from[0], to[1] - from[1]) >= 4;
  document.addEventListener('pointermove', event => {
    if (gesture?.pointer !== event.pointerId) return;
    event.stopImmediatePropagation();
    if (gesture.surface !== 'preview') return;
    const { from, anchor } = gesture;
    const to = screenPoint(event);
    if (dragged(from, to)) overlay.drawRegion(from, to, anchor.bounds);
    else overlay.restore();
  }, { capture: true, signal });

  document.addEventListener('pointerup', event => {
    if (gesture?.pointer !== event.pointerId) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    const held = gesture;
    const to = screenPoint(event);
    const moved = dragged(held.from, to);
    const region = held.surface === 'preview' && moved;
    if (region) overlay.drawRegion(held.from, to, held.anchor.bounds);
    releaseGesture(region);
    if (held.surface === 'preview') {
      void compose(to, options.previewContext(held.from, moved ? to : undefined, held.anchor));
    } else if (!moved) void compose(to, held.capture);
  }, { capture: true, signal });

  for (const type of ['pointercancel', 'lostpointercapture'] as const) {
    document.addEventListener(type, event => {
      if (gesture?.pointer === event.pointerId) releaseGesture();
    }, { capture: true, signal });
  }
  preview.addEventListener('wheel', event => {
    if (!gesture) return;
    event.preventDefault();
    event.stopImmediatePropagation();
  }, { capture: true, passive: false, signal });
  window.addEventListener('blur', () => { releaseGesture(); hideMenu(); }, { signal });
  window.addEventListener('focus', () => {
    if (!composer.hidden) void checkChat();
  }, { signal });
  window.addEventListener('resize', () => {
    releaseGesture();
    hideMenu();
  }, { signal });

  input.addEventListener('input', updateActions, { signal });
  input.addEventListener('keydown', event => {
    if (event.key !== 'Enter' || event.shiftKey || event.isComposing || event.keyCode === 229) return;
    event.preventDefault();
    if (!event.repeat && !send.disabled) form.requestSubmit(send);
  }, { signal });
  open.addEventListener('click', async () => {
    try {
      await assistant.open();
      await checkChat();
    } catch (error) {
      showStatus(messageOf(error));
    }
  }, { signal });
  form.addEventListener('submit', async event => {
    event.preventDefault();
    if (!draft || send.disabled) return;
    if (!options.isCurrent(draft)) {
      showStatus('The project changed. Choose the target again to update this comment.');
      return;
    }
    sending = true;
    updateActions();
    showStatus();
    try {
      await assistant.sendComment({ ...draft, text: input.value.trim() });
      sending = false;
      closeComposer();
    } catch (error) {
      sending = false;
      showStatus(messageOf(error));
      updateActions();
      await checkChat();
    }
  }, { signal });

  return () => {
    abort.abort();
    releaseGesture();
    for (const pane of Object.values(panes)) pane.removeAttribute('data-comment-tool');
    toolSwitch.dispose();
    toolbar.hidden = true;
  };
}

function messageOf(error: unknown) {
  const message = error instanceof Error ? error.message : String(error);
  return message.replace(/^Error invoking remote method '[^']+': (?:Error: )?/, '');
}
