/**
 * Resizes a pane by dragging the hairline beside it, or with the arrow keys
 * once it has focus. CSS keeps every pane within the window; this only sets
 * the size asked for and can remember it for the next window.
 */
export interface PanelDivider {
  /** The custom property on the layout that holds the size, such as `--media-width`. */
  property: string;
  /** Restore the last requested size when opening another window. */
  remember?: boolean;
  /** The pane the size belongs to. */
  pane: HTMLElement;
  /** Width for a vertical divider, height for a horizontal one. */
  axis: 'width' | 'height';
  /** Whether the pane lies after the divider, so moving towards it makes it smaller. */
  after: boolean;
  /** The smallest and largest sizes the layout allows now. */
  min(): number;
  max(): number;
}

const step = 16;

// An imported profile can have the same pane under an earlier app name.
// Keep ambiguous or invalid entries intact. A new preference always wins.
export function storedPanelSize(storage: Storage, property: string) {
  const suffix = '.layout' + property;
  const key = 'nothing' + suffix;
  let value = storage.getItem(key);
  if (value === null) {
    const earlier = Object.keys(storage).filter(name => name.endsWith(suffix));
    if (earlier.length !== 1) return;
    value = storage.getItem(earlier[0]);
    if (value !== null && Number.isFinite(Number(value)) && Number(value) > 0) {
      storage.setItem(key, value);
      storage.removeItem(earlier[0]);
    }
  }
  const size = Number(value);
  return Number.isFinite(size) && size > 0 ? size : undefined;
}

export function mountPanelDivider(layout: HTMLElement, divider: HTMLElement, panel: PanelDivider) {
  const key = panel.remember ? 'nothing.layout' + panel.property : undefined;
  const size = () => panel.axis === 'width' ? panel.pane.clientWidth : panel.pane.clientHeight;
  let drag: { id: number; at: number; size: number } | undefined;

  function updateAccessibleSize() {
    divider.setAttribute('aria-valuemin', String(Math.round(panel.min())));
    divider.setAttribute('aria-valuemax', String(Math.round(panel.max())));
    divider.setAttribute('aria-valuenow', String(Math.round(size())));
  }

  function resize(next: number) {
    const clamped = Math.round(Math.min(panel.max(), Math.max(panel.min(), next)));
    layout.style.setProperty(panel.property, clamped + 'px');
    if (key) {
      try { localStorage.setItem(key, String(clamped)); } catch { /* A window without storage forgets. */ }
    }
    updateAccessibleSize();
  }

  if (key) {
    try {
      const earlier = storedPanelSize(localStorage, panel.property);
      if (earlier !== undefined) layout.style.setProperty(panel.property, earlier + 'px');
    } catch { /* Storage is optional. */ }
  }

  const lifetime = new AbortController();
  const { signal } = lifetime;
  const along = (event: PointerEvent) => panel.axis === 'width' ? event.clientX : event.clientY;
  divider.addEventListener('pointerdown', event => {
    if (event.button !== 0 || drag) return;
    divider.focus({ preventScroll: true });
    divider.setPointerCapture(event.pointerId);
    drag = { id: event.pointerId, at: along(event), size: size() };
    divider.dataset.dragging = '';
    event.preventDefault();
  }, { signal });
  function move(event: PointerEvent) {
    if (drag?.id !== event.pointerId) return;
    const moved = along(event) - drag.at;
    resize(drag.size + (panel.after ? -moved : moved));
  }
  function release(event: PointerEvent) {
    if (drag?.id !== event.pointerId) return;
    drag = undefined;
    delete divider.dataset.dragging;
  }
  divider.addEventListener('pointermove', move, { signal });
  divider.addEventListener('pointerup', event => {
    move(event);
    release(event);
  }, { signal });
  divider.addEventListener('pointercancel', release, { signal });
  divider.addEventListener('lostpointercapture', release, { signal });
  divider.addEventListener('keydown', event => {
    // The arrow that points into the pane makes it smaller.
    const grow = panel.axis === 'width'
      ? { ArrowRight: !panel.after, ArrowLeft: panel.after }
      : { ArrowDown: !panel.after, ArrowUp: panel.after };
    if (event.key in grow) resize(size() + (grow[event.key as keyof typeof grow] ? step : -step));
    else if (event.key === 'Home') resize(panel.min());
    else if (event.key === 'End') resize(panel.max());
    else return;
    event.preventDefault();
  }, { signal });

  const observer = new ResizeObserver(updateAccessibleSize);
  observer.observe(layout);
  observer.observe(panel.pane);
  updateAccessibleSize();
  return () => {
    lifetime.abort();
    observer.disconnect();
  };
}
