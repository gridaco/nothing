/**
 * The selection rectangle of a drag. The host draws it where the pointer is,
 * and the engine only learns the area to select from.
 */
export function mountMarquee(parent: HTMLElement) {
  const band = document.createElement('div');
  band.dataset.role = 'marquee';
  band.setAttribute('aria-hidden', 'true');
  const style = band.style;
  style.display = 'none';
  style.position = 'fixed';
  style.pointerEvents = 'none';
  style.boxSizing = 'border-box';
  style.border = '1px solid #aad2f5';
  style.background = 'rgba(108, 174, 247, 0.15)';
  style.zIndex = '1';
  parent.append(band);
  return {
    /** Two corners in client coordinates, kept inside `within`. */
    show(from: [number, number], to: [number, number], within: DOMRect) {
      const x = (value: number) => Math.max(within.left, Math.min(within.right, value));
      const y = (value: number) => Math.max(within.top, Math.min(within.bottom, value));
      const left = Math.min(x(from[0]), x(to[0])), top = Math.min(y(from[1]), y(to[1]));
      style.left = left + 'px';
      style.top = top + 'px';
      style.width = Math.max(x(from[0]), x(to[0])) - left + 'px';
      style.height = Math.max(y(from[1]), y(to[1])) - top + 'px';
      style.display = 'block';
    },
    hide() {
      style.display = 'none';
    },
    dispose() {
      band.remove();
    },
  };
}
