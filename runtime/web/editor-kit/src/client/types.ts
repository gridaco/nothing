import type { Inspection } from '../timeline/index.ts';

export interface FontReport {
  missingFamilies: { family: string; uses: FontUse[] }[];
}

export interface FontUse {
  file: string;
  line: number;
  column: number;
  element: string;
  weight: number | null;
  substitute: string | null;
}

export interface ViewerDocument {
  /** Revisions can only be compared within the producing native session. */
  sessionId: string;
  revision: number;
  size: [number, number];
  /** The renderer supports only native sampling for this document. */
  nativePictureOnly?: true;
  /** The native host supports auditioning timeline audio at a project frame. */
  supportsAudioSkim?: true;
  /** The native host exposes live stereo master peaks. */
  supportsAudioLevels?: true;
  /** The transport can repeat the whole film at its natural end. */
  supportsLoopPlayback?: true;
  /** The transport accepts an explicit playback range. */
  supportsPlaybackRange?: true;
  /** The native editor accepts a hover target by layer address. */
  supportsAddressedHover?: true;
  /** The shaders that the project links, if it links any. */
  shaders?: ProjectShaders;
  snapshot: Inspection;
  /**
   * The loudness of each sound placement, by its address: peaks from 0 to 255,
   * spread evenly over the frames it plays.
   */
  waveforms: Record<string, number[]>;
  /** Present when this binding grants an editable native session. */
  editable?: true;
}

/** A shader is a program that comes with a project. It runs only with consent. */
export interface ProjectShaders {
  files: string[];
  /** Without this, a picture that needs one fails with the code `shader_refused`. */
  allowed: boolean;
}

export type PictureTarget = { kind: 'native' } | { kind: 'fit'; width: number; height: number };

export interface PictureTargetRequest {
  pictureTarget: PictureTarget;
  pictureTargetGeneration: number;
}

export interface OpeningPictureRequest extends PictureTargetRequest {
  frame: number;
  generation: number;
}

export type RenderPolicy = 'bestEffort' | 'strict';

export interface RenderDiagnostic {
  code: string;
  phase: string;
  message: string;
  source?: { file: string; line?: number; column?: number; element?: string };
  recovery?: string;
}

export interface RenderMetadata {
  painter?: string;
  fidelity: string;
}

export interface RenderResult {
  diagnostics?: RenderDiagnostic[];
  render?: RenderMetadata;
}

export interface RenderDiagnosticRange {
  diagnostic: RenderDiagnostic;
  ranges: [number, number][];
}

export interface Picture extends RenderResult {
  frame: number;
  generation: number;
  revision: number;
  width: number;
  height: number;
  rgba: Uint8Array;
  /** Main-picture sampling identity, independent of revision and playback generation. */
  pictureTargetGeneration?: number;
}

/** A picture of an opening candidate. Only inspection grants an accepted revision. */
export interface OpeningPicture extends RenderResult {
  openingId: number;
  frame: number;
  generation: number;
  pictureTargetGeneration: number;
  width: number;
  height: number;
  rgba: Uint8Array;
}

/** A tentative pose over the accepted revision at the picture time. */
export interface TransformPicture extends Picture {
  sessionId: string;
  gesture: number;
  sequence: number;
  timing?: TransformPictureTiming;
}

/** Optional durations. Composition includes GPU submission and readback. */
export interface TransformPictureTiming {
  setupUs: number;
  composeUs: number;
  submitAndReadbackUs: number;
  /** The client sent its control request and received all RGBA bytes. */
  nativePullMs: number;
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
export type MetadataDocument = ViewerDocument & { change: RevisionChange };

export interface LayerRef {
  occurrence: string;
  layers: number[];
}

export type EditorTarget =
  | ({ kind: 'layer' } & LayerRef)
  | { kind: 'placement'; occurrence: string }
  | { kind: 'track'; scope: string; track: string }
  | { kind: 'marker'; file: string; id: string };

export type MarkerTime =
  | { kind: 'frames'; frame: number }
  | { kind: 'seconds'; numerator: number; denominator: number };

export type MarkerSpan =
  | { kind: 'point'; at: MarkerTime }
  | { kind: 'range'; start: MarkerTime; end: MarkerTime };

export interface TimelineMarker {
  file: string;
  id: string;
  label?: string | null;
  occurrence: string;
  scope: string;
  clip?: string | null;
  projected: boolean;
  visible: boolean;
  span: MarkerSpan;
  /** Positions on the film frame axis. The authored coordinates are in span. */
  start: number;
  end?: number | null;
  exactStart: string;
  exactEnd?: string | null;
}

export function sameEditorTarget(a?: EditorTarget | null, b?: EditorTarget | null) {
  if (!a || !b) return !a && !b;
  if (a.kind === 'track') return b.kind === 'track' && a.scope === b.scope && a.track === b.track;
  if (a.kind === 'marker') return b.kind === 'marker' && a.file === b.file && a.id === b.id;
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
export type HandleKind = 'move' | 'rotate' | 'scale' | 'resizeGeometry' | 'editPivot';
export type ResizeMode = 'scale' | 'geometryAtPlayhead' | 'geometryWholeShot';
export type PointTool = 'pivot' | 'geometryAnchor';

export interface PointControl {
  /** The sampled point in picture pixels, including when editing is unavailable. */
  point: [number, number];
  editable: boolean;
  reason?: string;
}

export interface PointControls {
  pivot?: PointControl;
  geometryAnchor?: PointControl & {
    /** The position within the primitive's unpainted bounds, as fractions. */
    anchor: [number, number];
  };
}

export interface EditorHandle {
  kind: HandleKind;
  /** The side or corner of the layer's box: -1, 0 or 1 on each of its axes. */
  edge: [number, number];
  /** The direction the handle is pulled on screen, in degrees clockwise from the right. */
  angle: number;
}

/** Two affine rows: `x' = a·x + c·y + e` and `y' = b·x + d·y + f` as `[[a, c, e], [b, d, f]]`. */
export type AffineRows = [[number, number, number], [number, number, number]];

/** A move, a turn or a scale in progress. Enough to draw the outline ahead of the engine. */
export interface TransformState {
  /** A session-scoped gesture and the latest tentative pose accepted by the editor. */
  gesture: number;
  sequence: number;
  layer: LayerRef;
  /** The layers sharing the transform when more than one is held. */
  layers?: LayerRef[];
  kind: HandleKind;
  edge: [number, number];
  /** Transform-box pixels to picture pixels when the gesture began, for affine gestures. */
  matrix?: AffineRows;
  /** The pointer when the gesture began, in picture pixels. */
  from: [number, number];
  /** The point a turn goes about, in picture pixels. */
  center: [number, number];
  /** The starting angle in degrees used for Shift rotation increments. */
  rotationStart?: number;
  /** For a scale, the point that stays and the point held, in transform-box pixels. */
  anchor: [number, number];
  held: [number, number];
  /** The center of a symmetric scale, in transform-box pixels. */
  scaleCenter?: [number, number];
  /** The tentative picture-space change since the gesture began. */
  previewMatrix?: AffineRows;
  /** The complete list of values changed at the held frame for this pose. */
  previewValues?: TransformPropertyValues[];
  /** The tile contains stationary alignment guides. */
  hasSnapGuides?: boolean;
  /** Half-open interval of film frames affected by a scoped transform. */
  affectedFrames?: [number, number];
}

export type ViewportPosition = { point: [number, number]; shift?: boolean; alt?: boolean };
type ViewportPick = Pick<ViewportPosition, 'point' | 'alt'> & { pixel: number; deep?: boolean };
type ViewportPress = { pointer: number };
/** Normalized input. `samples` are intermediate positions and modifiers in input order. */
export type ViewportInputEvent =
  | ({ phase: 'down'; time: number; shift?: boolean; skipTextEdit?: boolean } & ViewportPress & ViewportPick)
  | ({ phase: 'move'; travel: number; samples?: ViewportPosition[] } & ViewportPress & ViewportPosition)
  | ({ phase: 'up'; travel: number; time: number; samples?: ViewportPosition[] } & ViewportPress & ViewportPosition)
  | ({ phase: 'cancel' } & ViewportPress)
  | ({ phase: 'hover' } & ViewportPick)
  | { phase: 'leave' };

export type ViewportInput = { op: 'viewportInput'; revision: number; frame: number } & ViewportInputEvent;

type TextPoint = [number, number];
type TextSegment = [TextPoint, TextPoint];
type TextQuad = [TextPoint, TextPoint, TextPoint, TextPoint];

export interface TextEditState {
  session: number;
  /** Changes when the displayed paragraph changes, independently of the caret. */
  sequence: number;
  layer: LayerRef;
  text: string;
  selectedText: string;
  composing: boolean;
  caret: TextSegment;
  selection: TextQuad[];
  preedit: TextSegment[];
  bounds: TextQuad;
  /** The target changed externally. The current draft remains available to copy. */
  detached?: boolean;
  error?: string;
}

export type TextEditAction =
  | { kind: 'insert' | 'paste' | 'cut' | 'compositionUpdate' | 'compositionCommit'; text: string }
  | { kind: 'left' | 'right' | 'wordLeft' | 'wordRight' | 'up' | 'down' | 'lineStart' | 'lineEnd' | 'start' | 'end'; extend: boolean }
  | { kind: 'backspace' | 'delete' | 'deleteWordBackward' | 'deleteWordForward' | 'selectAll' |
      'undo' | 'redo' | 'compositionStart' | 'compositionCancel' };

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
  resizeMode?: ResizeMode;
  pointControls?: PointControls;
  pointTool?: PointTool;
  textEdit?: TextEditState;
  viewportGesture?: { pointer: number; kind: 'pending' | 'transform' | 'marquee'; marqueeOnDrag: boolean; dragThreshold: number };
  /** What the pointer would hold of the selected layer where it last hovered. */
  handle: EditorHandle | null;
  tracks: { scope: string; track: string; enabled: boolean; editable: boolean }[];
  markers?: TimelineMarker[];
  /**
   * The working edit holds something its files do not. Where the session writes as it goes,
   * that includes edits awaiting writeback during a timeline gesture or property run.
   */
  dirty: boolean;
  conflict: boolean;
  /** The session writes each finished edit to its file and takes a change from outside in. Where it does not, `save` writes. */
  autosave?: boolean;
  /** Why the last write did not happen. The next one tries again. */
  unsaved?: string;
  canUndo: boolean;
  canRedo: boolean;
  /** Whether replaying the next history step requires a new parked preview. */
  undoReplacesPreview?: boolean;
  redoReplacesPreview?: boolean;
}

export type EditorCommand =
  | { op: 'getState' }
  | ViewportInput
  | { op: 'beginTextEdit'; revision: number; frame: number; layer?: LayerRef }
  | { op: 'textEditInput'; revision: number; session: number; action: TextEditAction }
  | { op: 'textEditPoint'; revision: number; session: number; sequence?: number; point: TextPoint; extend?: boolean;
      clickCount?: number }
  | { op: 'finishTextEdit'; revision: number; session: number; commit: boolean }
  | { op: 'inspect' }
  | { op: 'clearSelection' }
  | { op: 'seek'; frame: number }
  | { op: 'enterScope'; revision: number; scope: string }
  | { op: 'renameTimeline'; revision: number; name: string; scope?: string }
  | { op: 'addMarker'; revision: number; scope: string; occurrence?: string; markerId?: string; span: MarkerSpan; label?: string }
  | { op: 'setMarker'; revision: number; file: string; markerId: string; span: MarkerSpan; label?: string }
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
  | { op: 'setHover'; revision: number; frame: number; layer: LayerRef }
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
  | { op: 'setResizeMode'; revision: number; mode: ResizeMode }
  | { op: 'setPointTool'; revision: number; tool?: PointTool }
  | { op: 'centerPivot'; revision: number }
  | { op: 'setGeometryAnchor'; revision: number; anchor: [number, number] }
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
  /** An exact translation of the selected layers, in picture pixels. */
  | { op: 'nudgeSelection'; revision: number; frame: number; delta: [number, number] }
  /**
   * What each selected layer has, or what `layer` has: every property of its kind, with the value
   * its file states. A keyed value is read at `frame`, or at the playhead.
   */
  | { op: 'properties'; revision: number; layer?: LayerRef; frame?: number }
  /**
   * Give one property of one layer a value as one edit. A keyed property takes it as a key at
   * `frame`, or at the playhead. With `continues` the edit joins the run of changes to the same
   * property before it, so a number that is dragged leaves one history entry.
   */
  | { op: 'setProperty'; revision: number; layer: LayerRef; property: string; value: PropertyValue; continues?: boolean; frame?: number }
  /** End the run of changes that `setProperty` with `continues` began, so the session writes what it left. */
  | { op: 'endRun'; revision: number }
  /**
   * Switch the keys of one property on or off. Switched on, it takes one key at `frame` with the
   * value it has. Switched off, it keeps the value it has at `frame`, and its keys go.
   */
  | { op: 'setKeyed'; revision: number; layer: LayerRef; property: string; keyed: boolean; frame?: number }
  /** Move the key at `frame` of the film to `to`. A key that stands there is replaced. */
  | { op: 'moveKey'; revision: number; layer: LayerRef; property: string; frame: number; to: number }
  /** Take the key at `frame` of the film away. The last key leaves its value for every frame. */
  | { op: 'removeKey'; revision: number; layer: LayerRef; property: string; frame: number }
  /** Choose how a value leaves the key at `frame` of the film for the next one. */
  | { op: 'setEasing'; revision: number; layer: LayerRef; property: string; frame: number; easing: KeyEasing }
  /** The compositions, the artwork and the media under the opened folder. */
  | { op: 'listMedia' }
  /** Make files from outside the film placeable. Each is copied beside the film, or with `link` named where it is. */
  | { op: 'importMedia'; files: string[]; link?: boolean }
  /** What a drop would add and where, without changing anything. */
  | ({ op: 'landMedia'; revision: number } & MediaDrop)
  /** Bring one thing into the film as one edit, and select what was added. */
  | ({ op: 'placeMedia'; revision: number } & MediaDrop)
  /**
   * Take clips and layers out as one edit: `targets`, or the selection. With `close` the film
   * after a removed shot moves up to it. With `attached`, what starts under a removed shot goes too.
   */
  | { op: 'remove'; revision: number; targets?: EditorTarget[]; close?: boolean; attached?: boolean }
  | { op: 'undo'; revision: number }
  | { op: 'redo'; revision: number }
  | { op: 'save'; revision: number }
  | { op: 'reload'; revision: number; discardChanges?: boolean }
  | { op: 'render'; revision: number; frame: number; points?: [number, number][] };

export type PropertyType = 'number' | 'pair' | 'colour' | 'text' | 'choice';

/** A number, two numbers, a colour as `#rrggbb` or `#rrggbbaa`, or a text or a choice as a string. */
export type PropertyValue = number | [number, number] | string;

/** An easing by a name the `properties` reply lists, or a curve of one's own as `cubic-bezier` of CSS. */
export type KeyEasing = string | { cubic: [number, number, number, number] };

/** One key of a keyed value. */
export interface PropertyKey {
  /** The frame of the film at which this use of the layer shows the key. It may lie outside the film. */
  frame: number;
  value: PropertyValue;
  /** How the value leaves for the next key. */
  easing: KeyEasing;
}

/**
 * One property of a layer: what it is and what the layer's file states of it. A host draws a
 * field for the `type` and needs to know nothing of the layer's kind or of how a file writes it.
 */
export interface LayerProperty {
  name: string;
  /** The part of a pane it is listed under, such as `transform`. A group's properties come together. */
  group: string;
  type: PropertyType;
  /**
   * `written` where the file states the value and `default` where it states none. `keyed` where
   * it changes over time: the value is the one at the frame asked for, and setting it sets a key
   * there. `held` where it cannot be read or set, which has no value.
   */
  state: 'written' | 'default' | 'keyed' | 'held';
  value?: PropertyValue;
  /** The keys of a keyed value, in the order of their frames. */
  keys?: PropertyKey[];
  /** Address of the key whose easing the requested frame samples, when editable. */
  outgoingKeyFrame?: number;
  /** Why a held value is held. */
  reason?: string;
  default: PropertyValue;
  /** The least and the most a number, or either number of a pair, may be. */
  range?: [number, number];
  /** What a number counts: `px` or `deg`. A factor has none. */
  unit?: string;
  /** The words of a choice. */
  choices?: string[];
  /** A text that may run over several lines. */
  lines?: boolean;
  /** The canvas can edit this property at the requested frame. */
  canvasEditable?: boolean;
  keyable: boolean;
}

export interface LayerProperties {
  layer: LayerRef;
  kind: string;
  properties: LayerProperty[];
}

/** What `properties` answers. */
export interface PropertyList {
  /** The frame of the film the values are read at. */
  frame: number;
  /** The easings a key may be given by name. */
  easings: string[];
  layers: LayerProperties[];
}

export type MediaKind = 'composition' | 'artwork' | 'movie' | 'image' | 'sound';

/** One thing a film can place. */
export interface MediaItem {
  /** Its path from the opened folder, as a row of the opened index names it. */
  source: string;
  name: string;
  kind: MediaKind;
  /** The length of a movie, a sound or a composition in frames of the film. */
  frames?: number;
  /** The size of a movie or an image in pixels. */
  size?: [number, number];
  /** Whether a movie carries sound. */
  sound: boolean;
}

/** How a new shot meets the shots already on V1. */
export type PictureEdit = 'insert' | 'overwrite';

/** What is brought in and where it was let go. */
export interface MediaDrop {
  source: string;
  /** The composition whose index takes the rows. The scope the editor shows where left out. */
  scope?: string;
  /** A frame on the clock of that index. */
  frame: number;
  /** The track it was let go over. Without one it was let go over the picture. */
  track?: string;
  edit?: PictureEdit;
  /** Where in the picture the middle of a new layer goes. */
  point?: [number, number];
  length?: number;
}

/** A row a drop adds, as it lands. */
export interface LandedRow { occurrence: string; track: string; start: number; end: number }

export interface MediaLanding {
  rows: LandedRow[];
  /** The artwork file the drop writes for a picture that no row places yet. */
  creates?: string;
}

export interface TransformPropertyValues {
  layer: LayerRef;
  values: Record<string, PropertyValue>;
}

/** Feedback from a recognized editor action, scoped to its reply. */
export interface EditorFeedback {
  kind: 'rejection';
  /** Stable reason for hosts that need to handle the rejection. */
  code: string;
  /** A message suitable for presenting directly to the user. */
  message: string;
}

export interface EditorEditResult {
  state: EditorState;
  change: RevisionChange | null;
  /** The editor received the input and refused the requested action. */
  feedback?: EditorFeedback;
  /** Values from the exact terminal sample of an accepted transform. */
  transformValues?: TransformPropertyValues[];
  /** What a drop added. */
  placed?: MediaLanding;
  /** What a person should be told: an edit that was dropped because the film changed outside under it. */
  notice?: string;
}

type ResultForEditorOp<Op extends EditorCommand['op']> =
  Op extends 'inspect' ? Inspection :
  Op extends 'hitTest' ? { hits: LayerRef[]; indeterminate: boolean; obstruction?: LayerRef; fallbackPlacement?: string } :
  Op extends 'layerGeometry' ? LayerGeometry :
  Op extends 'handleAt' ? { handle: EditorHandle | null } :
  Op extends 'properties' ? PropertyList :
  Op extends 'listMedia' ? { items: MediaItem[] } :
  Op extends 'importMedia' ? { sources: string[] } :
  Op extends 'landMedia' ? MediaLanding :
  Op extends 'renameTimeline' | 'addMarker' | 'setMarker' | 'setTrackEnabled' | 'movePlacement' | 'updatePlacementMove' | 'cancelPlacementMove' |
    'updateTransform' | 'finishTransform' | 'cancelTransform' | 'transformLayer' | 'nudgeSelection' | 'viewportInput' | 'setProperty' | 'setKeyed' | 'moveKey' | 'removeKey' |
    'setEasing' | 'placeMedia' | 'remove' | 'undo' | 'redo' | 'reload' | 'centerPivot' | 'setGeometryAnchor' |
    'beginTextEdit' | 'textEditInput' | 'textEditPoint' | 'finishTextEdit' ? EditorEditResult :
  Op extends 'render' ? { revision: number; frame: number; size: [number, number]; pixels: number[][] } :
  EditorState;

export type EditorResult<C extends EditorCommand> = ResultForEditorOp<C['op']>;

export type EditorReply<C extends EditorCommand = EditorCommand> =
  | { result: EditorResult<C>; transition?: ReopenedDocument; metadata?: MetadataDocument }
  | { error: { code: string; message: string; diagnostics?: RenderDiagnostic[] } };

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
/** The gesture pose sampled into a HUD tile, at the requested picture time. */
export interface HudTransform {
  gesture: number;
  sequence: number;
  matrix: AffineRows;
}
/** A `hudVersion` below zero answers a request for a picture that an edit has since replaced. */
export interface HudSample { hudVersion: number; transform?: HudTransform; tile: HudTile | null }

/** A picture of one item of the media list at one of its frames. */
export interface MediaPicture extends RenderResult {
  /** The frame shown, held to the item's last. */
  frame: number;
  frames: number;
  width: number;
  height: number;
  rgba: Uint8Array;
}

export type PlaybackSample = {
  picture: Picture | null;
  playing: boolean;
  /** The run reached the film's natural end on this pictureless, stopped reply. */
  ended?: true;
};

export interface ExportReport {
  frames: number;
  audio_sample_frames: number;
  audio_sample_rate: number;
  rgba_sha256: string;
  diagnostics?: RenderDiagnosticRange[];
  painter?: string;
}

export type ExportStatus =
  | { state: 'idle' | 'cancelled' }
  | { state: 'running' | 'cancelling'; rendered: number; frames: number }
  | { state: 'completed'; path: string; report: ExportReport }
  | { state: 'failed'; error: string; diagnostics?: RenderDiagnosticRange[] };

export type AudioSkimRequest =
  | { frame: number; sequence: number; revision: number }
  | { frame: null; sequence: number; revision?: never };

/** Operations available to a renderer for the project granted by its parent window. */
export interface ViewerBridge {
  /** Start the opening attempt and request an early picture before the first inspection. */
  openingPicture?(request: OpeningPictureRequest): Promise<OpeningPicture | null>;
  /** Disk inputs have settled. Only a successful reopen advances the revision. */
  onProjectChange?(listener: () => void): () => void;
  inspect(): Promise<ViewerDocument>;
  /** Read the accepted document without opening a new session. */
  inspectCurrent?(): Promise<ViewerDocument | undefined>;
  /** Release the active session. The host may keep the underlying project grant. */
  close?(): Promise<void>;
  /**
   * While something moves, `draft` permits a picture that is painted in fewer passes.
   * Its `render.fidelity` is `draft`. Without it the picture is finished.
   */
  seek(frame: number, generation: number, previewOnly?: boolean, target?: PictureTargetRequest, draft?: boolean): Promise<Picture>;
  /** End the hover in this transport generation while retaining the parked picture. */
  clearSkim?(generation: number): Promise<void>;
  /** Replace or stop the current timeline audio cue, independently of picture requests. */
  audition?(request: AudioSkimRequest): Promise<void>;
  /** Read and clear the L/R sample peaks accumulated since the last read, as linear full-scale amplitudes. */
  audioLevels?(): Promise<[number, number]>;
  /** Change sampling in place. A superseded update returns undefined. */
  setPictureTarget?(target: PictureTargetRequest): Promise<Picture | null | undefined>;
  /** Optionally sample a single occurrence at its project frame. */
  thumbnail(frame: number, generation: number, placement?: string): Promise<Picture | null>;
  /** Set the loop preference on the named session and return the accepted value. */
  setLoopPlayback?(enabled: boolean, sessionId: string): Promise<boolean>;
  /** A supplied range is half-open and expressed in project frames. With `draft`, the pictures may be drafts. */
  play(frame: number, generation: number, target?: PictureTargetRequest, range?: readonly [number, number], draft?: boolean): Promise<void>;
  next(generation: number): Promise<PlaybackSample>;
  presented(frame: number, generation: number): Promise<void>;
  pause(generation: number): Promise<void>;
  reopen(frame?: number): Promise<ReopenedDocument>;
  editor?<C extends EditorCommand>(command: C): Promise<EditorReply<C>>;
  /**
   * The next available tentative picture, or null once superseded. The viewer needs it for canvas text editing.
   * With `draft` it may be one. To finish it, ask again with the `after` before it and without `draft`.
   */
  editorPreview?(revision: number, frame: number, gesture: number, after: number, measure?: boolean, draft?: boolean): Promise<TransformPicture | null>;
  hud?(revision: number, frame: number, view?: HudView): Promise<HudSample>;
  /** Where a file dragged in from outside the window is on disk. Empty where it has no path. */
  pathForFile?(file: File): string;
  /** A picture of an item of the media list, at most `width` pixels wide. Null for a sound. */
  mediaPicture?(source: string, frame: number, width: number): Promise<MediaPicture | null>;
}
