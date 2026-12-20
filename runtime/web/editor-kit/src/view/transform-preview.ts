import type { AffineRows, TransformState } from '../client/types.ts';

export { handleCursor } from './transform-cursor.ts';

/** An affine map as CSS writes it: `matrix(a, b, c, d, e, f)`. */
export type Matrix = [number, number, number, number, number, number];

export const IDENTITY: Matrix = [1, 0, 0, 1, 0, 0];

type Point = [number, number];

export const fromRows = ([[a, c, e], [b, d, f]]: AffineRows): Matrix => [a, b, c, d, e, f];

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
 * An estimate for motion the engine has yet to accept. Snapping and the
 * applied matrix come from the editor session.
 */
export function gestureMatrix(state: TransformState, point: Point, constrain = false, fromCenter = false): Matrix {
  const [fromX, fromY] = state.from;
  if (state.kind === 'move') {
    let dx = point[0] - fromX, dy = point[1] - fromY;
    if (constrain) Math.abs(dx) >= Math.abs(dy) ? dy = 0 : dx = 0;
    return [1, 0, 0, 1, dx, dy];
  }
  if (state.kind === 'rotate') {
    const [cx, cy] = state.center;
    let angle = Math.atan2(point[1] - cy, point[0] - cx) - Math.atan2(fromY - cy, fromX - cx);
    if (constrain && angle !== 0 && state.rotationStart !== undefined) {
      const steps = (state.rotationStart + angle * 180 / Math.PI) / 15;
      const snapped = Math.sign(steps) * Math.round(Math.abs(steps)) * 15;
      angle = (snapped - state.rotationStart) * Math.PI / 180;
    }
    const cos = Math.cos(angle), sin = Math.sin(angle);
    return [cos, sin, -sin, cos, cx - cos * cx + sin * cy, cy - sin * cx - cos * cy];
  }
  if (!state.matrix || state.kind === 'resizeGeometry' || state.kind === 'editPivot') return IDENTITY;
  const world = fromRows(state.matrix), back = inverse(world);
  if (!back) return IDENTITY;
  const now = apply(back, point), began = apply(back, state.from);
  const anchor: Point = fromCenter ? state.scaleCenter ?? [
    (state.anchor[0] + state.held[0]) / 2, (state.anchor[1] + state.held[1]) / 2,
  ] : state.anchor;
  const factors: Point = [1, 1];
  for (const axis of [0, 1] as const) {
    const span = state.held[axis] - anchor[axis];
    // The pointer keeps the offset from the handle it began with.
    if (state.edge[axis] !== 0 && span !== 0)
      factors[axis] = (now[axis] - (began[axis] - state.held[axis]) - anchor[axis]) / span;
  }
  if (constrain) {
    const drive = state.edge[1] === 0 || (state.edge[0] !== 0 && Math.abs(factors[0] - 1) >= Math.abs(factors[1] - 1)) ? 0 : 1;
    factors[0] = factors[1] = factors[drive];
  }
  const [ax, ay] = anchor, [sx, sy] = factors;
  const scale: Matrix = [sx, 0, 0, sy, ax - sx * ax, ay - sy * ay];
  return after(after(world, scale), back);
}
