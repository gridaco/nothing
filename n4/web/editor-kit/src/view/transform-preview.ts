import type { AffineRows, EditorHandle, TransformState } from '../client/types.ts';

/** An affine map as CSS writes it: `matrix(a, b, c, d, e, f)`. */
export type Matrix = [number, number, number, number, number, number];

export const IDENTITY: Matrix = [1, 0, 0, 1, 0, 0];

type Point = [number, number];

const fromRows = ([[a, c, e], [b, d, f]]: AffineRows): Matrix => [a, b, c, d, e, f];

/** `second` after `first`: the map that applies `first`, then `second`. */
export function after(second: Matrix, first: Matrix): Matrix {
  const [a, b, c, d, e, f] = second, [g, h, i, j, k, l] = first;
  return [a * g + c * h, b * g + d * h, a * i + c * j, b * i + d * j, a * k + c * l + e, b * k + d * l + f];
}

export function inverse(matrix: Matrix): Matrix | undefined {
  const [a, b, c, d, e, f] = matrix, det = a * d - b * c;
  if (!Number.isFinite(det) || det === 0) return undefined;
  const [ia, ib, ic, id] = [d / det, -b / det, -c / det, a / det];
  return [ia, ib, ic, id, -(ia * e + ic * f), -(ib * e + id * f)];
}

export const apply = ([a, b, c, d, e, f]: Matrix, [x, y]: Point): Point => [a * x + c * y + e, b * x + d * y + f];

/**
 * Where a gesture has taken its layer with the pointer at `point`, as a change
 * in the pixels of the picture since the gesture began.
 *
 * The engine decides what a gesture writes. This only draws the outline ahead
 * of its answer, so it follows the same rules loosely: a held turn is not
 * stopped on a fifteenth here.
 */
export function gestureMatrix(state: TransformState, point: Point, constrain = false): Matrix {
  const [fromX, fromY] = state.from;
  if (state.kind === 'move') {
    let dx = point[0] - fromX, dy = point[1] - fromY;
    if (constrain) Math.abs(dx) >= Math.abs(dy) ? dy = 0 : dx = 0;
    return [1, 0, 0, 1, dx, dy];
  }
  if (state.kind === 'rotate') {
    const [cx, cy] = state.center;
    const angle = Math.atan2(point[1] - cy, point[0] - cx) - Math.atan2(fromY - cy, fromX - cx);
    const cos = Math.cos(angle), sin = Math.sin(angle);
    return [cos, sin, -sin, cos, cx - cos * cx + sin * cy, cy - sin * cx - cos * cy];
  }
  const world = fromRows(state.matrix), back = inverse(world);
  if (!back) return IDENTITY;
  const now = apply(back, point), began = apply(back, state.from);
  const factors: Point = [1, 1];
  for (const axis of [0, 1] as const) {
    const span = state.held[axis] - state.anchor[axis];
    // The pointer keeps the offset from the handle it began with.
    if (state.edge[axis] !== 0 && span !== 0)
      factors[axis] = (now[axis] - (began[axis] - state.held[axis]) - state.anchor[axis]) / span;
  }
  if (constrain && state.edge[0] !== 0 && state.edge[1] !== 0)
    factors[0] = factors[1] = Math.abs(factors[0] - 1) >= Math.abs(factors[1] - 1) ? factors[0] : factors[1];
  const [ax, ay] = state.anchor, [sx, sy] = factors;
  const scale: Matrix = [sx, 0, 0, sy, ax - sx * ax, ay - sy * ay];
  return after(after(world, scale), back);
}

/** A cursor for what the pointer would hold. A side or corner is pulled along its own direction on screen. */
export function handleCursor(handle: EditorHandle | null | undefined): string {
  if (!handle) return '';
  if (handle.kind === 'move') return 'move';
  if (handle.kind === 'rotate') return ROTATE;
  const angle = ((handle.angle % 180) + 180) % 180;
  if (angle < 22.5 || angle >= 157.5) return 'ew-resize';
  if (angle < 67.5) return 'nwse-resize';
  if (angle < 112.5) return 'ns-resize';
  return 'nesw-resize';
}

// A turning arrow: light over dark, so it reads on any picture.
const ARROW = 'M5.5 13a6.5 6.5 0 1 1 3.2 5.6M5.5 13l-2.6-3.2M5.5 13l3.6-1.9';
const ROTATE = `url("data:image/svg+xml,${encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" fill="none" stroke-linecap="round" stroke-linejoin="round">` +
  `<path d="${ARROW}" stroke="#0e1a2b" stroke-width="4"/><path d="${ARROW}" stroke="#ebf4fc" stroke-width="1.75"/></svg>`,
)}") 12 12, grab`;
