import type { FrameRange, TimelineLayout } from './index.ts';

/** All timeline gestures measure snap distance in CSS pixels. */
export const snapDistance = 16;

export type TimelineSnap = { frame: number; kind: 'boundary' | 'playhead' };

export function playheadInView(position: number, frame: number, { visible: [first, last], scope: [, end] }: TimelineLayout) {
  return position >= first && (position === frame ? position < last : position === end && position <= last);
}

export function snapToTimeline(
  x: number, frameToX: (frame: number) => number, [first, last]: FrameRange,
  boundaries: Iterable<number>, playhead?: number,
): TimelineSnap | null {
  let snap: TimelineSnap | null = null;
  let distance = snapDistance;
  if (playhead !== undefined && playhead >= first && playhead <= last) {
    const gap = Math.abs(x - frameToX(playhead));
    if (gap <= distance) {
      snap = { frame: playhead, kind: 'playhead' };
      distance = gap;
    }
  }
  for (const frame of boundaries) {
    if (frame < first || frame > last) continue;
    const gap = Math.abs(x - frameToX(frame));
    if (gap > distance || (gap === distance && snap && (snap.kind === 'playhead' || frame >= snap.frame))) continue;
    snap = { frame, kind: 'boundary' };
    distance = gap;
  }
  return snap;
}
