// What dragging something over the timeline or the picture asks the engine
// for, and where it is drawn before the engine has answered.
import type { MediaDrop, MediaItem, MediaLanding, PictureEdit } from '../client/types.ts';
import type { TimelineGhost } from './timeline.ts';

/** How long a still or a piece of artwork lasts when dropped. The engine has the same default. */
export const stillSeconds = 5;

export function stillFrames([numerator, denominator]: [number, number]) {
  return Math.max(1, Math.ceil(stillSeconds * numerator / denominator));
}

/** The pointer over the tracks: the scope shown, the track under it and its frame there and in the film. */
export interface TrackSpot { scope: string; track?: string; frame: number; film: number }

/**
 * The drop a pointer over the tracks asks for. `edit` is how a shot goes in.
 * It is sent with every picture, because the engine may send one to V1 that
 * was held over another track: a composition, and artwork that is a shot.
 */
export function trackDrop(item: MediaItem, spot: TrackSpot, edit: PictureEdit): MediaDrop {
  return {
    source: item.source, scope: spot.scope, frame: spot.frame,
    ...(spot.track !== undefined && { track: spot.track }),
    ...(item.kind !== 'sound' && { edit }),
  };
}

/**
 * Where the drop is drawn at once. A sound goes to a sound track and a
 * composition to V1 wherever they are let go, and an insert goes to `cut`, the
 * nearest cut. The engine then says where it lands, which adds what this
 * cannot know: a free track, and the sound a movie brings.
 */
export function guessedLanding(
  item: MediaItem, drop: MediaDrop, spot: TrackSpot, cut: number, fps: [number, number],
): TimelineGhost[] {
  const asked = spot.track ?? '';
  const track = item.kind === 'sound' ? (asked.startsWith('A') ? asked : 'A1')
    : item.kind === 'composition' ? 'V1'
    : asked.startsWith('V') ? asked : 'V2';
  const start = track === 'V1' && drop.edit === 'insert' ? cut : spot.film;
  const length = item.frames ?? stillFrames(fps);
  return [{ track, start, end: start + length, label: item.name }];
}

/** The rows the engine says a drop adds, on film frames. `zero` is where the scope's clock starts. */
export function landedGhosts(item: MediaItem, landing: MediaLanding, zero: number): TimelineGhost[] {
  return landing.rows.map(row => ({
    track: row.track, start: row.start + zero, end: row.end + zero, label: item.name,
  }));
}

/**
 * The box a picture let go at `point` would take, in picture pixels: its own
 * size about the pointer. Something without a size shows as the whole frame.
 */
export function pictureBox(item: MediaItem, point: [number, number], film: [number, number]) {
  const positioned = (item.kind === 'movie' || item.kind === 'image') && item.size !== undefined;
  if (!positioned) return { left: 0, top: 0, width: film[0], height: film[1] };
  const [width, height] = item.size!;
  return { left: point[0] - width / 2, top: point[1] - height / 2, width, height };
}
