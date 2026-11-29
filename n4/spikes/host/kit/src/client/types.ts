import type { Inspection } from '../timeline/index.ts';

export interface ViewerDocument {
  /** Revisions can only be compared within the producing native session. */
  sessionId: string;
  revision: number;
  size: [number, number];
  snapshot: Inspection;
  /**
   * The loudness of each sound placement, by its address: peaks from 0 to 255,
   * spread evenly over the frames it plays.
   */
  waveforms: Record<string, number[]>;
  /** Present when this binding grants an editable native session. */
  editable?: true;
}

export interface Picture {
  frame: number;
  generation: number;
  revision: number;
  width: number;
  height: number;
  rgba: Uint8Array;
}

/** Sorted, disjoint, half-open intervals in project frames. */
export type OutputDamage = { kind: 'none' | 'all' } | { kind: 'ranges'; ranges: [number, number][] };

/** A placement in the newly accepted inspection and half-open project-frame intervals. */
export interface OccurrenceRanges {
  path: string;
  ranges: [number, number][];
}

export type TimelineChange =
  | { kind: 'known'; occurrences: OccurrenceRanges[]; thumbnails: OccurrenceRanges[] }
  | { kind: 'unknown' };

/** Outputs which may differ between two accepted revisions. */
export interface RevisionChange {
  fromRevision: number;
  toRevision: number;
  damage: { picture: OutputDamage; audio: OutputDamage };
  /** Directly affected rows and the isolated samples that can require regeneration. */
  timeline: TimelineChange;
}

export type ReopenedDocument = ViewerDocument & { parked: Picture; change: RevisionChange };

export interface LayerRef {
  occurrence: string;
  layers: number[];
}

export type EditorTarget =
  | ({ kind: 'layer' } & LayerRef)
  | { kind: 'placement'; occurrence: string }
  | { kind: 'track'; scope: string; track: string };

export function sameEditorTarget(a?: EditorTarget | null, b?: EditorTarget | null) {
  if (!a || !b) return !a && !b;
  if (a.kind === 'track') return b.kind === 'track' && a.scope === b.scope && a.track === b.track;
  if (a.kind === 'placement') return b.kind === 'placement' && a.occurrence === b.occurrence;
  return b.kind === 'layer' && a.occurrence === b.occurrence &&
    a.layers.length === b.layers.length && a.layers.every((value, index) => value === b.layers[index]);
}

export interface LayerGeometry {
  target: LayerRef;
  visibility: 'visible' | 'disabled' | 'inactive' | 'empty' | 'indeterminate';
  localFrame?: number;
  localBounds?: [number, number, number, number];
  localToComposition?: [[number, number, number], [number, number, number]];
  compositionQuad?: [[number, number], [number, number], [number, number], [number, number]];
  clips?: Array<{
    localToComposition: [[number, number, number], [number, number, number]];
    maskBounds?: [number, number, number, number];
    wipeRight?: number;
    empty: boolean;
  }>;
  /** What the engine draws to point the layer out, in picture pixels. */
  outline?: {
    /** The layer's box where masks and wipes above it leave it showing. */
    showing: [number, number][];
    /** What says which kind of layer it is: the baselines of text, the edge of a vector shape. */
    marks?: Array<
      | { kind: 'contour'; d: string }
      | { kind: 'baseline'; from: [number, number]; to: [number, number] }
    >;
  };
}

/**
 * An overlay or a sound slides to a start, on `track` or where its own is taken on
 * the nearest free one. A shot takes a position among the shots. A trimmed end takes
 * an end, a trimmed start a start, and a rolled cut the frame it moves to.
 */
export type PlacementDestination =
  | { start: number; track?: string; index?: never; end?: never }
  | { index: number; start?: never; end?: never; track?: never }
  | { end: number; start?: never; index?: never; track?: never };
/** The side of a placement an edit holds. */
export type PlacementEdge = 'start' | 'end';
/**
 * What dragging an edge does to the rest of the film. A plain trim moves that
 * edge alone. A ripple moves the film after a shot with it. A roll moves the cut
 * between two touching shots.
 */
export type TrimMode = 'trim' | 'ripple' | 'roll';

/** What a pointer holds of a layer: the layer itself, a side or corner of its box, or a turn. */
export type HandleKind = 'move' | 'rotate' | 'scale';

export interface EditorHandle {
  kind: HandleKind;
  /** The side or corner of the layer's box: -1, 0 or 1 on each of its axes. */
  edge: [number, number];
  /** The direction the handle is pulled on screen, in degrees clockwise from the right. */
  angle: number;
}

/** Two affine rows: `x' = a·x + c·y + e` and `y' = b·x + d·y + f` as `[[a, c, e], [b, d, f]]`. */
export type AffineRows = [[number, number, number], [number, number, number]];

/** A move, a turn or a scale of a layer in progress. Enough to draw the outline ahead of the engine. */
export interface TransformState {
  layer: LayerRef;
  kind: HandleKind;
  edge: [number, number];
  /** Layer pixels to picture pixels when the gesture began. */
  matrix: AffineRows;
  /** The pointer when the gesture began, in picture pixels. */
  from: [number, number];
  /** The point a turn goes about, in picture pixels. */
  center: [number, number];
  /** For a scale, the point that stays and the point held, in layer pixels. */
  anchor: [number, number];
  held: [number, number];
}

export interface EditorState {
  sessionId: string;
  revision: number;
  hudVersion: number;
  frame: number;
  scope: string;
  selection: EditorTarget | null;
  selections: EditorTarget[];
  selectionSource: { file: string; layers: number[] } | null;
  hud: LayerGeometry | null;
  marquee: [number, number, number, number] | null;
  hover: LayerRef | null;
  /** A slide in progress, in frames of the scope enclosing the placement. */
  placementMove: {
    /** A slide and a trim count frames of the enclosing scope. A reorder counts positions among its shots. */
    kind: 'slide' | 'reorder' | TrimMode;
    /** The edge a trim, a ripple or a roll holds. */
    edge?: PlacementEdge;
    occurrence: string;
    /** The track it is on now. A slide can land on another track of its kind. */
    track: string;
    from: number;
    range: [number, number];
  } | null;
  transform: TransformState | null;
  /** What the pointer would hold of the selected layer where it last hovered. */
  handle: EditorHandle | null;
  tracks: { scope: string; track: string; enabled: boolean; editable: boolean }[];
  dirty: boolean;
  conflict: boolean;
  canUndo: boolean;
  canRedo: boolean;
}

export type EditorCommand =
  | { op: 'getState' }
  | { op: 'inspect' }
  | { op: 'clearSelection' }
  | { op: 'seek'; frame: number }
  | { op: 'enterScope'; revision: number; scope: string }
  /**
   * `pixel` is the size of one screen pixel in picture pixels. A command that carries it
   * comes from a pointer, and the engine lets a near miss pick a slender layer.
   */
  | { op: 'hitTest'; revision: number; frame: number; point: [number, number]; pixel?: number }
  | { op: 'selectAt'; revision: number; frame: number; point: [number, number]; pixel?: number }
  | { op: 'beginMarquee'; revision: number; frame: number; point: [number, number]; threshold?: number; pixel?: number }
  | { op: 'updateMarquee'; revision: number; point: [number, number] }
  | { op: 'finishMarquee'; revision: number; point: [number, number] }
  | { op: 'cancelMarquee'; revision: number }
  | { op: 'hoverAt'; revision: number; frame: number; point: [number, number]; pixel?: number }
  | { op: 'clearHover'; revision: number }
  | { op: 'layerGeometry'; revision: number; frame: number; layer: LayerRef }
  | { op: 'select'; revision: number; target: EditorTarget }
  /** Several at once, the primary first. An empty list clears the selection. */
  | { op: 'select'; revision: number; targets: EditorTarget[] }
  | { op: 'setTrackEnabled'; revision: number; scope: string; track: string; enabled: boolean }
  | ({ op: 'movePlacement'; revision: number; occurrence: string; edge?: PlacementEdge; mode?: TrimMode } & PlacementDestination)
  | { op: 'beginPlacementMove'; revision: number; occurrence: string; edge?: PlacementEdge; mode?: TrimMode }
  | ({ op: 'updatePlacementMove'; revision: number } & PlacementDestination)
  | { op: 'finishPlacementMove'; revision: number }
  | { op: 'cancelPlacementMove'; revision: number }
  | { op: 'handleAt'; revision: number; frame: number; point: [number, number]; pixel?: number }
  /**
   * Hold what is under the pointer: a handle of the selected layer, or the layer
   * under the pointer, which is selected. Where nothing can be held the state has no `transform`.
   */
  | { op: 'beginTransform'; revision: number; frame: number; point: [number, number]; pixel?: number }
  /** With `constrain`, a move keeps to one axis, a turn stops on every fifteenth degree and a corner keeps its shape. */
  | { op: 'updateTransform'; revision: number; point: [number, number]; constrain?: boolean }
  | { op: 'finishTransform'; revision: number }
  | { op: 'cancelTransform'; revision: number }
  /** A change in the pixels of the picture, applied to one layer as one edit. */
  | { op: 'transformLayer'; revision: number; frame: number; layer: LayerRef; matrix: AffineRows }
  | { op: 'undo'; revision: number }
  | { op: 'redo'; revision: number }
  | { op: 'save'; revision: number }
  | { op: 'reload'; revision: number; discardChanges?: boolean }
  | { op: 'render'; revision: number; frame: number; points?: [number, number][] };

export interface EditorEditResult {
  state: EditorState;
  change: RevisionChange | null;
}

type ResultForEditorOp<Op extends EditorCommand['op']> =
  Op extends 'inspect' ? Inspection :
  Op extends 'hitTest' ? { hits: LayerRef[]; indeterminate: boolean; obstruction?: LayerRef; fallbackPlacement?: string } :
  Op extends 'layerGeometry' ? LayerGeometry :
  Op extends 'handleAt' ? { handle: EditorHandle | null } :
  Op extends 'setTrackEnabled' | 'movePlacement' | 'updatePlacementMove' | 'cancelPlacementMove' |
    'updateTransform' | 'cancelTransform' | 'transformLayer' | 'undo' | 'redo' | 'reload' ? EditorEditResult :
  Op extends 'render' ? { revision: number; frame: number; size: [number, number]; pixels: number[][] } :
  EditorState;

export type EditorResult<C extends EditorCommand> = ResultForEditorOp<C['op']>;

export type EditorReply<C extends EditorCommand = EditorCommand> =
  | { result: EditorResult<C>; transition?: ReopenedDocument }
  | { error: { code: string; message: string } };

/**
 * Where a host shows the picture on its own surface, in the pixels of that
 * surface. The engine draws an outline for this view, so a line keeps its
 * width at every zoom.
 */
export interface HudView {
  /** Surface pixels for one picture pixel. */
  scale: number;
  /** Where the picture's corner lands on the surface. */
  origin: [number, number];
  /** The surface in pixels. A tile never leaves it. */
  size: [number, number];
  /** Surface pixels for one point of line width: two on a dense display. */
  density: number;
}

/** An already rasterized, transparent region of the view it was asked for, or of the picture without one. */
export type HudTile = Picture & { x: number; y: number };
/** A `hudVersion` below zero answers a request for a picture that an edit has since replaced. */
export interface HudSample { hudVersion: number; tile: HudTile | null }

export type PlaybackSample = { picture: Picture | null; playing: boolean };

export interface ExportReport {
  frames: number;
  audio_sample_frames: number;
  audio_sample_rate: number;
  rgba_sha256: string;
}

export type ExportStatus =
  | { state: 'idle' | 'cancelled' }
  | { state: 'running' | 'cancelling'; rendered: number; frames: number }
  | { state: 'completed'; path: string; report: ExportReport }
  | { state: 'failed'; error: string };

/** Operations available to a renderer for the project granted by its parent window. */
export interface ViewerBridge {
  /** Disk inputs have settled. Only a successful reopen advances the revision. */
  onProjectChange?(listener: () => void): () => void;
  inspect(): Promise<ViewerDocument>;
  seek(frame: number, generation: number, previewOnly?: boolean): Promise<Picture>;
  /** Optionally sample a single occurrence at its project frame. */
  thumbnail(frame: number, generation: number, placement?: string): Promise<Picture | null>;
  play(frame: number, generation: number): Promise<void>;
  next(generation: number): Promise<PlaybackSample>;
  presented(frame: number, generation: number): Promise<void>;
  pause(generation: number): Promise<void>;
  reopen(frame?: number): Promise<ReopenedDocument>;
  editor?<C extends EditorCommand>(command: C): Promise<EditorReply<C>>;
  hud?(revision: number, frame: number, view?: HudView): Promise<HudSample>;
}
