import type { EditorHandle } from '../client/types.ts';
import type { Matrix } from './transform-preview.ts';

const SIZE = 32;
const HOTSPOT = SIZE / 2;
const RESIZE_FALLBACKS = ['ew-resize', 'nwse-resize', 'ns-resize', 'nesw-resize'];

// Grida-style double arrows, with a white keyline and soft shadow to read over footage.
const RESIZE = glyph('M6.5 16 11.5 11.5v3.2h9v-3.2l5 4.5-5 4.5v-3.2h-9v3.2Z');
const ROTATE = glyph('M6 19v-7l2 2a10 10 0 0 1 16 0l2-2v7h-7l2.5-2.5a7 7 0 0 0-11 0L13 19Z');

function glyph(path: string): string {
  return encodeURIComponent(
    `<svg xmlns="http://www.w3.org/2000/svg" width="${SIZE}" height="${SIZE}">` +
    '<defs><filter id="shadow" x="0" y="0" width="32" height="32" filterUnits="userSpaceOnUse">' +
    '<feDropShadow dy="1" stdDeviation=".8" flood-opacity=".55"/></filter></defs>' +
    `<g filter="url(#shadow)"><path fill="#000" stroke="#fff" stroke-linejoin="round" d="${path}" ` +
    `transform="rotate(ANGLE ${HOTSPOT} ${HOTSPOT})"/></g></svg>`,
  );
}

/** Project the held edge or corner using the HUD's normalized box axes. */
function projectedAngle([x, y]: EditorHandle['edge'], [a, b, c, d]: Matrix): number {
  const across = Math.hypot(a, b), down = Math.hypot(c, d);
  const u = x === 0 ? 0 : x / across;
  const v = y === 0 ? 0 : y / down;
  return Math.atan2(u * b + v * d, u * a + v * c) * 180 / Math.PI;
}

/** The HUD resolves the handle. An active gesture can supply its live box pose. */
export function handleCursor(handle: EditorHandle | null | undefined, pose?: Matrix): string {
  if (!handle) return '';
  if (handle.kind === 'move') return 'move';
  if (handle.kind === 'editPivot') return 'crosshair';
  const angle = pose ? projectedAngle(handle.edge, pose) : handle.angle;
  const direction = Number.isFinite(angle) ? angle : handle.angle;
  // The straight arrow sits along the resize axis. The curved arrow is
  // tangent to its held corner and distinguishes opposite corners.
  if (handle.kind === 'rotate') return cssCursor(ROTATE, direction + 90, 360, 'grab');
  const axis = ((direction % 180) + 180) % 180;
  const fallback = RESIZE_FALLBACKS[Math.round(axis / 45) % 4];
  return cssCursor(RESIZE, axis, 180, fallback);
}

function cssCursor(template: string, angle: number, period: number, fallback: string): string {
  const bucket = ((Math.round(angle * 2) % (period * 2)) + period * 2) % (period * 2);
  const image = template.replace('ANGLE', String(bucket / 2));
  return `url("data:image/svg+xml,${image}") ${HOTSPOT} ${HOTSPOT}, ${fallback}`;
}
