import type { PlacementEdge, TrimMode } from '../client/types.ts';
import type { FrameRange, Placement } from './index.ts';
import { snapDistance } from './snap.ts';

/** The press-time geometry and the latest locally drawn position of a placement edit. */
export type PlacementDrag = {
  path: string;
  current: string;
  scope: string;
  track: string;
  /** First frame of the enclosing scope on the film clock. */
  origin: number;
  index: number;
  target: number;
  length: number;
  grab: number;
  grabY: number;
  from: number;
  range: FrameRange;
  snapFrames?: number[];
  snappedFrame?: number;
  shown: number;
  sent?: number;
  targetTrack?: string;
  sentTrack?: string;
  blocked?: boolean;
  active: boolean;
  /** The engine has acknowledged this gesture. */
  began?: boolean;
  /** After release, draw the final position until the engine catches up. */
  settling?: boolean;
} & (
  | { kind: 'slide'; edge?: undefined }
  | { kind: 'reorder'; edge?: undefined; slots: number[] }
  | { kind: 'trim'; edge: PlacementEdge }
  | { kind: 'roll'; edge: PlacementEdge; before: number }
  | { kind: 'ripple'; edge: PlacementEdge; rest: Map<string, number[]>; end: number }
);

type Reorder = Extract<PlacementDrag, { kind: 'reorder' }>;
type Ripple = Extract<PlacementDrag, { kind: 'ripple' }>;
type Slide = Extract<PlacementDrag, { kind: 'slide' }>;

export function pressPlacement(placement: Placement,
  { scope, duration, lane, siblings }: { scope: string; duration: number; lane: Placement[]; siblings: Placement[] },
  { x, y, edge, mode }: { x: number; y: number; edge?: PlacementEdge; mode?: TrimMode },
): PlacementDrag | undefined {
  const index = lane.indexOf(placement);
  const [from, end] = placement.local;
  const length = end - from;
  const picture = placement.track === 'V1';
  const drag = {
    path: placement.path, current: placement.path, scope, track: placement.track,
    index, target: index, length, grab: x, grabY: y, origin: placement.project[0] - from, active: false,
  };
  if (!edge) {
    const range: FrameRange = [0, Math.max(0, duration - length)];
    if (!picture) return { ...drag, kind: 'slide', from, shown: from, range };
    if (lane.length < 2) return;
    // Removing the held shot closes its interval while every authored gap keeps its place.
    const slots = lane.filter(shot => shot !== placement)
      .map((shot, at) => shot.local[0] - (at >= index ? length : 0));
    slots.push(lane.at(-1)!.local[1] - length);
    return { ...drag, kind: 'reorder', from, shown: from, range, slots };
  }

  const before = lane[index - 1], after = lane[index + 1];
  const held = edge === 'end' ? end : from;
  const earliest = Math.max(0, from - (placement.in ?? 0));
  const edgeDrag = { ...drag, edge, from: held, shown: held };
  if (mode === 'roll') {
    const left = edge === 'end' ? placement : before, right = edge === 'end' ? after : placement;
    if (!picture || !left || !right || left.local[1] !== right.local[0]) return;
    return { ...edgeDrag, kind: 'roll', before: lane.indexOf(left),
      range: [Math.max(left.local[0] + 1, held - (right.in ?? 0)), right.local[1] - 1] };
  }
  if (mode === 'ripple' && picture) {
    const rest = new Map<string, number[]>();
    for (const other of siblings) {
      let starts = rest.get(other.track);
      if (!starts) rest.set(other.track, starts = []);
      starts.push(other.local[0]);
    }
    return { ...edgeDrag, kind: 'ripple', rest, end,
      range: edge === 'end' ? [from + 1, Math.max(duration, end)] : [earliest, end - 1] };
  }
  return { ...edgeDrag, kind: 'trim',
    range: edge === 'end' ? [from + 1, after?.local[0] ?? Math.max(duration, end)]
      : [Math.max(before?.local[1] ?? 0, earliest), end - 1] };
}

/** A head ripple keeps the shot's start and moves the material that follows it. */
export function rippledStart(move: Ripple, track: string, start: number) {
  const shot = move.edge === 'end' ? move.from : move.end - move.length;
  const shift = move.edge === 'end' ? move.shown - move.from : move.from - move.shown;
  if (start >= move.end) return start + shift;
  if (move.edge === 'start' && track !== 'V1' && start >= shot) return Math.max(shot, start + shift);
  return start;
}

/** A horizontal slide can use the nearest free lane of the same kind. */
export function landingTrack(move: Slide, siblings: Placement[]) {
  if (move.targetTrack) return move.targetTrack;
  const letter = move.track[0]!, own = Number(move.track.slice(1));
  const lowest = letter === 'V' ? 2 : 1;
  const others = siblings.filter(other => other.path !== move.current && other.track !== 'V1' && other.track[0] === letter);
  const free = (number: number) => !others.some(other => other.track === letter + number &&
    move.shown < other.local[1] && other.local[0] < move.shown + move.length);
  for (let distance = 0; ; distance++)
    for (const number of [own + distance, own - distance])
      if (number >= lowest && free(number)) return letter + number;
}

export function reorderStart(move: Reorder, index: number) {
  return index === move.index ? move.from : move.slots[index]!;
}

/** The film can already have acknowledged a step. Always draw gaps from the geometry at press. */
export function drawnStarts(move: Reorder, lane: Placement[]) {
  const drawn = new Map<number, number>();
  if (!lane.some(shot => shot.path === move.current)) return drawn;
  let slot = 0;
  lane.forEach((shot, index) => {
    if (shot.path === move.current) {
      drawn.set(index, move.shown);
    } else {
      drawn.set(index, move.slots[slot]! + (slot >= move.target ? move.length : 0));
      slot++;
    }
  });
  return drawn;
}

/**
 * Predict a pointer sample on the scope clock. The engine still validates
 * the step. An explicit destination lane must fit without moving another clip.
 */
export function placementAtPointer(move: PlacementDrag,
  { x, pixelsPerFrame, visible: [first, last], hoveredTrack, siblings }: {
    x: number; pixelsPerFrame: number; visible: FrameRange; hoveredTrack?: string; siblings: Placement[];
  },
) {
  if (hoveredTrack && (hoveredTrack === 'V1' || hoveredTrack[0] !== move.track[0])) return;
  const track = hoveredTrack === move.track ? undefined : hoveredTrack;
  const obstacles = track === undefined ? [] : siblings
    .filter(other => other.track === track && other.path !== move.current);
  const fits = (start: number) => !obstacles.some(other => start < other.local[1] && other.local[0] < start + move.length);
  const travel = x - move.grab;
  const delta = travel / pixelsPerFrame;
  const gapTo = (frame: number) => Math.abs((frame - move.from) * pixelsPerFrame - travel);
  const [min, max] = move.range;
  let start = Math.max(min, Math.min(move.from + Math.round(delta), max));
  let snappedFrame: number | undefined;
  const reverse = move.kind === 'ripple' && move.edge === 'start';
  const originalEdge = move.origin + (reverse ? move.end : move.from);
  const originalTail = originalEdge + (!move.edge ? move.length : 0);
  const original = originalEdge < first ? originalTail : originalEdge;
  // Reprojecting a frame delta through a fractional scale can round just outside the radius.
  const snapRadius = snapDistance + 1e-7;
  let distance = snapRadius;
  if (original >= first && original <= last && move.from >= min && move.from <= max &&
      fits(move.from) && Math.abs(x - move.grab) <= distance) {
    start = move.from;
    snappedFrame = original;
    distance = Math.abs(x - move.grab);
  }
  if (move.snapFrames) {
    // A head ripple moves the tail on screen in the opposite direction.
    const origin = reverse ? move.origin + move.end + move.from : move.origin;
    const offsets = move.kind === 'slide' ? [0, move.length] : [0];
    for (const frame of move.snapFrames) {
      if (frame < first || frame > last) continue;
      for (const offset of offsets) {
        const destination = (reverse ? -1 : 1) * (frame - origin - offset);
        if (destination < min || destination > max || !fits(destination)) continue;
        const gap = gapTo(destination);
        if (gap > distance || (gap === distance && snappedFrame !== undefined)) continue;
        start = destination;
        snappedFrame = frame;
        distance = gap;
      }
    }
  }
  if (!fits(start)) return;
  let target = move.target;
  if (move.kind === 'reorder') {
    target = move.slots.reduce((best, _, slot) =>
      Math.abs(reorderStart(move, slot) - start) < Math.abs(reorderStart(move, best) - start) ? slot : best, 0);
    const cut = reorderStart(move, target);
    if (snappedFrame !== undefined) target = move.index;
    else if (gapTo(cut) <= snapRadius) {
      start = cut;
      snappedFrame = move.origin + cut;
    }
  }
  return { start, target, track, snappedFrame };
}
