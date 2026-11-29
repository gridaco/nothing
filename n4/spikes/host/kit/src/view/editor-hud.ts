import type { HudView, ViewerBridge, ViewerDocument } from '../client/types.ts';
import { imageData } from './preview.ts';
import { after, inverse, type Matrix } from './transform-preview.ts';

/**
 * Presents the latest Rust-rendered outline over the film picture. The canvas
 * covers the preview pane in screen pixels, and each tile is drawn for the
 * view the pane had when it was asked for.
 */
export function mountEditorHud(canvas: HTMLCanvasElement, bridge: ViewerBridge, onError: (error: unknown) => void) {
  const context = canvas.getContext('2d');
  if (!context || !bridge.hud) throw new Error('Editor HUD unavailable');
  const raster = context;
  let version = 0;
  let busy = false;
  let subject: { revision: number; frame: number; hudVersion: number } | undefined;
  let painted: [number, number, number, number] | undefined;
  /** The view of the request, and the view the tile on the canvas was drawn for. */
  let view: HudView | undefined, shown: HudView | undefined;
  let pending: { version: number; revision: number; frame: number; hudVersion: number; view: HudView; base?: Matrix } | undefined;
  /**
   * A gesture moves the outlined layer before the engine has drawn it there.
   * `leading` is where the pointer has it now and `shownBase` is where the tile
   * on the canvas was drawn, both as changes in picture pixels since the gesture began.
   */
  let leading: Matrix | undefined, shownBase: Matrix | undefined;
  canvas.style.transformOrigin = '0 0';

  async function present() {
    if (busy || !pending) return;
    busy = true;
    try {
      while (pending) {
        const target = pending;
        pending = undefined;
        try {
          const reply = await bridge.hud!(target.revision, target.frame, target.view);
          // A tile for an earlier view of the same picture is still shown: it follows until the next one.
          if (target.version !== version || reply.hudVersion < target.hudVersion) continue;
          const { tile } = reply;
          erase();
          const [width, height] = target.view.size;
          if (canvas.width !== width) canvas.width = width;
          if (canvas.height !== height) canvas.height = height;
          if (tile && tile.revision === target.revision && tile.frame === target.frame) {
            raster.putImageData(imageData(tile), tile.x, tile.y);
            painted = [tile.x, tile.y, tile.width, tile.height];
            shown = target.view;
            shownBase = target.base;
            canvas.dataset.frame = String(tile.frame);
          }
          follow();
        } catch (error) {
          if (target.version === version) onError(error);
        }
      }
    } finally {
      busy = false;
    }
  }

  function erase() {
    if (painted) raster.clearRect(...painted);
    painted = shown = shownBase = undefined;
    delete canvas.dataset.frame;
  }

  /** Until the engine redraws for a new view, move the tile it drew to where its layers went. */
  function follow() {
    let transform = '';
    if (painted && shown && view) {
      const k = view.scale / shown.scale;
      const x = (view.origin[0] - shown.origin[0] * k) / view.density;
      const y = (view.origin[1] - shown.origin[1] * k) / view.density;
      if (k !== 1 || x !== 0 || y !== 0) transform = `translate(${x}px, ${y}px) scale(${k})`;
      const back = leading && (shownBase ? inverse(shownBase) : undefined);
      const ahead = leading && (shownBase ? back && after(leading, back) : leading);
      if (ahead) {
        // The change is in picture pixels. The canvas is in CSS pixels of the pane.
        const s = view.scale / view.density, ox = view.origin[0] / view.density, oy = view.origin[1] / view.density;
        const [a, b, c, d, e, f] = ahead;
        const moved = [a, b, c, d, s * e + ox - (a * ox + c * oy), s * f + oy - (b * ox + d * oy)];
        if (moved.some((value, index) => Math.abs(value - [1, 0, 0, 1, 0, 0][index]) > 1e-9))
          transform = `matrix(${moved.join(', ')}) ${transform}`.trim();
      }
    }
    if (canvas.style.transform !== transform) canvas.style.transform = transform;
  }

  return {
    clear() {
      version++;
      pending = undefined;
      subject = undefined;
      erase();
      follow();
    },
    /**
     * `base` is given during a gesture: the change the gesture had made when the
     * engine drew this picture. Each step of a gesture is a new picture, and the
     * tile of the last step stays and leads until the next one arrives.
     */
    draw(doc: ViewerDocument, frame: number, hudVersion: number, next: HudView, base?: Matrix) {
      const same = subject?.revision === doc.revision && subject.frame === frame;
      const step = base !== undefined && subject?.frame === frame;
      // The outline of another picture, or of another size of pane, cannot follow.
      if ((!same && !step) || (shown && (shown.size[0] !== next.size[0] || shown.size[1] !== next.size[1]))) erase();
      if (!same || subject!.hudVersion !== hudVersion) version++;
      subject = { revision: doc.revision, frame, hudVersion };
      view = next;
      follow();
      pending = { version, ...subject, view: next, base };
      void present();
    },
    /** Where a gesture has its layer now, or nothing once it has ended. */
    lead(now?: Matrix) {
      leading = now;
      follow();
    },
  };
}
