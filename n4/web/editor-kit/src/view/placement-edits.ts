import type { EditorCommand, EditorState, PlacementDestination } from '../client/types.ts';
import type { Placement, TimelineEditorActions } from '../timeline/index.ts';
import type { OwnSlide } from './timeline.ts';

type PlacementActions = Pick<TimelineEditorActions,
  'beginPlacementMove' | 'updatePlacementMove' | 'finishPlacementMove' | 'cancelPlacementMove'>;
type PlacementCommand = Extract<EditorCommand, {
  op: 'beginPlacementMove' | 'updatePlacementMove' | 'finishPlacementMove' | 'cancelPlacementMove';
}>;

/** A clip's accepted address changes as it moves. Keep the gesture's identity across those changes. */
export interface PlacementEdit {
  path: string;
  readonly origin: string;
}

/** Forward one live update at a time, with the latest pending destination held for release. */
export function createPlacementEdits(
  run: (command: (revision: number) => PlacementCommand | undefined, changesPicture?: boolean) => Promise<void>,
  hasGesture: () => boolean,
  onActiveChange: (active: boolean) => void,
  onError: (error: unknown) => void,
) {
  type Gesture = PlacementEdit & { waiting?: PlacementDestination; sending: boolean };
  let active: Gesture | undefined;

  function update(gesture: Gesture, to: PlacementDestination) {
    return run(revision => active === gesture && hasGesture()
      ? { op: 'updatePlacementMove', revision, ...to } : undefined, true).catch(onError);
  }

  function pump(gesture: Gesture) {
    if (active !== gesture || gesture.sending || gesture.waiting === undefined) return;
    const to = gesture.waiting;
    gesture.waiting = undefined;
    gesture.sending = true;
    void update(gesture, to).finally(() => {
      gesture.sending = false;
      pump(gesture);
    });
  }

  function settle(commit: boolean) {
    const gesture = active;
    if (!gesture) return;
    const to = gesture.waiting;
    gesture.waiting = undefined;
    if (commit && to !== undefined) void update(gesture, to);
    const op = commit ? 'finishPlacementMove' : 'cancelPlacementMove';
    return run(revision => active === gesture && hasGesture() ? { op, revision } : undefined, !commit)
      .catch(onError).finally(() => {
        if (active !== gesture) return;
        active = undefined;
        onActiveChange(false);
      });
  }

  const actions: PlacementActions = {
    beginPlacementMove(occurrence, edge, mode) {
      active = { path: occurrence, origin: occurrence, sending: false };
      onActiveChange(true);
      void run(revision => ({ op: 'beginPlacementMove', revision, occurrence, ...(edge && { edge, mode }) }))
        .catch(onError);
    },
    updatePlacementMove(to) {
      if (!active) return;
      active.waiting = to;
      pump(active);
    },
    finishPlacementMove: () => settle(true),
    cancelPlacementMove: () => settle(false),
  };
  return {
    actions,
    get active(): PlacementEdit | undefined { return active; },
  };
}

/** Carry isolated filmstrips to the new clip addresses after an accepted step. */
export function carryFilmstrips(
  before: Placement[], after: Placement[], from: string, to: string, move?: EditorState['placementMove'],
): OwnSlide {
  // Start trims and rolls leave each retained picture on its film frame.
  const still = move?.kind === 'roll' || (move?.kind === 'trim' && move.edge === 'start');
  const pair = (old?: Placement, now?: Placement) => old && now && old.path !== now.path
    ? [{ from: old.path, to: now.path, delta: still ? 0 : now.project[0] - old.project[0] }] : [];
  const lane = (scope: Placement[], track: string, held: string) =>
    scope.filter(placement => placement.track === track && placement.path !== held);
  const tracks = [...new Set(before.map(placement => placement.track))];
  return { moved: [
    ...pair(before.find(placement => placement.path === from), after.find(placement => placement.path === to)),
    // Other clips keep their relative order. A lane that gained or lost a
    // clip has no unambiguous counterpart for each position.
    ...tracks.flatMap(track => {
      const was = lane(before, track, from), now = lane(after, track, to);
      return was.length === now.length ? was.flatMap((old, index) => pair(old, now[index])) : [];
    }),
  ] };
}
