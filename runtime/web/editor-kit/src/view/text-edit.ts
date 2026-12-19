import type { TextEditAction, TextEditState } from '../client/types.ts';
import type { PreviewViewport } from './viewport.ts';

type Point = TextEditState['caret'][number];

/** The engine supplies the corners of the text box in layout order. */
export function inTextBounds(point: Point, bounds: TextEditState['bounds']) {
  let side = 0;
  for (let i = 0; i < bounds.length; i++) {
    const [x, y] = bounds[i], [nx, ny] = bounds[(i + 1) % bounds.length];
    const cross = (nx - x) * (point[1] - y) - (ny - y) * (point[0] - x);
    if (Math.abs(cross) < 1e-8) continue;
    if (side && Math.sign(cross) !== side) return false;
    side = Math.sign(cross);
  }
  return side !== 0;
}

const svgNS = 'http://www.w3.org/2000/svg';
const inputLineHeight = 16;

/** Painting is separate from the OS input target. Both use the same projected caret. */
export function mountTextEdit(
  pane: HTMLElement, viewport: PreviewViewport,
  action: (action: TextEditAction) => void, finish: (commit: boolean) => void,
) {
  const doc = pane.ownerDocument, window = doc.defaultView!;
  const overlay = doc.createElementNS(svgNS, 'svg');
  const group = doc.createElementNS(svgNS, 'g');
  const selection = doc.createElementNS(svgNS, 'path');
  const outline = doc.createElementNS(svgNS, 'path');
  const preedit = doc.createElementNS(svgNS, 'path');
  const caret = doc.createElementNS(svgNS, 'path');
  overlay.dataset.role = 'text-edit-chrome';
  outline.dataset.role = 'text-edit-outline';
  overlay.setAttribute('aria-hidden', 'true');
  Object.assign(overlay.style, {
    position: 'absolute', inset: '0', width: '100%', height: '100%',
    zIndex: '2', pointerEvents: 'none', display: 'none',
  });
  selection.setAttribute('fill', 'rgba(37, 99, 235, 0.30)');
  for (const line of [outline, preedit, caret]) {
    line.setAttribute('stroke', 'var(--app-accent, #2563eb)');
    line.setAttribute('fill', 'none');
    line.setAttribute('vector-effect', 'non-scaling-stroke');
  }
  caret.setAttribute('stroke-width', '1.5');
  group.append(selection, outline, preedit, caret);
  overlay.append(group);
  pane.append(overlay);

  let input: HTMLTextAreaElement | undefined;
  let state: TextEditState | undefined;
  let shown: TextEditState | undefined;
  let blink: Animation | undefined;
  let composing = false;
  /** A terminal browser input may report the same data as compositionend. */
  let justComposed: string | undefined;
  let compositionTask = 0;

  function path(points: readonly Point[]) {
    return points.length ? 'M' + points.map(([x, y]) => `${x},${y}`).join(' L') : '';
  }

  function layout() {
    const [x, y] = viewport.origin, scale = viewport.scale;
    group.setAttribute('transform', `translate(${x},${y}) scale(${scale})`);
    if (!input) return;
    const anchor = (shown ?? state)?.caret;
    if (!anchor) return;
    const box = pane.getBoundingClientRect();
    const lower = anchor[0][1] > anchor[1][1] ? anchor[0] : anchor[1];
    // Browsers place their native candidate window next to the actual input.
    const clamp = (value: number, min: number, max: number) => Math.max(min, Math.min(value, max));
    const left = clamp(box.left + pane.clientLeft + x + lower[0] * scale, box.left, box.right - 1);
    const top = clamp(box.top + pane.clientTop + y + lower[1] * scale - inputLineHeight,
      box.top, box.bottom - inputLineHeight);
    input.style.left = left + 'px';
    input.style.top = top + 'px';
  }

  function draw(next: TextEditState | undefined) {
    if (next === shown) return;
    shown = next;
    blink?.cancel();
    blink = undefined;
    overlay.style.display = next ? '' : 'none';
    if (next) {
      overlay.dataset.sequence = String(next.sequence);
      outline.setAttribute('d', path(next.bounds) + ' Z');
      selection.setAttribute('d', next.selection.map(quad => path(quad) + ' Z').join(' '));
      preedit.setAttribute('d', next.preedit.map(path).join(' '));
      caret.setAttribute('d', next.selection.length && !next.composing ? '' : path(next.caret));
      if (!next.composing && !next.selection.length && !window.matchMedia('(prefers-reduced-motion: reduce)').matches) {
        blink = caret.animate([{ opacity: 1 }, { opacity: 0 }], {
          duration: 1060, easing: 'steps(2, jump-none)', iterations: Infinity,
        });
      }
    } else delete overlay.dataset.sequence;
    layout();
  }

  function focus() { input?.focus({ preventScroll: true }); }

  function unmount() {
    const restoreFocus = doc.activeElement === input;
    input?.remove();
    input = undefined;
    state = undefined;
    composing = false;
    justComposed = undefined;
    window.clearTimeout(compositionTask);
    draw(undefined);
    if (restoreFocus) pane.focus({ preventScroll: true });
  }

  function sync(next: TextEditState | undefined) {
    if (input && next?.session !== state?.session) unmount();
    state = next;
    if (!next || input) return;
    const field = doc.createElement('textarea');
    input = field;
    field.dataset.role = 'text-edit-input';
    field.setAttribute('aria-label', 'Edit text on the canvas');
    field.tabIndex = -1;
    field.autocomplete = 'off';
    field.autocapitalize = 'off';
    field.spellcheck = false;
    Object.assign(field.style, {
      position: 'fixed', width: '1px', height: inputLineHeight + 'px', minWidth: '0', minHeight: '0',
      fontSize: inputLineHeight + 'px', lineHeight: inputLineHeight + 'px',
      margin: '0', padding: '0', border: '0', outline: '0', resize: 'none',
      overflow: 'hidden', opacity: '0', pointerEvents: 'none',
    });
    field.addEventListener('compositionstart', () => {
      if (field !== input) return;
      composing = true;
      action({ kind: 'compositionStart' });
    });
    field.addEventListener('compositionupdate', event => {
      if (field === input && composing) action({ kind: 'compositionUpdate', text: event.data });
    });
    field.addEventListener('compositionend', event => {
      if (field !== input || !composing) return;
      composing = false;
      justComposed = event.data;
      action(event.data ? { kind: 'compositionCommit', text: event.data } : { kind: 'compositionCancel' });
      field.value = '';
      window.clearTimeout(compositionTask);
      compositionTask = window.setTimeout(() => { justComposed = undefined; }, 0);
    });
    field.addEventListener('input', event => {
      if (field !== input || composing) return;
      const change = event as InputEvent;
      if (change.isComposing) return;
      const text = change.data ?? field.value;
      field.value = '';
      if (change.inputType === 'insertCompositionText' || change.inputType === 'insertFromComposition' ||
          (justComposed !== undefined && text === justComposed)) return;
      if (text) action({ kind: 'insert', text });
    });
    field.addEventListener('keydown', event => {
      // Candidate navigation belongs to the native IME. It still needs the key's default action.
      event.stopPropagation();
      if (composing || event.isComposing || event.keyCode === 229) return;
      const mod = event.metaKey || event.ctrlKey, extend = event.shiftKey;
      const word = event.altKey || (event.ctrlKey && !event.metaKey);
      const key = event.key.toLowerCase();
      let nextAction: TextEditAction;
      switch (key) {
        case 'escape': case 'enter':
          if (key === 'escape' || mod) {
            event.preventDefault();
            finish(key !== 'escape' || !state?.detached);
            return;
          }
          nextAction = { kind: 'insert', text: '\n' };
          break;
        case 'arrowleft': nextAction = { kind: event.metaKey ? 'lineStart' : word ? 'wordLeft' : 'left', extend }; break;
        case 'arrowright': nextAction = { kind: event.metaKey ? 'lineEnd' : word ? 'wordRight' : 'right', extend }; break;
        case 'arrowup': nextAction = { kind: event.metaKey ? 'start' : 'up', extend }; break;
        case 'arrowdown': nextAction = { kind: event.metaKey ? 'end' : 'down', extend }; break;
        case 'home': nextAction = { kind: mod ? 'start' : 'lineStart', extend }; break;
        case 'end': nextAction = { kind: mod ? 'end' : 'lineEnd', extend }; break;
        case 'backspace': nextAction = { kind: word ? 'deleteWordBackward' : 'backspace' }; break;
        case 'delete': nextAction = { kind: word ? 'deleteWordForward' : 'delete' }; break;
        case 'a': if (!mod) return; nextAction = { kind: 'selectAll' }; break;
        case 'z': if (!mod) return; nextAction = { kind: extend ? 'redo' : 'undo' }; break;
        case 'y': if (!mod) return; nextAction = { kind: 'redo' }; break;
        default: return;
      }
      event.preventDefault();
      action(nextAction);
    });
    for (const type of ['copy', 'cut'] as const) field.addEventListener(type, event => {
      if (!event.clipboardData || !state?.selectedText || composing) return;
      event.preventDefault();
      event.stopPropagation();
      event.clipboardData.setData('text/plain', state.selectedText);
      if (type === 'cut') action({ kind: 'cut', text: state.selectedText });
    });
    field.addEventListener('paste', event => {
      if (!event.clipboardData || composing) return;
      event.preventDefault();
      event.stopPropagation();
      const text = event.clipboardData.getData('text/plain');
      if (text) action({ kind: 'paste', text });
    });
    field.addEventListener('blur', () => {
      // Refocus for a click inside the text or retain the edit while the window is inactive.
      window.requestAnimationFrame(() => {
        if (field === input && doc.activeElement !== field && doc.hasFocus()) finish(true);
      });
    });
    pane.append(field);
    layout();
    focus();
  }

  /** Let a blur settle its native composition before an outside click commits the edit. */
  function settleComposition() {
    if (!composing) return;
    const field = input;
    return new Promise<void>(resolve => {
      const settled = () => {
        window.clearTimeout(timeout);
        field?.removeEventListener('compositionend', settled);
        resolve();
      };
      const timeout = window.setTimeout(() => {
        if (field === input && composing) {
          composing = false;
          action({ kind: 'compositionCancel' });
        }
        settled();
      }, 75);
      field?.addEventListener('compositionend', settled, { once: true });
      field?.blur();
    });
  }

  return {
    sync, draw, layout, focus, settleComposition,
    get composing() { return composing; },
    dispose() { unmount(); overlay.remove(); },
  };
}
