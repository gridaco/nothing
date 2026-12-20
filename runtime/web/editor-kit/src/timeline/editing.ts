import type { TrimMode } from '../client/types.ts';

/** Maps shot gestures and media edits onto the engine's editing commands. */
export interface EditingModel {
  /** Dragging one end of a shot. */
  shotEdge: 'trim' | 'ripple';
  /** The same with Option or Alt held. */
  shotEdgeAlternate: 'trim' | 'ripple';
  /** Dragging the centre of a cut between two touching shots. Without it the centre belongs to the edges. */
  cut?: 'roll';
  /** Dropping media on V1. */
  drop: 'insert' | 'overwrite';
  /** The same with Option or Alt held. */
  dropAlternate: 'insert' | 'overwrite';
  /** What Delete does to a shot. */
  remove: RemoveChoice;
  /** The same with Shift or the alternate key held. */
  removeAlternate: RemoveChoice;
}

/** A close fills the gap. Attached removal includes overlays and sound that start under the shot. */
export interface RemoveChoice { close: boolean; attached: boolean }

export const magneticEditing: EditingModel = {
  shotEdge: 'ripple', shotEdgeAlternate: 'trim', cut: 'roll', drop: 'insert', dropAlternate: 'overwrite',
  remove: { close: true, attached: true }, removeAlternate: { close: false, attached: false },
};

export const trackEditing: EditingModel = {
  shotEdge: 'trim', shotEdgeAlternate: 'ripple', cut: 'roll', drop: 'overwrite', dropAlternate: 'insert',
  remove: { close: false, attached: false }, removeAlternate: { close: true, attached: false },
};

export function edgeMode(editing: EditingModel, track: string, alternate: boolean, cut?: boolean): TrimMode {
  if (track !== 'V1') return 'trim';
  if (cut && editing.cut) return editing.cut;
  return alternate ? editing.shotEdgeAlternate : editing.shotEdge;
}
