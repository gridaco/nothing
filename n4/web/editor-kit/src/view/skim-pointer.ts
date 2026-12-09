type ClientPoint = [number, number];

export interface SkimHold {
  readonly held: boolean;
  /** Notify listeners after `held` changes. Return a function to remove the listener. */
  subscribe(listener: () => void): () => void;
}

/** Route hover and modifier input, including during host-owned pointer interactions. */
export function bindSkimPointer(
  scope: EventTarget,
  plot: EventTarget & {
    getBoundingClientRect(): DOMRectReadOnly;
    ownerDocument: EventTarget & { readonly hidden: boolean };
  },
  hold: SkimHold | undefined,
  input: {
    modifier: 'Meta' | 'Control';
    skim(point: ClientPoint, inverted: boolean): void;
    clear(): void;
    invertSnap(held: boolean): void;
  },
  signal: AbortSignal,
): (point: ClientPoint | null) => void {
  let inverted = false;
  const modifierHeld = (event: MouseEvent | KeyboardEvent) => input.modifier === 'Meta' ? event.metaKey : event.ctrlKey;
  const contains = ([x, y]: ClientPoint) => {
    const { left, top, right, bottom } = plot.getBoundingClientRect();
    return x >= left && x < right && y >= top && y < bottom;
  };
  function setSkim(client: ClientPoint | null) {
    if (signal.aborted) return;
    if (client && contains(client)) input.skim(client, inverted);
    else input.clear();
  }
  if (signal.aborted) return setSkim;

  let point: ClientPoint | undefined;
  const observe = ({ clientX, clientY, pointerType }: PointerEvent) => {
    if (pointerType !== 'touch') return point = [clientX, clientY];
  };

  for (const type of ['pointerdown', 'pointerup']) {
    plot.addEventListener(type, event => {
      const pointer = event as PointerEvent;
      if (pointer.pointerType !== 'touch') invertSnap(modifierHeld(pointer));
    }, { capture: true, signal });
  }
  plot.addEventListener('pointermove', event => {
    const pointer = event as PointerEvent;
    if (pointer.buttons !== 0 && pointer.pointerType !== 'touch') invertSnap(modifierHeld(pointer));
    if (hold?.held) return;
    const client = observe(pointer);
    if (client && pointer.buttons === 0) {
      inverted = modifierHeld(pointer);
      input.skim(client, inverted);
    }
  }, { signal });
  function clearPointer() {
    point = undefined;
    input.clear();
  }
  plot.addEventListener('pointerleave', () => {
    if (!hold?.held) clearPointer();
  }, { signal });
  function invertSnap(held: boolean) {
    if (inverted === held) return;
    inverted = held;
    input.invertSnap(held);
  }
  function reset() {
    clearPointer();
    invertSnap(false);
  }
  function key(event: Event) {
    const keyboard = event as KeyboardEvent;
    if (keyboard.key === input.modifier) invertSnap(event.type === 'keydown' || modifierHeld(keyboard));
  }
  scope.addEventListener('keydown', key, { capture: true, signal });
  scope.addEventListener('keyup', key, { capture: true, signal });
  scope.addEventListener('blur', reset, { signal });
  const document = plot.ownerDocument;
  document.addEventListener('visibilitychange', () => { if (document.hidden) reset(); }, { signal });

  if (!hold) return setSkim;
  const observeWhileHeld = (event: Event) => {
    if (hold.held) observe(event as PointerEvent);
  };
  for (const type of ['pointermove', 'pointerdown', 'pointerup']) {
    scope.addEventListener(type, observeWhileHeld, { capture: true, signal });
  }
  scope.addEventListener('pointercancel', event => {
    if (hold.held && (event as PointerEvent).pointerType !== 'touch') point = undefined;
  }, { capture: true, signal });
  scope.addEventListener('pointerout', event => {
    const pointer = event as PointerEvent;
    if (hold.held && pointer.pointerType !== 'touch' && pointer.relatedTarget === null) point = undefined;
  }, { capture: true, signal });

  const unsubscribe = hold.subscribe(() => {
    if (signal.aborted || hold.held) return;
    if (!point || !contains(point)) clearPointer();
  });
  if (signal.aborted) unsubscribe();
  else signal.addEventListener('abort', unsubscribe, { once: true });
  return setSkim;
}
