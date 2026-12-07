type ClientPoint = [number, number];

export interface SkimHold {
  readonly held: boolean;
  /** Notify listeners after `held` changes. Return a function to remove the listener. */
  subscribe(listener: () => void): () => void;
}

/** Retain the existing skim during host-owned pointer interactions. */
export function bindSkimPointer(
  scope: EventTarget,
  plot: EventTarget & { getBoundingClientRect(): DOMRectReadOnly },
  hold: SkimHold | undefined,
  skim: (point: ClientPoint) => void,
  clear: () => void,
  signal: AbortSignal,
): (point: ClientPoint | null) => void {
  const contains = ([x, y]: ClientPoint) => {
    const { left, top, right, bottom } = plot.getBoundingClientRect();
    return x >= left && x < right && y >= top && y < bottom;
  };
  function setSkim(client: ClientPoint | null) {
    if (signal.aborted) return;
    if (client && contains(client)) skim(client);
    else clear();
  }
  if (signal.aborted) return setSkim;

  let point: ClientPoint | undefined;
  const observe = ({ clientX, clientY, pointerType }: PointerEvent) => {
    if (pointerType !== 'touch') return point = [clientX, clientY];
  };

  plot.addEventListener('pointermove', event => {
    if (hold?.held) return;
    const input = event as PointerEvent;
    const client = observe(input);
    if (client && input.buttons === 0) skim(client);
  }, { signal });
  function clearPointer() {
    point = undefined;
    clear();
  }
  plot.addEventListener('pointerleave', () => {
    if (!hold?.held) clearPointer();
  }, { signal });
  scope.addEventListener('blur', clearPointer, { signal });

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
