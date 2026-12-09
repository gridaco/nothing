import type { FrameRange, TimelineLayout } from './index.ts';

/** All timeline gestures measure snap distance in CSS pixels. */
export const snapDistance = 16;
const pixelTolerance = 1e-7;

export interface SnapTarget {
  frame: number;
  kind: 'clip' | 'marker' | 'key' | 'playhead';
}

export function playheadInView(position: number, frame: number, { visible: [first, last], source: [start, end], scope }: TimelineLayout) {
  return position >= Math.max(first, start) && (position === frame ? position < Math.min(last, end) : position === scope[1] && position <= last);
}

export function snapToTimeline(
  x: number, frameToX: (frame: number) => number, [first, last]: FrameRange,
  targets: Iterable<SnapTarget>,
): SnapTarget | null {
  let snap: SnapTarget | null = null;
  let distance = snapDistance;
  for (const target of targets) {
    const { frame, kind } = target;
    if (frame < first || frame > last) continue;
    const gap = Math.abs(x - frameToX(frame));
    const tied = Math.abs(gap - distance) <= pixelTolerance;
    if (gap > distance + pixelTolerance ||
        (tied && snap && (snap.kind === 'playhead' || (kind !== 'playhead' && frame >= snap.frame)))) continue;
    snap = target;
    distance = gap;
  }
  return snap;
}
