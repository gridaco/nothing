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
  skim: (event: PointerEvent) => void,
  clear: () => void,
  signal: AbortSignal,
): void {
  if (signal.aborted) return;
  let point: readonly [number, number] | undefined;
  const observe = (event: Event) => {
    const { clientX, clientY, pointerType } = event as PointerEvent;
    if (pointerType !== 'touch') point = [clientX, clientY];
  };

  plot.addEventListener('pointermove', event => {
    if (!hold?.held) {
      if (hold) observe(event);
      skim(event as PointerEvent);
    }
  }, { signal });
  function clearPointer() {
    point = undefined;
    clear();
  }
  plot.addEventListener('pointerleave', () => {
    if (!hold?.held) clearPointer();
  }, { signal });
  scope.addEventListener('blur', clearPointer, { signal });

  if (!hold) return;
  const observeWhileHeld = (event: Event) => {
    if (hold.held) observe(event);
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
    const { left, top, right, bottom } = plot.getBoundingClientRect();
    if (!point || point[0] < left || point[0] >= right || point[1] < top || point[1] >= bottom) clearPointer();
  });
  if (signal.aborted) unsubscribe();
  else signal.addEventListener('abort', unsubscribe, { once: true });
}
