import type { HudTile, HudView, ViewerBridge } from '../client/types.ts';
import { imageData } from './preview.ts';
import { after, inverse, type Matrix } from './transform-preview.ts';

export interface HudPresentation {
  sessionId: string;
  revision: number;
  frame: number;
  hudVersion: number;
  view: HudView;
  /** The session's selected layers, or its hovered layer when there is no selection. */
  subject: string;
  selected: boolean;
  /** The accepted picture-space delta from the start of the gesture. */
  base?: Matrix;
  stationaryGuides?: boolean;
}

/** A retained selection may lag the picture briefly during a seek or edit. */
const PICTURE_HOLD_MS = 150;

function sameSubject(a: HudPresentation, b: HudPresentation) {
  return a.sessionId === b.sessionId && a.subject === b.subject;
}

function samePicture(a: HudPresentation, b: HudPresentation) {
  return a.sessionId === b.sessionId && a.revision === b.revision && a.frame === b.frame;
}

function sameView(a: HudView, b: HudView) {
  return a.scale === b.scale && a.density === b.density && a.origin[0] === b.origin[0] &&
    a.origin[1] === b.origin[1] && a.size[0] === b.size[0] && a.size[1] === b.size[1];
}

/**
 * The requested view and the raster on screen have independent lifetimes.
 * Reproject the accepted raster while the native renderer supplies its replacement.
 */
export function mountEditorHud(canvas: HTMLCanvasElement, bridge: ViewerBridge, onError: (error: unknown) => void) {
  const context = canvas.getContext('2d');
  if (!context || !bridge.hud) throw new Error('Editor HUD unavailable');
  const raster = context;
  const style = canvas.style;
  const original = { width: style.width, height: style.height, transformOrigin: style.transformOrigin, transform: style.transform };
  style.transformOrigin = '0 0';

  let epoch = 0;
  let busy = false;
  let retry = false;
  let desired: HudPresentation | undefined;
  let pending: HudPresentation | undefined;
  let drawn: {
    target: HudPresentation;
    bounds: [number, number, number, number];
    stationaryGuides: boolean;
  } | undefined;
  let leading: Matrix | undefined;
  let hold: ReturnType<typeof setTimeout> | undefined;

  function stopHold() {
    clearTimeout(hold);
    hold = undefined;
  }

  function erase() {
    stopHold();
    if (drawn) raster.clearRect(...drawn.bounds);
    drawn = undefined;
    delete canvas.dataset.frame;
  }

  function paint(tile: HudTile, target: HudPresentation, stationaryGuides: boolean) {
    const pixels = imageData(tile);
    const { size: [width, height], density } = target.view;
    stopHold();
    if (canvas.width === width && canvas.height === height) {
      if (drawn) raster.clearRect(...drawn.bounds);
    } else {
      if (canvas.width !== width) canvas.width = width;
      if (canvas.height !== height) canvas.height = height;
    }
    // The pane may resize again before the next raster arrives. CSS must
    // keep this backing store at the size of the view it was drawn for.
    style.width = width / density + 'px';
    style.height = height / density + 'px';
    raster.putImageData(pixels, tile.x, tile.y);
    drawn = { target, bounds: [tile.x, tile.y, tile.width, tile.height], stationaryGuides };
    canvas.dataset.frame = String(tile.frame);
  }

  function follow() {
    let transform = '';
    if (drawn && desired) {
      const current = desired.view, shown = drawn.target.view;
      const s = current.scale / current.density;
      const k = s / (shown.scale / shown.density);
      const ox = current.origin[0] / current.density, oy = current.origin[1] / current.density;
      const x = ox - (shown.origin[0] / shown.density) * k;
      const y = oy - (shown.origin[1] / shown.density) * k;
      if (k !== 1 || x !== 0 || y !== 0) transform = `translate(${x}px, ${y}px) scale(${k})`;
      if (leading && desired.base && !drawn.stationaryGuides) {
        const base = drawn.target.base;
        const back = base && inverse(base);
        const ahead = base ? back && after(leading, back) : leading;
        if (ahead) {
          const [a, b, c, d, e, f] = ahead;
          const moved = [a, b, c, d, s * e + ox - (a * ox + c * oy), s * f + oy - (b * ox + d * oy)];
          if (moved.some((value, index) => Math.abs(value - [1, 0, 0, 1, 0, 0][index]) > 1e-9))
            transform = `matrix(${moved.join(', ')}) ${transform}`.trim();
        }
      }
    }
    if (style.transform !== transform) style.transform = transform;
  }

  function retain(next: HudPresentation) {
    if (!drawn) return;
    const shown = drawn.target;
    if (!sameSubject(shown, next)) {
      erase();
    } else if (samePicture(shown, next)) {
      stopHold();
    } else if (shown.selected && next.selected &&
        (!drawn.stationaryGuides || (shown.frame === next.frame && next.base))) {
      // A succession of picture updates shares one grace period. A slow
      // renderer cannot keep the same old outline alive throughout a scrub.
      hold ??= setTimeout(() => { erase(); follow(); }, PICTURE_HOLD_MS);
    } else {
      erase();
    }
  }

  async function present() {
    if (busy) return;
    busy = true;
    try {
      while (pending) {
        const target = pending;
        const requestedAt = epoch;
        pending = undefined;
        try {
          const reply = await bridge.hud!(target.revision, target.frame, target.view);
          const current = desired;
          if (!current || requestedAt !== epoch || !samePicture(target, current)) continue;
          if (reply.hudVersion < current.hudVersion) {
            if (target === current) retry = true;
            continue;
          }
          const { tile } = reply;
          if (tile) {
            if (tile.revision !== target.revision || tile.frame !== target.frame)
              throw new Error('The HUD tile does not match its picture');
            const newerGesture = (target.base || current.base) && reply.hudVersion > target.hudVersion;
            paint(tile, target, !!(target.stationaryGuides || current.stationaryGuides || newerGesture));
          } else if (target === current) {
            // Empty may mean clipped out of an earlier view. Only the current
            // request can establish that there is no outline to retain.
            erase();
          }
          follow();
        } catch (error) {
          if (requestedAt === epoch && target === desired) {
            retry = true;
            onError(error);
          }
        }
      }
    } finally {
      busy = false;
    }
  }

  function clear() {
    epoch++;
    pending = desired = undefined;
    leading = undefined;
    retry = false;
    erase();
    follow();
  }

  return {
    clear,
    draw(next: HudPresentation) {
      if (desired) {
        if (!sameSubject(desired, next)) epoch++;
        else if (!retry && samePicture(desired, next) && desired.hudVersion === next.hudVersion &&
            sameView(desired.view, next.view)) return;
      }
      desired = pending = next;
      retry = false;
      retain(next);
      follow();
      void present();
    },
    lead(now?: Matrix) {
      leading = now;
      follow();
    },
    dispose() {
      clear();
      Object.assign(style, original);
    },
  };
}
