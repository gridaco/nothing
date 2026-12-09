import type { EditorState, EditorTarget, FontReport, MarkerSpan, PlacementDestination, PlacementEdge, RevisionChange, TimelineMarker, TrimMode } from '../client/types.ts';
import { sameEditorTarget } from '../client/types.ts';
import { edgeMode, magneticEditing, type EditingModel } from './editing.ts';
import { drawnStarts, landingTrack, placementAtPointer, pressPlacement, reorderStart, rippledStart, type PlacementDrag } from './placement.ts';
import { playheadInView, snapDistance, snapToTimeline, type SnapTarget } from './snap.ts';
import type { TimelineTimeUnit } from './time.ts';

export { magneticEditing, trackEditing, type EditingModel, type RemoveChoice } from './editing.ts';

export { formatElapsedTime, formatTimelineTime, parseTimelineTime, timelineTicks, type TimelineTimeUnit } from './time.ts';

// The structural subset of the Rust Inspection document used by the timeline.
export type FrameRange = [number, number];
export interface Inspection {
  name: string;
  duration: number;
  fps: [number, number];
  fontReport: FontReport;
  placements: Placement[];
  markerOccurrences?: TimelineMarker[];
  /** A placed composition is a definition too: it has a length and rows on its own clock. */
  definitions: Record<string, {
    file?: string; source?: string; layers: Layer[]; duration?: number; sourceDuration?: number; rows?: Placement[];
  }>;
}
export interface Placement {
  path: string;
  name: string;
  track: string;
  local: FrameRange;
  project: FrameRange;
  /** The frame of the definition's own clock shown at the placement's first frame. */
  in?: number;
  enabled?: boolean;
  definition?: string;
  children?: Placement[];
}
export interface Layer {
  name: string;
  kind: string;
  authoredPath?: number[];
  start: number;
  end: number | null;
  children: Layer[];
  tracks: { name: string; keys: { frame: number; value: number }[] }[];
}
export interface SeekIntent {
  /** The parked project frame. It stays fixed while previewing unused source time. */
  frame: number;
  phase: 'scrub' | 'exact';
  source?: SourceSample;
}
export interface SourceSample {
  source: string;
  frame: number;
}
export interface TimelineEditorActions {
  /** One target, or the clips a marquee covered with the primary first. An empty list clears. */
  select(target: EditorTarget | EditorTarget[]): void;
  enterScope(scope: string): void;
  setTrackEnabled(scope: string, track: string, enabled: boolean): void;
  addMarker?(scope: string, occurrence: string | undefined, span: MarkerSpan, label?: string): Promise<void>;
  setMarker?(marker: TimelineMarker, span: MarkerSpan, label?: string): Promise<void>;
  /** Start a slide, a V1 reorder, or an edge edit in the enclosing scope. */
  beginPlacementMove(occurrence: string, edge?: PlacementEdge, mode?: TrimMode): void;
  updatePlacementMove(to: PlacementDestination): void;
  /** Settles once the engine holds the final position, so the clip can stop following the pointer. */
  finishPlacementMove(): void | Promise<void>;
  cancelPlacementMove(): void | Promise<void>;
  /**
   * Move a key of a layer's property from one frame of the film to another. Settles once the
   * timeline has been given the keys the move left, so the mark can stop following the pointer.
   */
  moveKey?(layer: KeyedLayer['layer'], property: string, frame: number, to: number): void | Promise<void>;
}
/** The keys of one layer that the editor can move, by property, on the frames of the film. */
export interface KeyedLayer {
  layer: { occurrence: string; layers: number[] };
  properties: { name: string; label: string; frames: number[] }[];
}
/** One key by where it is. */
export interface KeyAddress {
  layer: KeyedLayer['layer'];
  property: string;
  frame: number;
}
export interface Clip {
  placement: Placement;
  /** An authored clip outside this use, drawn without an editable occurrence or filmstrip. */
  reference?: true;
  /** The kind of editable source the clip places, when known. */
  sourceKind?: 'composition' | 'scene';
  x: number;
  right: number;
  /** The clip continues beyond the left or right edge of the plot. */
  clippedStart?: true;
  clippedEnd?: true;
  changedRanges: FrameRange[];
  selected?: boolean;
  /** Frames between where a moving clip is drawn and where the accepted revision has it. */
  shift?: number;
  /** The clip in the hand. It is drawn over the clips that make room for it. */
  lifted?: boolean;
  /** The visible edge currently held by the trim gesture. */
  trimEdge?: PlacementEdge;
  /** Frames a trimmed clip is drawn longer or shorter than the accepted revision has it. */
  grow?: number;
  /** Frames the start of a trimmed clip is drawn later or earlier. Its pictures stay on their frames. */
  front?: number;
}
export interface KeyMark {
  frame: number;
  value: number;
  x: number;
  /** The property a key belongs to, where the editor can move the key. */
  property?: string;
  /** The frame the mark is drawn at while its key is in the hand. */
  at?: number;
  /** The key a press last held. */
  held?: boolean;
  /** Part of the keyframe marquee selection. */
  selected?: boolean;
}
export interface Row {
  id: string;
  kind: 'lane' | 'layer' | 'property';
  label: string;
  depth: number;
  top: number;
  height: number;
  expandable: boolean;
  expanded: boolean;
  clips: Clip[];
  keys: KeyMark[];
  range?: FrameRange;
  selected?: boolean;
  target?: EditorTarget;
  track?: EditorState['tracks'][number];
}

export interface TimelineRow {
  readonly id: string;
  readonly parentId: string | null;
  readonly kind: Row['kind'];
  readonly label: string;
  readonly depth: number;
  /** CSS pixels from the start of the row area, before scrolling. */
  readonly top: number;
  readonly height: number;
  readonly expandable: boolean;
  readonly expanded: boolean;
  readonly selected: boolean;
  readonly target?: EditorTarget;
  readonly track?: Readonly<EditorState['tracks'][number]>;
  /** Layer bounds on the film clock, clipped to the active scope. */
  readonly range?: readonly [number, number];
  readonly clips: readonly {
    readonly occurrence: string;
    readonly name: string;
    readonly reference?: true;
    readonly sourceKind?: Clip['sourceKind'];
    /** Shown half-open range in project frames, including during an edit. */
    readonly range: readonly [number, number];
    readonly changedRanges: readonly (readonly [number, number])[];
    readonly selected: boolean;
  }[];
  readonly keys: readonly Readonly<Omit<KeyMark, 'x' | 'value'>>[];
}

export interface TimelineRowLayout {
  /** Identity of the active scope. Row IDs are local to this scope. */
  readonly scope: string;
  /** Current expanded rows in display order, including rows outside the viewport. */
  readonly rows: readonly TimelineRow[];
  readonly rulerHeight: number;
  readonly scrollTop: number;
  readonly contentHeight: number;
  /** Visible height below the ruler in CSS pixels. */
  readonly viewportHeight: number;
}

type ProjectedClip = Omit<Clip, 'x' | 'right'> & { range: FrameRange };
type ProjectedKey = Omit<KeyMark, 'x'>;
type ProjectedRow = Omit<Row, 'clips' | 'keys'> & {
  parentId: string | null;
  clips: ProjectedClip[];
  keys: ProjectedKey[];
};
type ProjectedSnapTarget = SnapTarget & { occurrence?: string; row?: string; visible: boolean };
/** Pointer distance inside a clip's end that grabs the edge. */
export const edgeGrip = 6;
/** Pointer distance from a cut between two touching shots that grabs the cut itself. */
export const cutGrip = 2;
const startPadding = 8;
const endOverscroll = 0.5;

export type Hit =
  | { kind: 'clip'; clip: Clip }
  | { kind: 'edge'; clip: Clip; edge: PlacementEdge; cut?: boolean }
  | { kind: 'key'; row: Row; key: KeyMark }
  | { kind: 'row'; row: Row }
  | { kind: 'time'; frame: number }
  | { kind: TimelineAction };

export type TimelineAction = 'up' | 'fit' | 'closer' | 'wider' | 'nextUse';

/** Timeline heights in CSS pixels. Each supplied value must be finite and at least 1. */
export interface TimelineHeights {
  /** Time ruler. Defaults to 26. */
  ruler?: number;
  /** Video and audio track lanes. Defaults to 56. */
  track?: number;
  /** Expanded layer and property rows. Defaults to 28. */
  row?: number;
}

export interface TimelineLayout {
  width: number;
  height: number;
  gutter: number;
  heights: Readonly<Required<TimelineHeights>>;
  /** Top of the track area in timeline coordinates. */
  bodyTop: number;
  rows: Row[];
  /** Continuous project-frame coordinates at the plot edges, including space outside the scope. */
  visible: FrameRange;
  pixelsPerFrame: number;
  /** The playable and editable half-open range on the film clock. */
  scope: FrameRange;
  /** The full source range, on the same clock as `scope`. */
  source: FrameRange;
  scopePath: string;
  rulerChanges: FrameRange[];
  breadcrumb: string;
  use: string | null;
  buttons: {
    action: 'fit' | 'closer' | 'wider' | 'nextUse';
    label: string;
    x: number;
    width: number;
  }[];
}
export const headerHeight = 28;
export const rulerHeight = 26;
export const rowHeight = 28;
export const trackHeight = 56;
export const bodyTop = headerHeight + rulerHeight;
const defaultHeights = Object.freeze({ ruler: rulerHeight, track: trackHeight, row: rowHeight });
/** Pointer travel that turns a click on a clip into a slide. */
export const moveThreshold = 4;
const doubleClickMs = 350;
type ClipPress = { path: string; kind: 'clip' | 'edge'; x: number; y: number };
type PlacementInput = {
  press: ClipPress & { snapFrame?: number };
  placement: Placement;
  scope: string;
  shiftedStart?: number;
  edge?: PlacementEdge;
  mode?: TrimMode;
  travelled?: boolean;
  crossed?: { x: number; y?: number };
  last?: { x: number; y?: number };
  release?: { x: number; y?: number; time: number };
};

function clamp(n: number, lo: number, hi: number) {
  return Math.max(lo, Math.min(n, hi));
}

/** Picture tracks from highest to lowest, then sound tracks from first to last. */
function compareTracks(a: string, b: string) {
  const picture = a.startsWith('V');
  if (picture !== b.startsWith('V')) return picture ? -1 : 1;
  const order = Number(a.slice(1)) - Number(b.slice(1));
  return picture ? -order : order;
}

function union(ranges: FrameRange[]): FrameRange[] {
  const merged: FrameRange[] = [];
  for (const [start, end] of ranges.toSorted((a, b) => a[0] - b[0])) {
    const previous = merged.at(-1);
    if (previous && start <= previous[1]) previous[1] = Math.max(previous[1], end);
    else merged.push([start, end]);
  }
  return merged;
}

// Layer and property row IDs are ordinal within one occurrence. Keep an
// inspector row across a save only while that address still describes it.
function sameLayerRow(id: string, before: Layer[], after: Layer[], scope: FrameRange, frame?: number, zero = scope[0]) {
  const parts = id.split('/').slice(1);
  for (let depth = 0; depth < parts.length; depth++) {
    const index = Number(parts[depth]);
    const old = before[index], current = after[index];
    if (!old || !current || old.kind !== current.kind || old.name !== current.name) return false;
    const property = parts[depth + 1];
    if (property?.startsWith('t')) {
      const trackIndex = Number(property.slice(1));
      const track = current.tracks[trackIndex];
      const end = current.end === null ? scope[1] : Math.min(scope[1], zero + current.end);
      return !!track && track.name === old.tracks[trackIndex]?.name &&
        (frame === undefined || frame < end &&
          track.keys.some(key => zero + current.start + key.frame === frame));
    }
    before = old.children;
    after = current.children;
  }
  return true;
}

/** Resolve a nested selection to the clip visible in the current timeline scope. */
function clipUnderScope(target: EditorTarget | null, scope: string) {
  if (!target || target.kind === 'track' || target.kind === 'marker') return '';
  const prefix = scope ? scope + '/' : '';
  if (!target.occurrence.startsWith(prefix)) return '';
  const end = target.occurrence.indexOf('/', prefix.length);
  return end < 0 ? target.occurrence : target.occurrence.slice(0, end);
}

function sameKey(a: KeyAddress, b: KeyAddress) {
  return a.frame === b.frame && a.property === b.property && a.layer.occurrence === b.layer.occurrence &&
    a.layer.layers.length === b.layer.layers.length && a.layer.layers.every((index, at) => index === b.layer.layers[at]);
}

function locateLayer(layers: Layer[], address: number[]) {
  let row = 'layer';
  const ancestry: string[] = [];
  const names: string[] = [];
  let layer: Layer | undefined;
  for (let depth = 0; depth < address.length; depth++) {
    const index = layers.findIndex(candidate =>
      candidate.authoredPath?.length === depth + 1 &&
      candidate.authoredPath.every((value, i) => value === address[i]));
    layer = layers[index];
    if (!layer) return undefined;
    if (depth) ancestry.push(row);
    row += '/' + index;
    names.push(layer.name);
    layers = layer.children;
  }
  return layer && { row, layer, ancestry, label: names.join(' › ') };
}

export class TimelineController {
  private snapshot: Inspection;
  private sendSeek: (intent: SeekIntent) => void;
  private sendSkim?: (frame: number | null, source?: SourceSample) => void;
  private skimmingEnabled = true;
  private defaultSkimSnap = true;
  private skimSnapInverted = false;
  private hoverPoint: { frame: number; y?: number } | null = null;
  private hoverFrame: number | null = null;
  private hoverSnap: SnapTarget | null = null;
  private placements = new Map<string, Placement>();
  private uses = new Map<string, Placement[]>();
  private occurrenceChanges = new Map<string, FrameRange[]>();
  private unattributedChanges: FrameRange[] = [];
  private scopePath = '';
  private collapsedLayers = new Set<string>();
  private sceneLayerKeys = new Map<string, KeyedLayer['properties']>();
  // The time at the padded start of the plot. Panning consumes the empty space before the scope.
  private first = 0;
  private span: number;
  private width = 800;
  private height = 260;
  private gutterWidth: number | undefined;
  private heights: Readonly<Required<TimelineHeights>> = defaultHeights;
  private rulerTop = headerHeight;
  private displayTimeUnit: TimelineTimeUnit = 'milliseconds';
  private scroll = 0;
  private rowsHeight = 0;
  private listeners = new Set<() => void>();
  private cached?: TimelineLayout;
  private projectedRows: ProjectedRow[] = [];
  private projectedSnapTargets: ProjectedSnapTarget[] = [];
  private rowSnapshot?: TimelineRowLayout;
  private rowSnapshotSelection?: string;
  private drag?: { startX: number; x: number; snapped: boolean; click: boolean };
  private scrubPress?: { x: number; snapFrame?: number };
  // A clip can be clicked even when it cannot be moved, for example a lone V1 shot.
  private clipPress?: ClipPress & { snapFrame?: number };
  private lastClipClick?: ClipPress & { time: number };
  // A press on an overlay or sound clip. It becomes a slide past the threshold.
  private move?: PlacementDrag;
  // Accept input during release without starting a gesture on the old revision.
  private queuedPlacementInputs: PlacementInput[] = [];
  private heldPlacementInput?: PlacementInput;
  private markerPending = false;
  private settlingPlacement?: Promise<void>;
  // A press on the empty part of the lanes. Past the threshold it is a marquee.
  private band?: { from: [number, number]; to: [number, number]; active: boolean; kind: 'clips' | 'keys'; snapFrame?: number };
  // The clips a marquee selected, shown until the engine's selection arrives.
  private picked?: Set<string>;
  private pickedKeys = new Map<string, Set<number>>();
  private layerKeys: KeyedLayer[] = [];
  // A pressed key. Past the threshold its mark follows the pointer, and once
  // released it stays there until the engine has moved it.
  private keyDrag?: KeyAddress & {
    row: string; occupied: ReadonlySet<number>; to: number; x: number; y: number; lastX?: number; snappedFrame?: number;
    tap: boolean; active: boolean; sent: boolean;
  };
  /** The key a press last held. A host takes it away on Delete. */
  heldKey: KeyAddress | null = null;
  /** The edit a drag on a shot's edge performs. A host may assign another model at any time. */
  editing: EditingModel = magneticEditing;
  private editor?: TimelineEditorActions;
  private editorState?: EditorState;
  private revealSelection = false;
  private playbackEnd?: number;
  private sourceCursor?: number;
  cursor = 0;
  selection: { id: string; frame?: number } | null = null;

  constructor(
    snapshot: Inspection,
    onSeek: (intent: SeekIntent) => void,
    onSkim?: (frame: number | null, source?: SourceSample) => void,
    editor?: TimelineEditorActions,
    gutterWidth?: number,
  ) {
    this.snapshot = snapshot;
    this.sendSeek = onSeek;
    this.sendSkim = onSkim;
    this.editor = editor;
    this.gutterWidth = Number.isFinite(gutterWidth) ? gutterWidth : undefined;
    this.span = snapshot.duration;
    this.index();
  }

  private index() {
    this.placements.clear();
    this.uses.clear();
    const visit = (placement: Placement) => {
      this.placements.set(placement.path, placement);
      if (placement.definition) {
        const uses = this.uses.get(placement.definition) ?? [];
        uses.push(placement);
        this.uses.set(placement.definition, uses);
      }
      placement.children?.forEach(visit);
    };
    this.snapshot.placements.forEach(visit);
  }

  private changed(layout = true) {
    if (layout) this.cached = undefined;
    this.listeners.forEach((fn) => fn());
  }

  /** Project the accepted native selection and track state into the viewport. */
  setEditorState(state: EditorState, { keepPlayhead = false } = {}) {
    const prior = this.editorState;
    if (prior?.sessionId === state.sessionId && prior.hudVersion > state.hudVersion) return;
    this.editorState = state;
    const settled = this.picked !== undefined;
    this.picked = undefined;
    const scope = state.scope === 'root' ? '' : state.scope;
    const scopeChanged = scope !== this.scopePath;
    if (scopeChanged) this.resetScope(scope);
    const frame = clamp(state.frame, 0, this.duration - 1);
    // Native trim previews may show the edited edge, including on the final reply.
    const frameChanged = !keepPlayhead && !this.drag && !this.move && this.cursor !== frame;
    const completionCleared = this.playbackEnd !== undefined && (frameChanged || (prior && prior.sessionId !== state.sessionId));
    if (completionCleared) this.playbackEnd = undefined;
    if (frameChanged) this.cursor = frame;
    const selectionChanged = prior?.selections.length !== state.selections.length ||
      state.selections.some((target, index) => !sameEditorTarget(prior?.selections[index], target));
    if (selectionChanged || (prior && prior.sessionId !== state.sessionId)) this.pickedKeys.clear();
    const heldKey = this.heldKey;
    if (heldKey) {
      const held = { kind: 'layer' as const, ...heldKey.layer };
      if (scopeChanged || prior?.sessionId !== state.sessionId ||
          !state.selections.some(target => sameEditorTarget(target, held))) this.heldKey = null;
    }
    if ((selectionChanged || scopeChanged) && state.selection) {
      this.revealSelection = true;
      for (const target of state.selections) {
        if (target.kind === 'layer' && target.occurrence === scope) {
          const found = this.findLayer(target);
          for (const id of found?.ancestry ?? []) this.collapsedLayers.delete(id);
        }
      }
      const target = state.selection;
      if (target.kind === 'layer' || target.kind === 'placement') {
        const placement = this.placements.get(target.occurrence);
        if (placement && placement.project[0] < this.scopeRange()[1] &&
            placement.project[1] > this.scopeRange()[0] &&
            (placement.project[0] >= this.last || placement.project[1] <= this.viewportStart)) {
          this.first = this.clampViewportStart(placement.project[0]);
        }
      }
    }
    const tracksChanged = !prior || prior.tracks.length !== state.tracks.length ||
      state.tracks.some((track, i) => {
        const previous = prior.tracks[i];
        return track.scope !== previous.scope || track.track !== previous.track ||
          track.editable !== previous.editable || track.enabled !== previous.enabled;
      });
    const markersChanged = prior?.revision !== state.revision && (prior?.markers?.length || state.markers?.length);
    if (scopeChanged || selectionChanged || tracksChanged || markersChanged || settled || heldKey !== this.heldKey) this.changed();
    else if (frameChanged || completionCleared) this.changed(false);
    // The engine's range is the authority. A gesture it ended stops following the pointer.
    const move = this.move;
    if (move?.active && state.placementMove && move.current !== state.placementMove.occurrence) {
      move.current = state.placementMove.occurrence;
      this.changed();
    }
    if (move?.active && !move.settling) {
      if (state.placementMove) {
        move.began = true;
        if (move.kind !== 'reorder') move.range = state.placementMove.range;
      } else if (move.began) {
        this.move = undefined;
        this.changed();
      }
    }
  }

  private findLayer(target: Extract<EditorTarget, { kind: 'layer' }>) {
    const id = this.placements.get(target.occurrence)?.definition;
    const definition = id ? this.snapshot.definitions[id] : undefined;
    const found = definition && locateLayer(definition.layers, target.layers);
    return found && { ...found, file: definition.file };
  }

  /** The authored layer or clip named by an accepted point query or selection. */
  describeTarget(target: Extract<EditorTarget, { kind: 'layer' | 'placement' }>) {
    if (target.kind === 'layer') {
      const found = this.findLayer(target);
      if (found) return { ...target, name: found.layer.name || found.layer.kind, file: found.file };
    } else {
      const placement = this.placements.get(target.occurrence);
      if (placement) return { ...target, name: placement.name, track: placement.track,
        project: placement.project, inpoint: placement.in };
    }
  }

  subscribe(listener: () => void) {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  }

  get dragging() {
    return this.heldPlacementInput !== undefined ||
      this.drag !== undefined || this.scrubPress !== undefined || this.pressed !== undefined || this.band !== undefined ||
      (this.keyDrag !== undefined && !this.keyDrag.sent);
  }
  /** True once a pressed key has started to move. */
  get movingKey() {
    return !!this.keyDrag?.active;
  }

  /** The keys of the selected layers that the editor can move. They show under each layer's clip. */
  setLayerKeys(keys: KeyedLayer[]) {
    this.layerKeys = keys;
    const held = this.heldKey;
    if (this.keyDrag?.sent && this.keyDrag.layer.occurrence !== this.scopePath) this.keyDrag = undefined;
    if (held && held.layer.occurrence !== this.scopePath &&
        !this.keysOf(held.layer)?.properties.some(property =>
          property.name === held.property && property.frames.includes(held.frame))) this.heldKey = null;
    this.changed();
  }

  private get scopeLayers(): Layer[] {
    const definition = this.placements.get(this.scopePath)?.definition;
    return definition ? this.snapshot.definitions[definition]?.layers ?? [] : [];
  }

  private clipSourceKind(placement: Placement): Clip['sourceKind'] {
    const definition = placement.definition ? this.snapshot.definitions[placement.definition] : undefined;
    if (definition?.duration !== undefined || placement.children?.length) return 'composition';
    if (definition?.source === undefined && /\.nothing$/i.test(definition?.file ?? placement.name)) return 'scene';
  }

  /** Authored layers in the entered scene, independent of selection and disclosure. */
  sceneLayerTargets(): KeyedLayer['layer'][] {
    const targets: KeyedLayer['layer'][] = [];
    const visit = (layers: Layer[]) => {
      for (const layer of layers) {
        if (layer.authoredPath) targets.push({ occurrence: this.scopePath, layers: [...layer.authoredPath] });
        visit(layer.children);
      }
    };
    visit(this.scopeLayers);
    return targets;
  }

  /** Keys in film frames for layers in the entered scene. */
  setSceneLayerKeys(keys: KeyedLayer[]) {
    this.sceneLayerKeys.clear();
    for (const { layer, properties } of keys) {
      if (layer.occurrence === this.scopePath && properties.length)
        this.sceneLayerKeys.set(layer.layers.join('/'), properties);
    }
    const held = this.heldKey;
    if (held?.layer.occurrence === this.scopePath &&
        !this.sceneLayerKeys.get(held.layer.layers.join('/'))?.some(property =>
          property.name === held.property && property.frames.includes(held.frame))) this.heldKey = null;
    this.changed();
  }

  private keysOf(layer: KeyedLayer['layer']) {
    return this.layerKeys.find(keyed => keyed.layer.occurrence === layer.occurrence &&
      keyed.layer.layers.length === layer.layers.length &&
      keyed.layer.layers.every((index, at) => index === layer.layers[at]));
  }
  /** The marquee being dragged over the lanes: left, top, right and bottom in mount coordinates. */
  get marquee(): [number, number, number, number] | null {
    const band = this.band;
    if (!band?.active) return null;
    const [x, y] = band.from, [u, v] = band.to;
    return [Math.min(x, u), Math.min(y, v), Math.max(x, u), Math.max(y, v)];
  }

  get hasMarqueeKeySelection() { return this.pickedKeys.size > 0; }
  /** True once a pressed clip has started to slide. */
  get moving() {
    return !!this.pressed?.active;
  }
  /** True while an edge of a clip or a cut is being dragged. */
  get trimming() {
    return !!this.pressed?.active && this.pressed.edge !== undefined;
  }
  /** Sample the accepted clip at the offset under the playhead in its drawn position. */
  get movingPicture() {
    const move = this.pressed;
    if (!move?.active || move.edge || !move.track.startsWith('V')) return;
    const placement = this.placements.get(move.current);
    if (!placement) return;
    const [start, end] = placement.project;
    const offset = clamp(this.cursor - move.origin - move.shown, 0, end - start - 1);
    return { path: placement.path, frame: start + offset, offset };
  }
  /** The clip under the pointer, until it is released or cancelled. */
  private get pressed() {
    return this.move?.settling ? undefined : this.move;
  }

  /** Every placement in the scope of this one, on any track. */
  siblings(path: string): Placement[] {
    const slash = path.lastIndexOf('/');
    const parent = slash < 0 ? undefined : this.placements.get(path.slice(0, slash));
    return parent ? parent.children ?? [] : this.snapshot.placements;
  }
  /** The placements sharing a lane with this one in its scope, in time order. */
  lane(path: string): Placement[] {
    const placement = this.placements.get(path);
    if (!placement) return [];
    const slash = path.lastIndexOf('/');
    const parent = slash < 0 ? undefined : this.placements.get(path.slice(0, slash));
    return (parent ? parent.children ?? [] : this.snapshot.placements)
      .filter(sibling => sibling.track === placement.track);
  }
  get skimFrame() {
    return this.hoverFrame;
  }
  get skimBoundary() {
    return this.hoverSnap?.frame ?? null;
  }
  get skimSnappedToPlayhead() {
    return this.hoverSnap?.kind === 'playhead' && this.hoverSnap.frame === this.playheadPosition;
  }
  get scrubSnapped() {
    return this.drag?.snapped ?? false;
  }
  get placementSnapFrame() {
    const move = this.pressed;
    return move?.active && !move.blocked ? move.snappedFrame : undefined;
  }
  get editSnapFrame() {
    return this.keyDrag?.active && !this.keyDrag.sent ? this.keyDrag.snappedFrame : this.placementSnapFrame;
  }
  get blockedMove() {
    return !!this.pressed?.blocked;
  }
  get duration() {
    return this.snapshot.duration;
  }
  get fps() {
    return this.snapshot.fps;
  }

  setSkimmingEnabled(enabled: boolean) {
    this.skimmingEnabled = enabled;
    if (!enabled) this.clearSkim();
  }

  /** The host's baseline preference for skimming and playhead snapping. */
  get skimSnapEnabled() { return this.defaultSkimSnap; }

  setSkimSnapEnabled(enabled: boolean) {
    if (enabled === this.defaultSkimSnap) return;
    this.defaultSkimSnap = enabled;
    if (!this.refreshSnap()) this.changed(false);
  }

  /** Invert the preference for as long as the input is held. */
  setSkimSnapInverted(held: boolean) {
    if (held === this.skimSnapInverted) return;
    this.skimSnapInverted = held;
    this.refreshSnap();
  }

  private get snapEnabled() {
    return this.defaultSkimSnap !== this.skimSnapInverted;
  }

  private refreshSnap() {
    if (this.drag) return this.scrubTo(this.drag.x, 'scrub');
    const key = this.keyDrag;
    if (key?.active && !key.sent && key.lastX !== undefined) return this.moveKeyTo(key.lastX);
    if (!this.hoverPoint || this.dragging) return false;
    const x = this.frameToX(this.hoverPoint.frame);
    return x >= this.gutter && x <= this.width && this.updateSkim(x);
  }

  private timelineSnap(x: number, includePlayhead: boolean) {
    const layout = this.layout();
    const { visible: [first, last] } = layout;
    if (x > this.frameToX(layout.source[1])) return null;
    return snapToTimeline(x, frame => this.frameToX(frame), [Math.max(layout.source[0], first), Math.min(layout.source[1], last)],
      this.visibleSnapTargets(includePlayhead));
  }

  /** Accept a hover sample with optional modifier state and plot-local row position. */
  skimAt(x: number, snapInverted = this.skimSnapInverted, y?: number) {
    this.skimSnapInverted = snapInverted;
    if (!this.sendSkim || !this.skimmingEnabled || this.drag) return;
    this.hoverPoint = { frame: this.frameAtExact(x), y };
    this.updateSkim(x);
  }

  private updateSkim(x: number) {
    const snap = this.snapEnabled ? this.timelineSnap(x, true) : null;
    const frame = this.frameAt(snap ? this.frameToX(snap.frame) : x);
    const frameChanged = this.hoverFrame !== frame;
    if (!frameChanged && this.hoverSnap?.frame === snap?.frame && this.hoverSnap?.kind === snap?.kind) return false;
    this.hoverFrame = frame;
    this.hoverSnap = snap;
    this.changed(false);
    if (frameChanged) {
      const source = this.sourceSample(frame);
      this.sendSkim?.(source ? null : frame, source);
    }
    return true;
  }

  clearSkim() {
    this.hoverPoint = null;
    if (this.hoverFrame === null) return;
    this.hoverFrame = null;
    this.hoverSnap = null;
    this.changed(false);
    this.sendSkim?.(null);
  }

  containsSample(path: string, frame: number): boolean {
    const place = this.placements.get(path);
    return !!place && place.project[0] <= frame && frame < place.project[1];
  }

  private review(change?: RevisionChange) {
    this.occurrenceChanges.clear();
    this.unattributedChanges = [];
    if (!change) return;
    if (change.timeline.kind === 'unknown') {
      const ranges: FrameRange[] = [];
      for (const output of [change.damage.picture, change.damage.audio]) {
        if (output.kind === 'all') ranges.push([0, this.duration]);
        if (output.kind === 'ranges') ranges.push(...output.ranges);
      }
      this.unattributedChanges = union(ranges);
      return;
    }
    const direct = new Map(change.timeline.occurrences.map(({path, ranges}) => [path, ranges]));
    if (!direct.size) return;
    // A collapsed group summarizes its children without marking its other children or siblings.
    const collect = (place: Placement): FrameRange[] => {
      const ranges = union([...(direct.get(place.path) ?? []), ...(place.children ?? []).flatMap(collect)]);
      if (ranges.length) this.occurrenceChanges.set(place.path, ranges);
      return ranges;
    };
    this.snapshot.placements.forEach(collect);
  }

  updateMetadata(snapshot: Inspection) {
    if (snapshot.duration !== this.duration) this.playbackEnd = undefined;
    this.snapshot = snapshot;
    this.index();
    this.changed();
  }

  /** `moving` is the address of the placement being moved in the new snapshot. */
  replace(snapshot: Inspection, change?: RevisionChange, moving?: string) {
    if (this.move && moving !== undefined) {
      for (const { press } of this.queuedPlacementInputs)
        if (press.path === this.move.current) press.path = moving;
      this.move.current = moving;
    }
    const before = this.scopeLayers;
    this.sceneLayerKeys.clear();
    this.pickedKeys.clear();
    this.snapshot = snapshot;
    this.index();
    this.review(change);
    this.playbackEnd = undefined;
    this.sourceCursor = undefined;
    this.cursor = clamp(this.cursor, 0, snapshot.duration - 1);
    if (this.scopePath && !this.placements.has(this.scopePath)) {
      let scope = this.scopePath;
      do {
        const slash = scope.lastIndexOf('/');
        scope = slash < 0 ? '' : scope.slice(0, slash);
      } while (scope && !this.placements.has(scope));
      this.resetScope(scope);
      this.changed();
      return;
    }
    this.clearSkim();
    const scope = this.scopeRange();
    // Keep the time scale steady while an edit changes the scope's duration.
    this.first = this.clampViewportStart(this.first);
    const place = this.placements.get(this.scopePath);
    const after = this.scopeLayers;
    for (const id of this.collapsedLayers)
      if (!sameLayerRow(id, before, after, scope, undefined, scope[0] - (place?.in ?? 0))) this.collapsedLayers.delete(id);
    if (this.selection) {
      const { id, frame } = this.selection;
      const children = place ? place.children ?? [] : snapshot.placements;
      const keep = id.startsWith('layer/') ? sameLayerRow(id, before, after, scope, frame, scope[0] - (place?.in ?? 0)) :
        id.startsWith('lane/') ? children.some(child => 'lane/' + child.track === id) :
        children.some(child => child.path === id);
      if (!keep) this.selection = null;
    }
    this.changed();
  }

  /** Set the leading inset, or return to a width based on the layout. */
  setGutterWidth(width?: number) {
    const gutter = Number.isFinite(width) ? width : undefined;
    if (gutter === this.gutterWidth) return;
    this.gutterWidth = gutter;
    this.first = this.clampViewportStart(this.first);
    this.changed();
  }

  /** Use the plot as the surface, with its ruler at the top. */
  usePlotLayout() {
    if (this.rulerTop === 0 && this.gutterWidth !== undefined) return;
    this.rulerTop = 0;
    this.gutterWidth ??= 0;
    this.first = this.clampViewportStart(this.first);
    this.changed();
  }

  /** Set timeline heights. Omitted fields use their defaults. */
  setHeights({ ruler = rulerHeight, track = trackHeight, row = rowHeight }: TimelineHeights = {}) {
    const heights = { ruler, track, row };
    for (const [part, height] of Object.entries(heights)) {
      if (!Number.isFinite(height) || height < 1)
        throw new RangeError(`Timeline ${part} height must be a finite number of CSS pixels greater than or equal to 1`);
    }
    if (ruler === this.heights.ruler && track === this.heights.track && row === this.heights.row) return;
    this.heights = Object.freeze(heights);
    this.changed();
  }

  /** The unit used by the timeline's ruler and position readout. */
  get timeUnit(): TimelineTimeUnit { return this.displayTimeUnit; }

  /** Change the display unit without changing the viewport or seeking. */
  setTimeUnit(unit: TimelineTimeUnit) {
    if (unit === this.displayTimeUnit) return;
    this.displayTimeUnit = unit;
    this.changed(false);
  }

  private get bodyTop() {
    return this.rulerTop + this.heights.ruler;
  }

  resize(width: number, height: number) {
    this.width = Math.max(1, width);
    this.height = Math.max(1, height);
    this.first = this.clampViewportStart(this.first);
    this.changed();
  }

  private scopeRange(): FrameRange {
    return this.placements.get(this.scopePath)?.project ?? [0, this.duration];
  }

  private sourceRange(scope = this.scopeRange()): FrameRange {
    const place = this.placements.get(this.scopePath);
    if (!place?.definition) return scope;
    const definition = this.snapshot.definitions[place.definition];
    const duration = definition?.duration ?? definition?.sourceDuration;
    if (duration === undefined && (!definition?.file || this.clipSourceKind(place) !== 'scene')) return scope;
    const zero = this.scopeZero;
    // A scene placement may hold its picture beyond its standalone preview length.
    return [zero, Math.max(zero + (duration ?? 0), scope[1])];
  }

  private outsideUsedRange(x: number) {
    if (!this.scopePath) return false;
    const [start, end] = this.scopeRange();
    return x >= this.frameToX(end) ||
      (this.sourceRange()[0] < start && x < this.frameToX(start));
  }

  /** An unused picture can be sampled on its source clock without seeking the film. */
  sourceSample(frame: number): SourceSample | undefined {
    const use = this.placements.get(this.scopePath);
    if (!use?.definition || (frame >= use.project[0] && frame < use.project[1])) return;
    const [start, end] = this.sourceRange(use.project);
    if (frame >= start && frame < end) return { source: use.definition, frame: frame - this.scopeZero };
  }

  private get gutter() {
    return this.gutterWidth === undefined
      ? Math.min(210, Math.floor(this.width * 0.31))
      : clamp(this.gutterWidth, 0, this.width - 1);
  }

  private get last() {
    return this.first + this.span;
  }

  private get plotInset() {
    return Math.min(startPadding, (this.width - this.gutter - 1) / 2);
  }

  private get viewportStart() {
    return this.frameAtExact(this.gutter);
  }

  private clampViewportStart(first: number, span = this.span) {
    const [lo, hi] = this.sourceRange();
    const visibleSpan = span * (this.width - this.gutter) / (this.width - this.gutter - this.plotInset);
    return clamp(first, lo, Math.max(lo, hi - span + visibleSpan * endOverscroll));
  }

  private get pixelsPerFrame() {
    return (this.width - this.gutter - this.plotInset) / this.span;
  }

  enter(path: string) {
    if (path) {
      const place = this.placements.get(path);
      const definition = place?.definition ? this.snapshot.definitions[place.definition] : undefined;
      // Only a composition or an authored scene has a timeline to navigate into.
      if (!place?.children?.length && (!definition || definition.source !== undefined)) return false;
    }
    this.clearClipClicks();
    if (this.editor) this.editor.enterScope(path || 'root');
    else {
      this.resetScope(path);
      this.changed();
    }
    return true;
  }

  private resetScope(path: string) {
    this.clearClipClicks();
    this.queuedPlacementInputs = [];
    this.heldPlacementInput = undefined;
    this.scopePath = path;
    this.sourceCursor = undefined;
    this.collapsedLayers.clear();
    this.sceneLayerKeys.clear();
    this.band = undefined;
    this.pickedKeys.clear();
    this.selection = null;
    this.drag = undefined;
    this.scrubPress = undefined;
    this.endMove(false);
    this.scroll = 0;
    this.clearSkim();
    const [lo, hi] = this.sourceRange();
    this.first = lo;
    this.span = hi - lo;
  }

  up() {
    const slash = this.scopePath.lastIndexOf('/');
    this.enter(slash < 0 ? '' : this.scopePath.slice(0, slash));
  }

  fit() {
    const [lo, hi] = this.sourceRange();
    this.first = lo;
    this.span = hi - lo;
    this.changed();
  }

  frameToX(frame: number) {
    return this.gutter + this.plotInset + (frame - this.first) * this.pixelsPerFrame;
  }

  /**
   * Where something dragged in from outside would go: the track under the
   * pointer and the frame on the clock of the scope shown, which may lie after
   * its end. Nothing where the pointer is not over the tracks.
   */
  dropAt(x: number, y: number): { scope: string; track?: string; frame: number; film: number } | null {
    const layout = this.layout();
    if (x < layout.gutter || x > layout.width || y < layout.bodyTop || y > layout.height || this.outsideUsedRange(x)) return null;
    const row = layout.rows.find(row => row.kind === 'lane' && y >= row.top && y < row.top + row.height);
    const film = Math.max(this.scopeRange()[0], Math.floor(this.frameAtExact(x) + 1e-9));
    return { scope: this.shownScope, ...(row && { track: row.label }), frame: film - this.scopeZero, film };
  }

  /** The scope shown, as the editor names it. */
  get shownScope() {
    return this.scopePath || 'root';
  }

  /** The scope path from the film root to the active occurrence. */
  get scopeNavigation() {
    const ancestors: { scope: string; name: string }[] = [];
    let scope = this.scopePath;
    while (scope) {
      ancestors.unshift({ scope, name: this.placements.get(scope)?.name ?? scope });
      const slash = scope.lastIndexOf('/');
      scope = slash < 0 ? '' : scope.slice(0, slash);
    }
    ancestors.unshift({ scope: 'root', name: this.snapshot.name });
    const placement = this.placements.get(this.scopePath);
    const uses = placement?.definition ? this.uses.get(placement.definition) : undefined;
    const currentUse = placement && uses && uses.length > 1 ? { index: uses.indexOf(placement) + 1, count: uses.length } : undefined;
    return { ancestors, currentUse };
  }

  get markers(): TimelineMarker[] {
    return this.editorState ? this.editorState.markers ?? [] :
      this.scopePath ? [] : this.snapshot.markerOccurrences ?? [];
  }

  private projectSnapTargets(rows: ProjectedRow[], visibleRows: Row[], [start, end]: FrameRange) {
    const targets: ProjectedSnapTarget[] = [];
    const visible = new Set(visibleRows.map(row => row.id));
    const visibleClips = new Set(visibleRows.flatMap(row => row.clips.map(clip => clip.placement.path)));
    const clips = new Set<string>();
    for (const row of rows) {
      for (const clip of row.clips) {
        if (clip.reference) continue;
        const occurrence = clip.placement.path;
        const lo = Math.max(start, clip.range[0]);
        const hi = Math.min(end, clip.range[1]);
        if (lo >= hi) continue;
        clips.add(occurrence);
        for (const frame of [lo, hi]) targets.push({ kind: 'clip', frame, occurrence, visible: visibleClips.has(occurrence) });
      }
      if (!row.keys.length) continue;
      const occurrence = clipUnderScope(row.target ?? null, this.scopePath) || undefined;
      for (const key of row.keys) {
        if (key.frame >= start && key.frame < end)
          targets.push({ kind: 'key', frame: key.frame, row: row.id, occurrence, visible: visible.has(row.id) });
      }
    }
    for (const marker of this.markers) {
      if (!marker.visible || (marker.clip && !clips.has(marker.clip))) continue;
      for (const frame of [marker.start, marker.end]) {
        if (frame != null && frame >= start && frame <= end)
          targets.push({ kind: 'marker', frame, occurrence: marker.clip ?? undefined, visible: !marker.clip || visibleClips.has(marker.clip) });
      }
    }
    return targets;
  }

  private *visibleSnapTargets(includePlayhead = false): Iterable<ProjectedSnapTarget> {
    const layout = this.layout();
    const position = this.playheadPosition;
    if (includePlayhead && playheadInView(position, this.previewFrame, layout))
      yield { kind: 'playhead', frame: position, visible: true };
    for (const target of this.projectedSnapTargets) if (target.visible) yield target;
  }

  private *keyDragSnapTargets(key: NonNullable<TimelineController['keyDrag']>) {
    for (const target of this.visibleSnapTargets(this.playheadPosition !== key.frame)) {
      // Moving onto an existing key on this property replaces it in the document.
      if (target.row !== key.row && !key.occupied.has(Math.round(target.frame))) yield target;
    }
  }

  private jumpToSnap(frame: number, direction: -1 | 1) {
    const { scope: [, end] } = this.layout();
    let target: number | undefined;
    for (const { frame: boundary } of this.projectedSnapTargets) {
      const candidate = Math.min(Math.floor(boundary), end - 1);
      if ((candidate - frame) * direction <= 0) continue;
      if (target === undefined || (candidate - target) * direction < 0) target = candidate;
    }
    if (target === undefined) return;
    if (target < this.viewportStart || target >= this.last) this.pan((target - this.first) * this.pixelsPerFrame);
    this.seek(target, 'exact');
  }

  get canEditMarkers() {
    return !!this.editor?.addMarker;
  }

  get canSetMarker() {
    return !!this.editor?.setMarker;
  }

  get selectedMarker() {
    const target = this.editorState?.selection;
    return target?.kind === 'marker' ? target : undefined;
  }

  private markerClip(frame: number, fromSkim: boolean) {
    const contains = (placement: Placement) => placement.project[0] <= frame && frame < placement.project[1];
    const point = fromSkim ? this.hoverPoint : null;
    if (point?.y !== undefined && point.y >= this.bodyTop) {
      const hit = this.hitTest(this.frameToX(point.frame), point.y);
      const placement = hit?.kind === 'clip' || hit?.kind === 'edge' ? hit.clip.placement : undefined;
      return placement && contains(placement) ? placement : undefined;
    }
    const scope = this.placements.get(this.scopePath);
    const clips = (scope ? scope.children ?? [] : this.snapshot.placements).filter(contains);
    const selected = clipUnderScope(this.editorState?.selection ?? null, this.scopePath);
    return clips.find(clip => clip.path === selected) ?? clips.filter(clip => clip.enabled !== false)
      .sort((a, b) => compareTracks(a.track, b.track))[0];
  }

  private addMarkerAt(position: number, fromSkim = false) {
    const [start, end] = this.scopeRange();
    const frame = clamp(position, start, end - 1);
    const scope = this.shownScope;
    const clip = this.markerClip(frame, fromSkim);
    const localFrame = clip ? frame - clip.project[0] + (clip.in ?? 0) : frame - this.scopeZero;
    this.clearClipClicks();
    if (fromSkim) this.seek(frame, 'exact');
    return this.editor?.addMarker?.(scope, clip?.path, {kind: 'point', at: {kind: 'frames', frame: localFrame}});
  }

  addMarkerAtPlayhead() {
    if (!this.sourceSample(this.previewFrame)) return this.addMarkerAt(this.cursor);
  }

  get addingMarker() { return this.markerPending; }

  async addMarkerAtSkim() {
    if (!this.canEditMarkers || this.markerPending || this.sourceSample(this.hoverFrame ?? this.previewFrame)) return;
    this.markerPending = true;
    this.changed(false);
    try {
      await this.addMarkerAt(this.hoverFrame ?? this.cursor, this.hoverFrame !== null);
    } finally {
      this.markerPending = false;
      this.changed(false);
    }
  }

  selectMarker(marker: TimelineMarker) {
    this.clearClipClicks();
    this.editor?.select(marker.projected ? [] : {kind: 'marker', file: marker.file, id: marker.id});
    const [lo, hi] = this.scopeRange();
    this.seek(clamp(Math.floor(marker.start), lo, hi - 1), 'exact');
  }

  setMarker(marker: TimelineMarker, span: MarkerSpan, label?: string) {
    return this.editor?.setMarker?.(marker, span, label);
  }

  /** The film frame at which the clock of the scope shown reads zero. */
  get scopeZero() {
    const use = this.placements.get(this.scopePath);
    return use ? use.project[0] - (use.in ?? 0) : 0;
  }

  /**
   * Where a new shot let go at a film frame would go in: the nearer end of the
   * shot under it, or the frame itself between shots. The engine has the same rule.
   */
  insertCut(film: number) {
    const use = this.placements.get(this.scopePath);
    const shots = (use ? use.children ?? [] : this.snapshot.placements).filter(placement => placement.track === 'V1');
    const under = shots.find(shot => shot.project[0] < film && film < shot.project[1]);
    if (!under) return film;
    return film - under.project[0] <= under.project[1] - film ? under.project[0] : under.project[1];
  }

  /** The continuous frame coordinate under a pixel, for drawing between frames. */
  frameAtExact(x: number) {
    return this.first + (x - this.gutter - this.plotInset) / this.pixelsPerFrame;
  }

  frameAt(x: number) {
    const frame = this.frameAtExact(x);
    const [start, end] = this.sourceRange();
    const first = Math.max(start, this.viewportStart);
    const last = Math.min(this.last, end);
    // Keep floating-point error from turning an exact boundary into the previous frame.
    const epsilon = 8 * Number.EPSILON * Math.max(1, last);
    return clamp(clamp(Math.floor(frame + epsilon), Math.floor(first + epsilon), Math.ceil(last - epsilon) - 1), start, end - 1);
  }

  private frameForClick(x: number) {
    return this.frameAt(x + this.pixelsPerFrame / 2);
  }

  /** A single-frame edit stays visible when zoomed out. */
  markBounds([start, end]: FrameRange, clip?: Clip): [number, number] | null {
    if (end <= this.viewportStart || start >= this.last) return null;
    const right = clip?.right ?? this.width;
    const left = clamp(this.frameToX(start), clip?.x ?? this.gutter, right);
    const width = Math.min(right - (clip?.x ?? this.gutter), Math.max(3, Math.min(right, this.frameToX(end)) - left));
    const x = Math.min(left, right - width);
    return [x, x + width];
  }

  zoom(factor: number, at = this.cursor) {
    this.zoomAt(factor, this.frameToX(at));
  }

  zoomAt(factor: number, x: number) {
    const [lo, hi] = this.sourceRange();
    const next = clamp(this.span * factor, 1, Math.max(this.span, hi - lo));
    if (next === this.span) return;
    const fraction = (this.frameAtExact(clamp(x, this.gutter, this.width)) - this.first) / this.span;
    this.first = this.clampViewportStart(this.first + fraction * (this.span - next), next);
    this.span = next;
    this.changed();
  }

  pan(pixels: number) {
    const first = this.clampViewportStart(this.first + pixels / this.pixelsPerFrame);
    if (first === this.first) return;
    this.first = first;
    this.changed();
  }

  scrollRows(pixels: number) {
    this.layout();
    this.setScrollTop(this.scroll + pixels);
  }

  /** Share a vertical scroll position with a host-owned row view. */
  setScrollTop(pixels: number) {
    if (!Number.isFinite(pixels)) return;
    this.layout();
    const scroll = clamp(pixels, 0, this.maxScroll());
    if (scroll === this.scroll) return;
    this.scroll = scroll;
    this.changed();
  }

  private maxScroll() {
    return Math.max(0, this.rowsHeight - this.bodyHeight);
  }

  private get bodyHeight() {
    return Math.max(0, this.height - this.bodyTop);
  }

  toggleLayer(id: string) {
    this.setRowExpanded(id, this.collapsedLayers.has(id));
  }

  setRowExpanded(id: string, expanded: boolean) {
    this.layout();
    const row = this.projectedRows.find(item => item.id === id);
    if (!row?.expandable || row.expanded === expanded) return;
    if (expanded) this.collapsedLayers.delete(id);
    else this.collapsedLayers.add(id);
    this.changed();
  }

  /** A read-only row projection sharing the mounted plot's vertical layout. */
  rowLayout(): TimelineRowLayout {
    const { bodyTop, heights } = this.layout();
    const selection = this.selection?.id;
    if (this.rowSnapshot && this.rowSnapshotSelection === selection) return this.rowSnapshot;
    const rows = this.projectedRows.map(({ top, clips, keys, range, ...row }): TimelineRow => ({
      ...row,
      top: top - bodyTop,
      selected: !!row.selected || row.id === selection,
      ...(row.track && { track: { ...row.track } }),
      ...(row.target && { target: row.target.kind === 'layer' ? { ...row.target, layers: [...row.target.layers] } : { ...row.target } }),
      ...(range && { range: [...range] }),
      clips: clips.map(clip => ({
        occurrence: clip.placement.path,
        name: clip.placement.name,
        ...(clip.reference && { reference: true as const }),
        ...(clip.sourceKind && { sourceKind: clip.sourceKind }),
        range: [...clip.range],
        changedRanges: clip.changedRanges.map(([start, end]) => [start, end]),
        selected: !!clip.selected || clip.placement.path === selection,
      })),
      keys: keys.map(({ value: _value, ...key }) => key),
    }));
    this.rowSnapshotSelection = selection;
    return this.rowSnapshot = {
      scope: this.shownScope,
      rows,
      rulerHeight: heights.ruler,
      scrollTop: this.scroll,
      contentHeight: this.rowsHeight,
      viewportHeight: this.bodyHeight,
    };
  }

  layout(): TimelineLayout {
    if (this.cached) return this.cached;
    const { heights, bodyTop } = this;
    const place = this.placements.get(this.scopePath);
    const scope = this.scopeRange();
    const source = this.sourceRange(scope);
    const zero = this.scopeZero;
    const first = this.viewportStart;
    const last = this.last;
    const navigation = this.scopeNavigation;
    const use = navigation.currentUse ? `${navigation.currentUse.index}/${navigation.currentUse.count}` : null;
    const rows: ProjectedRow[] = [];
    const selected = this.editorState?.selections ?? [];
    // A marquee in the hand shows what it would select, in place of the selection.
    const area = this.band?.kind === 'clips' ? this.marquee : null;
    const keyArea = this.band?.kind === 'keys' ? this.marquee : null;
    const markedClips = area ? new Set<string>()
      : this.picked ?? new Set(selected.map(target => clipUnderScope(target, this.scopePath)));
    const inlineLayers = new Map<string, Extract<EditorTarget, { kind: 'layer' }>[]>();
    for (const target of selected) {
      if (target.kind !== 'layer' || target.occurrence === this.scopePath) continue;
      const owner = clipUnderScope(target, this.scopePath);
      const list = inlineLayers.get(owner);
      if (list) list.push(target);
      else inlineLayers.set(owner, [target]);
    }
    let rowsHeight = 0;
    const makeRow = (kind: Row['kind'], id: string, label: string, parent?: ProjectedRow): ProjectedRow => {
      const height = kind === 'lane' ? heights.track : heights.row;
      const row: ProjectedRow = {
        kind,
        id,
        parentId: parent?.id ?? null,
        label,
        depth: parent ? parent.depth + 1 : 0,
        top: bodyTop + rowsHeight,
        height,
        clips: [],
        keys: [],
        expandable: false,
        expanded: false,
      };
      rowsHeight += height;
      rows.push(row);
      return row;
    };
    const children = place ? place.children ?? [] : this.snapshot.placements;
    const definition = place?.definition ? this.snapshot.definitions[place.definition] : undefined;
    const sourceClips = new Map<string, FrameRange>();
    const references = new Set<string>();
    let clips = children;
    if (definition?.rows?.length && (source[0] < scope[0] || source[1] > scope[1])) {
      const placed = new Map(children.map(child => [child.path, child]));
      clips = definition.rows.map(row => {
        const path = this.scopePath + '/' + row.path;
        const range: FrameRange = [zero + row.local[0], Math.min(source[1], zero + row.local[1])];
        sourceClips.set(path, range);
        const occurrence = placed.get(path);
        if (occurrence) return occurrence;
        references.add(path);
        return { ...row, path, project: range };
      }).filter(row => sourceClips.get(row.path)![0] < sourceClips.get(row.path)![1]);
    }
    const lanes = new Map<string, Placement[]>();
    for (const p of clips) {
      const lane = lanes.get(p.track) ?? [];
      lane.push(p);
      lanes.set(p.track, lane);
    }
    // Keep the original lane in place while the worker acknowledges a slide out of it.
    if (this.move?.kind === 'slide' && this.move.active && this.move.scope === this.scopePath && !lanes.has(this.move.track))
      lanes.set(this.move.track, []);
    const orderedLanes = [...lanes].sort(([a], [b]) => compareTracks(a, b));
    const addKeyedProperties = (row: ProjectedRow, target: KeyedLayer['layer'], properties: KeyedLayer['properties'], range?: FrameRange) => {
      for (const property of properties) {
        const track = makeRow('property', row.id + '/' + property.name, property.label, row);
        track.target = row.target;
        for (const frame of property.frames) {
          if (range && (frame < range[0] || frame >= range[1])) continue;
          const address = { layer: target, property: property.name, frame };
          const moved = this.keyDrag && sameKey(this.keyDrag, address) ? this.keyDrag.to : frame;
          track.keys.push({
            frame, value: 0, property: property.name, at: moved,
            held: !!this.heldKey && sameKey(this.heldKey, address),
          });
        }
      }
    };
    const addInlineLayers = (owner: string, lane?: ProjectedRow) => {
      for (const target of inlineLayers.get(owner) ?? []) {
        const layer = this.findLayer(target);
        const placement = this.placements.get(target.occurrence);
        if (!layer || !placement) continue;
        const row = makeRow('layer', `picked-layer/${target.occurrence}/${target.layers.join('.')}`, layer.label, lane);
        row.target = target;
        row.selected = true;
        // The film frame at which the placement's definition would read its frame 0.
        const zero = placement.project[0] - (placement.in ?? 0);
        row.range = [
          Math.max(placement.project[0], zero + layer.layer.start),
          Math.min(placement.project[1], layer.layer.end === null || layer.layer.end === undefined
            ? placement.project[1] : zero + layer.layer.end),
        ];
        addKeyedProperties(row, target, this.keysOf(target)?.properties ?? []);
      }
    };
    const laneRows = new Map<string, ProjectedRow>();
    let carried: { clip: ProjectedClip; track: string; home: ProjectedRow } | undefined;
    for (const [lane, placements] of orderedLanes) {
      const row = makeRow('lane', 'lane/' + lane, lane);
      if (this.editor) {
        const scope = this.scopePath || 'root';
        row.target = { kind: 'track', scope, track: lane };
        row.selected = selected.some(target => sameEditorTarget(row.target, target));
        row.track = this.editorState?.tracks.find(track => track.scope === scope && track.track === lane);
      }
      const move = this.move?.active && this.move.scope === this.scopePath ? this.move : undefined;
      const drawn = move?.kind === 'reorder' && move.track === lane ? drawnStarts(move, placements) : undefined;
      const rolled = move?.kind === 'roll' && move.track === lane ? move : undefined;
      // A ripple moves clips on every lane. A lane that gained or lost a clip follows the engine.
      const ripple = move?.kind === 'ripple' ? move : undefined;
      const starts = ripple?.rest.get(lane);
      const rippling = starts?.length === placements.length ? starts : undefined;
      let lifted: ProjectedClip | undefined;
      placements.forEach((p, index) => {
        // The clip in the hand is drawn where the pointer has it, whatever the
        // engine has accepted so far. Every position is a frame of the scope.
        const held = move !== undefined && p.path === move.current;
        let [lo, hi] = sourceClips.get(p.path) ?? p.project;
        let shift: number | undefined, grow: number | undefined, front: number | undefined;
        if (drawn?.has(index)) shift = drawn.get(index)! - p.local[0];
        else if (held && move.kind === 'slide') shift = move.shown - p.local[0];
        else if (held && move.kind === 'trim' && move.edge === 'end') grow = move.shown - p.local[1];
        else if (held && move.kind === 'trim') front = move.shown - p.local[0];
        // A rippled shot keeps its first frame. Its end is drawn where the pointer puts it.
        else if (held && move.kind === 'ripple')
          grow = (move.edge === 'end' ? move.shown : move.end - (move.shown - move.from)) - p.local[1];
        else if (rippling && ripple) shift = rippledStart(ripple, lane, rippling[index]!) - p.local[0] || undefined;
        // The cut is where the shot before it ends and the shot after it starts.
        else if (rolled && index === rolled.before) grow = rolled.shown - p.local[1];
        else if (rolled && index === rolled.before + 1) front = rolled.shown - p.local[0];
        lo += (shift ?? 0) + (front ?? 0);
        hi += (shift ?? 0) + (grow ?? 0);
        const trimEdge = held && !move.settling ? move.edge : undefined;
        const sourceKind = this.clipSourceKind(p);
        const clip: ProjectedClip = {
          placement: p,
          ...(references.has(p.path) && { reference: true as const }),
          ...(sourceKind && { sourceKind }),
          changedRanges: this.occurrenceChanges.get(p.path) ?? [],
          range: [lo, hi],
          selected: markedClips.has(p.path),
          ...(trimEdge && { trimEdge }),
          ...(shift !== undefined && { shift }),
          ...(grow !== undefined && { grow }),
          ...(front !== undefined && { front }),
        };
        if (held && shift !== undefined && move.kind !== 'ripple') {
          clip.lifted = true;
          // A slide that lands on another track is drawn there once that lane exists.
          const landing = move.kind === 'slide' ? landingTrack(move, this.siblings(move.current)) : lane;
          if (landing === lane) lifted = clip;
          else carried = { clip, track: landing, home: row };
        } else row.clips.push(clip);
      });
      // Paint and hit the clip in the hand last.
      if (lifted) row.clips.push(lifted);
      laneRows.set(lane, row);
      for (const placement of placements) addInlineLayers(placement.path, row);
    }
    if (carried) (laneRows.get(carried.track) ?? carried.home).clips.push(carried.clip);
    addInlineLayers('');
    const addLayers = (layers: Layer[], prefix: string, parent?: ProjectedRow) => {
      layers.forEach((layer, index) => {
        const id = prefix + '/' + index;
        const row = makeRow('layer', id, layer.name, parent);
        if (this.editor && layer.authoredPath) {
          row.target = { kind: 'layer', occurrence: this.scopePath, layers: layer.authoredPath };
          row.selected = selected.some(target => sameEditorTarget(row.target, target));
        }
        // A placement with an in-point shows its definition from that frame on.
        const start = zero + layer.start;
        const end = Math.min(source[1], layer.end === null ? source[1] : zero + layer.end);
        row.range = [Math.max(scope[0], start), Math.min(scope[1], end)];
        const target = row.target?.kind === 'layer' ? row.target : undefined;
        const properties = target ? this.sceneLayerKeys.get(target.layers.join('/')) ?? [] : [];
        row.expandable = layer.children.length + layer.tracks.length + properties.length > 0;
        row.expanded = row.expandable && !this.collapsedLayers.has(id);
        if (!row.expanded) return;
        if (target) addKeyedProperties(row, target, properties, [Math.max(source[0], start), end]);
        layer.tracks.forEach((track, i) => {
          if (properties.some(property => property.name === track.name)) return;
          const property = makeRow('property', id + '/t' + i, track.name, row);
          property.target = row.target;
          for (const k of track.keys) {
            const frame = start + k.frame;
            if (frame < source[0] || frame >= end) continue;
            property.keys.push({ frame, value: k.value });
          }
        });
        addLayers(layer.children, id, row);
      });
    };
    addLayers(this.scopeLayers, 'layer');
    this.rowsHeight = rowsHeight;
    this.scroll = clamp(this.scroll, 0, this.maxScroll());
    if (this.revealSelection) {
      const marked = rows.filter(row => row.selected || row.clips.some(clip => clip.selected));
      let first = marked[0], last = marked.at(-1);
      if (first && last && last.top + last.height - first.top > this.height - bodyTop) {
        const primary = this.editorState?.selection ?? null;
        const clip = clipUnderScope(primary, this.scopePath);
        const owner = marked.find(row => row.clips.some(item => item.placement.path === clip));
        const active = marked.find(row => row.target && sameEditorTarget(row.target, primary)) ?? owner;
        if (active) {
          first = owner && active.top + active.height - owner.top <= this.height - bodyTop ? owner : active;
          last = active;
        }
      }
      if (first && last) {
        const top = first.top - bodyTop;
        this.scroll = clamp(this.scroll, Math.min(top, last.top + last.height - this.height), top);
        this.scroll = clamp(this.scroll, 0, this.maxScroll());
      }
      this.revealSelection = false;
    }
    const visibleRows: Row[] = [];
    for (const row of rows) {
      const top = row.top - this.scroll;
      const visible = top < this.height && top + row.height > bodyTop;
      const mid = top + row.height / 2;
      const picked = this.pickedKeys.get(row.id);
      const keys: KeyMark[] = [];
      for (const key of row.keys) {
        const frame = key.at ?? key.frame;
        const inScope = frame >= scope[0] && frame < scope[1];
        if (inScope && !keyArea && picked?.has(key.frame)) key.selected = true;
        if (!visible || frame < Math.max(first, source[0]) || frame >= Math.min(last, source[1])) continue;
        const x = this.frameToX(frame);
        if (inScope && keyArea) {
          const [left, above, right, below] = keyArea;
          if (x >= Math.max(left, this.gutter) && x <= Math.min(right, this.width) &&
              mid >= Math.max(above, bodyTop) && mid <= Math.min(below, this.height)) key.selected = true;
        }
        keys.push({ ...key, x });
      }
      if (!visible) continue;
      const clips: Clip[] = [];
      for (const clip of row.clips) {
        const { range: [start, end], trimEdge, ...pose } = clip;
        if (end <= first || start >= last) continue;
        const clippedStart = start < first;
        const clippedEnd = end > last;
        const x = this.frameToX(Math.max(first, start));
        const right = this.frameToX(Math.min(last, end));
        if (area) {
          const [x1, y1, x2, y2] = area;
          clip.selected = row.kind === 'lane' && !clip.reference && top < y2 && top + row.height > y1 &&
            Math.max(x, this.frameToX(scope[0])) < x2 && Math.min(right, this.frameToX(scope[1])) > x1;
        }
        const showEdge = (trimEdge === 'start' && !clippedStart) || (trimEdge === 'end' && !clippedEnd);
        clips.push({ ...pose, x, right, selected: clip.selected, ...(showEdge && { trimEdge }),
          ...(clippedStart && { clippedStart: true }), ...(clippedEnd && { clippedEnd: true }) });
      }
      visibleRows.push({ ...row, top, clips, keys });
    }
    this.projectedRows = rows;
    this.projectedSnapTargets = this.projectSnapTargets(rows, visibleRows, scope);
    this.rowSnapshot = undefined;
    const buttons: TimelineLayout['buttons'] = [];
    let right = this.width - 5;
    const button = (action: (typeof buttons)[number]['action'], label: string, width: number) => {
      right -= width;
      buttons.push({ action, label, x: right, width });
      right -= 2;
    };
    if (this.rulerTop > 0) {
      button('fit', 'Fit', 32);
      button('closer', '+', 26);
      button('wider', '−', 26);
      if (use) button('nextUse', 'Use ' + use, 62);
    }
    this.cached = {
      width: this.width,
      height: this.height,
      gutter: this.gutter,
      heights,
      bodyTop,
      rows: visibleRows,
      scopePath: this.scopePath,
      rulerChanges: this.occurrenceChanges.get(this.scopePath) ?? this.unattributedChanges,
      scope,
      source,
      visible: [first, last],
      pixelsPerFrame: this.pixelsPerFrame,
      use,
      buttons,
      breadcrumb: navigation.ancestors.map(item => item.name).join('  ›  '),
    };
    return this.cached;
  }

  hitTest(x: number, y: number): Hit | null {
    const layout = this.layout();
    if (x < 0 || x >= this.width || y < 0 || y >= this.height) return null;
    if (y < this.rulerTop) {
      const btn = layout.buttons.find((b) => x >= b.x && x < b.x + b.width);
      if (btn) return { kind: btn.action };
      return this.scopePath && x < 32 ? { kind: 'up' } : null;
    }
    const time: Hit = { kind: 'time', frame: this.frameAt(x) };
    if (x >= layout.gutter && this.outsideUsedRange(x)) return time;
    if (y < layout.bodyTop) return x < layout.gutter ? null : time;
    const row = layout.rows.find((r) => y >= r.top && y < r.top + r.height);
    if (!row) return x >= this.gutter ? time : null;
    if (x < this.gutter) return { kind: 'row', row };
    // Use the closest key when multiple handles share a few screen pixels.
    let key: KeyMark | undefined;
    for (const candidate of row.keys) {
      if (
        candidate.frame >= layout.scope[0] && candidate.frame < layout.scope[1] &&
        Math.abs(candidate.x - x) <= 6 &&
        (!key || Math.abs(candidate.x - x) < Math.abs(key.x - x))
      )
        key = candidate;
    }
    if (key) return { kind: 'key', row, key };
    let clip: Clip | undefined;
    for (const candidate of row.clips)
      if (!candidate.reference && x >= candidate.x && x < candidate.right) clip = candidate;
    if (!clip) return time;
    // Each end of a clip is a handle, when that end itself is in view and the
    // clip is wide enough to keep a middle to grab.
    const { track, project } = clip.placement;
    if (this.editor && clip.right - clip.x > 3 * edgeGrip) {
      const ends = project[1] + (clip.shift ?? 0) + (clip.grow ?? 0) <= this.last;
      const starts = project[0] + (clip.shift ?? 0) + (clip.front ?? 0) >= this.viewportStart;
      const edge = ends && x >= clip.right - edgeGrip ? 'end' : starts && x < clip.x + edgeGrip ? 'start' : undefined;
      if (edge) {
        // Only the pixels closest to a touching shot are a roll handle.
        const near = edge === 'end' ? x >= clip.right - cutGrip : x < clip.x + cutGrip;
        const cut = track === 'V1' && near && this.sharedCut(row, clip, edge);
        return { kind: 'edge', clip, edge, cut };
      }
    }
    return { kind: 'clip', clip };
  }

  private sharedCut(row: Row, clip: Clip, edge: PlacementEdge) {
    if (this.move?.settling) {
      // A new press hits the released edit's drawn edges while its reply is pending.
      const first = (item: Clip) => item.placement.project[0] + (item.shift ?? 0) + (item.front ?? 0);
      const last = (item: Clip) => item.placement.project[1] + (item.shift ?? 0) + (item.grow ?? 0);
      return row.clips.some(other => other !== clip &&
        (edge === 'end' ? first(other) === last(clip) : last(other) === first(clip)));
    }
    const lane = this.lane(clip.placement.path);
    const at = lane.indexOf(clip.placement);
    const [start, end] = clip.placement.local;
    return edge === 'end' ? lane[at + 1]?.local[0] === end : lane[at - 1]?.local[1] === start;
  }

  /** The clips of the lanes a rectangle touches, from the top lane down and left to right. */
  private covered(rows: Row[], [left, top, right, bottom]: [number, number, number, number]) {
    const [start, end] = this.scopeRange();
    return rows.filter(row => row.kind === 'lane' && row.top < bottom && row.top + row.height > top)
      .flatMap(row => row.clips.filter(clip => !clip.reference &&
        Math.max(clip.x, this.frameToX(start)) < right && Math.min(clip.right, this.frameToX(end)) > left));
  }

  private seek(frame: number, phase: SeekIntent['phase'], previewSource = true) {
    this.playbackEnd = undefined;
    this.hoverPoint = null;
    this.hoverFrame = null;
    this.hoverSnap = null;
    const source = previewSource ? this.sourceSample(frame) : undefined;
    if (source) this.sourceCursor = frame;
    else {
      this.sourceCursor = undefined;
      this.cursor = clamp(frame, 0, this.duration - 1);
    }
    this.changed(false);
    this.sendSeek({ frame: this.cursor, phase, ...(source && { source }) });
  }

  /** Park at a frame on the current ruler. */
  seekTo(frame: number) {
    const [start, end] = this.sourceRange();
    this.seek(clamp(frame, start, end - 1), 'exact');
  }

  setPlaybackFrame(frame: number) {
    if (this.drag || this.pressed) return;
    this.playbackEnd = undefined;
    this.sourceCursor = undefined;
    this.hoverPoint = null;
    this.hoverFrame = null;
    this.hoverSnap = null;
    this.cursor = clamp(frame, 0, this.duration - 1);
    this.changed(false);
  }

  /** The picture frame on the timeline ruler, including unused source time. */
  get previewFrame() { return this.sourceCursor ?? this.cursor; }

  get completedPlayback() { return this.playbackEnd === this.cursor + 1 && this.sourceCursor === undefined; }

  /** The visual playhead position in project frame units, including the exclusive end. */
  get playheadPosition() {
    return this.completedPlayback ? this.cursor + 1 : this.previewFrame;
  }

  /** Move the line to the end after the final picture has completed playback. */
  finishPlayback() {
    const end = this.scopeRange()[1];
    if (this.playbackEnd === end || this.dragging || this.cursor !== end - 1) return;
    this.playbackEnd = end;
    this.changed(false);
  }

  selectRow(id: string) {
    this.layout();
    const row = this.projectedRows.find(item => item.id === id);
    if (!row) return;
    if (this.editor) {
      if (row.target) this.selectTarget(row.target);
    } else this.selection = { id };
    if (row.expandable) this.setRowExpanded(id, !row.expanded);
    else this.changed(!this.editor);
  }

  /** Select editor targets without changing the disclosure state of their rows. */
  selectTarget(target: EditorTarget | EditorTarget[]) {
    this.editor?.select(target);
  }

  /** Set a track's enabled state through the active editor scope. */
  setTrackEnabled({ scope, track }: { scope: string; track: string }, enabled: boolean) {
    if (scope !== this.shownScope) return;
    const current = this.editorState?.tracks.find(item => item.scope === scope && item.track === track);
    if (current?.editable && current.enabled !== enabled) this.editor?.setTrackEnabled(scope, track, enabled);
  }

  toggleTrack(id: string) {
    this.layout();
    const track = this.projectedRows.find(row => row.id === id)?.track;
    if (track) this.setTrackEnabled(track, !track.enabled);
  }

  navigate(action: TimelineAction) {
    switch (action) {
      case 'up':
        this.up();
        break;
      case 'fit':
        this.fit();
        break;
      case 'closer':
        this.zoom(0.5);
        break;
      case 'wider':
        this.zoom(2);
        break;
      case 'nextUse': {
        const place = this.placements.get(this.scopePath);
        const uses = place?.definition && this.uses.get(place.definition);
        if (!place || !uses || uses.length < 2) return;
        const next = uses[(uses.indexOf(place) + 1) % uses.length]!;
        const local = this.cursor - place.project[0];
        if (!this.enter(next.path)) return;
        this.seek(clamp(next.project[0] + local, next.project[0], next.project[1] - 1), 'exact', false);
        break;
      }
    }
  }

  beginScrub(x: number, defer = false) {
    this.clearClipClicks();
    if (defer) this.scrubPress = { x };
    else this.startScrub(x, false);
  }

  private startScrub(x: number, click: boolean) {
    this.drag = { startX: x, x, snapped: false, click };
    this.seek(click ? this.frameForClick(x) : this.frameAt(x), 'scrub');
  }

  private scrubTo(x: number, phase: SeekIntent['phase']) {
    const drag = this.drag!;
    drag.x = x;
    drag.click &&= Math.abs(x - drag.startX) < moveThreshold;
    const snap = this.snapEnabled && x !== drag.startX ? this.timelineSnap(x, false) : null;
    const frame = snap ? this.frameAt(this.frameToX(snap.frame)) : drag.click ? this.frameForClick(x) : this.frameAt(x);
    if (phase === 'exact') {
      this.drag = undefined;
      this.seek(frame, phase);
      return true;
    }
    const snapChanged = drag.snapped !== (snap !== null);
    drag.snapped = snap !== null;
    if (frame !== this.previewFrame || this.hoverFrame !== null) {
      this.seek(frame, phase);
      return true;
    }
    if (snapChanged) this.changed(false);
    return snapChanged;
  }

  /** Start the gesture and report whether to capture the pointer. Alt swaps the shot-edge edit. */
  pointerDown(x: number, y: number, alternate = false, deferScrub = false) {
    const hit = this.hitTest(x, y);
    // Keep the shown snap through release, even if pressing the clip clears the skim.
    const boundary = this.skimBoundary;
    const snapFrame = boundary !== null && x <= this.frameToX(this.sourceRange()[1]) &&
      Math.abs(x - this.frameToX(boundary)) <= snapDistance ? this.skimFrame ?? undefined : undefined;
    const clipPress = hit?.kind === 'edge' || hit?.kind === 'clip'
      ? { path: hit.clip.placement.path, kind: hit.kind, x, y, snapFrame } : undefined;
    const edge = hit?.kind === 'edge' ? hit.edge : undefined;
    const mode = hit?.kind === 'edge' ? edgeMode(this.editing, hit.clip.placement.track, alternate, hit.cut) : undefined;
    if (this.editor && this.move?.settling && clipPress && (hit?.kind === 'clip' || hit?.kind === 'edge')) {
      const { placement, shift, front } = hit.clip;
      const delta = (shift ?? 0) + (front ?? 0);
      const shiftedStart = delta && placement.path !== this.move.current ? placement.project[0] + delta : undefined;
      const input: PlacementInput = { press: clipPress, placement, scope: this.scopePath, shiftedStart, edge, mode };
      this.queuedPlacementInputs.push(input);
      this.heldPlacementInput = input;
      return true;
    }
    this.clipPress = clipPress;
    if (this.clipPress?.kind !== 'clip') this.lastClipClick = undefined;
    if (this.heldKey) {
      this.heldKey = null;
      this.changed();
    }
    if (!hit) return false;
    if (this.pickedKeys.size && (hit.kind === 'clip' || hit.kind === 'edge' || hit.kind === 'row' || hit.kind === 'key')) {
      this.pickedKeys.clear();
      this.changed();
    }
    switch (hit.kind) {
      case 'up':
      case 'fit':
      case 'closer':
      case 'wider':
      case 'nextUse':
        this.navigate(hit.kind);
        break;
      case 'row':
        this.selectRow(hit.row.id);
        break;
      case 'clip': {
        const p = hit.clip.placement;
        if (this.editor) {
          this.clearSkim();
          this.press(p, x, y);
        } else {
          this.selection = { id: p.path };
          this.seek(snapFrame ?? this.frameForClick(x), 'exact');
        }
        break;
      }
      case 'edge': {
        this.clearSkim();
        this.press(hit.clip.placement, x, y, edge, mode);
        break;
      }
      case 'key': {
        const { target } = hit.row;
        if (!this.editor) this.selection = { id: hit.row.id, frame: hit.key.frame };
        else if (this.editor.moveKey && hit.key.property && target?.kind === 'layer') {
          if (!this.keyDrag) {
            const { occurrence, layers } = target;
            this.heldKey = { layer: { occurrence, layers }, property: hit.key.property, frame: hit.key.frame };
            const keys = this.projectedRows.find(row => row.id === hit.row.id)?.keys ?? [];
            const occupied = new Set(keys.filter(key => key.frame !== hit.key.frame).map(key => key.frame));
            this.keyDrag = { ...this.heldKey, row: hit.row.id, occupied, to: hit.key.frame, x, y, tap: true, active: false, sent: false };
            this.changed();
          }
        } else if (target) this.editor.select(target);
        this.seek(hit.key.frame, 'exact');
        break;
      }
      case 'time': {
        // The ruler scrubs. Below it, a drag draws a marquee and a click moves the playhead.
        if (y >= this.bodyTop && !this.outsideUsedRange(x)) {
          const row = this.layout().rows.find(row => y >= row.top && y < row.top + row.height);
          const keys = row ? row.kind !== 'lane' : this.scopeLayers.length > 0;
          if (keys || this.editor) {
            this.band = { from: [x, y], to: [x, y], active: false, kind: keys ? 'keys' : 'clips', snapFrame };
            break;
          }
        }
        if (snapFrame !== undefined || deferScrub) this.scrubPress = { x, snapFrame };
        else this.startScrub(x, true);
        break;
      }
    }
    return this.clipPress !== undefined || this.dragging;
  }

  pointerMove(x: number, y?: number) {
    if (this.heldPlacementInput) {
      const input = this.heldPlacementInput;
      const sample = { x, y };
      input.last = sample;
      const dy = (y ?? input.press.y) - input.press.y;
      if (Math.hypot(x - input.press.x, dy) >= moveThreshold) input.travelled = true;
      if (Math.hypot(x - input.press.x, input.edge || input.placement.track === 'V1' ? 0 : dy) >= moveThreshold)
        input.crossed ??= sample;
      return;
    }
    this.movePointer(x, y);
  }

  private movePointer(x: number, y?: number) {
    const scrubPress = this.scrubPress;
    if (scrubPress !== undefined) {
      if (Math.abs(x - scrubPress.x) >= moveThreshold) {
        this.scrubPress = undefined;
        this.drag = { startX: scrubPress.x, x, snapped: false, click: false };
        this.scrubTo(x, 'scrub');
      }
      return;
    }
    const press = this.clipPress;
    // A drag invalidates the pair even if the pointer returns to the original point.
    if (press && Math.hypot(x - press.x, (y ?? press.y) - press.y) >= moveThreshold) this.clearClipClicks();
    const band = this.band;
    const key = this.keyDrag;
    if (key && !key.sent) {
      key.tap &&= Math.hypot(x - key.x, (y ?? key.y) - key.y) < moveThreshold;
      key.active ||= Math.abs(x - key.x) >= moveThreshold;
      if (key.active) this.moveKeyTo(x);
    } else if (band) {
      band.to = [x, y ?? band.to[1]];
      band.active ||= Math.hypot(band.to[0] - band.from[0], band.to[1] - band.from[1]) >= moveThreshold;
      if (band.active) this.changed();
    } else if (this.pressed) this.dragPlacementTo(x, y);
    else if (this.drag) this.scrubTo(x, 'scrub');
  }

  private moveKeyTo(x: number) {
    const key = this.keyDrag!;
    key.lastX = x;
    const [start, end] = this.scopeRange();
    const last = Math.max(start, Math.ceil(Math.min(this.last, end)) - 1);
    const first = Math.min(Math.ceil(Math.max(start, this.viewportStart)), last);
    // Keep the original grab offset, just as the playhead handle does.
    const position = this.frameToX(key.frame) + x - key.x;
    const snap = this.snapEnabled ? snapToTimeline(position, frame => this.frameToX(frame), [first, last],
      this.keyDragSnapTargets(key)) : null;
    const to = clamp(Math.round(snap?.frame ?? this.frameAtExact(position)), first, last);
    const snappedFrame = snap ? to : undefined;
    if (to === key.to && snappedFrame === key.snappedFrame) return false;
    key.to = to;
    key.snappedFrame = snappedFrame;
    this.changed();
    return true;
  }

  /**
   * Remember a pressed clip and where it may go. An overlay or a sound may start
   * wherever its lane and scope leave room. A shot may start anywhere in its scope
   * and lands between two of the other shots.
   */
  private press(placement: Placement, x: number, y: number, edge?: PlacementEdge, mode: TrimMode = 'trim') {
    const scope = this.placements.get(this.scopePath);
    // A use that shows a window of its composition lists only the rows in the
    // window, so the limits and positions here would be those of a part. The
    // engine moves such a row by command. Dragging it waits for a timeline that
    // shows the whole composition around the window.
    const whole = scope?.definition ? this.snapshot.definitions[scope.definition]?.duration : undefined;
    if (scope && whole !== undefined &&
        ((scope.in ?? 0) !== 0 || scope.project[1] - scope.project[0] !== whole)) return;
    const move = pressPlacement(placement, {
      scope: this.scopePath,
      duration: scope ? scope.local[1] - scope.local[0] : this.duration,
      lane: this.lane(placement.path),
      siblings: scope ? scope.children ?? [] : this.snapshot.placements,
    }, { x, y, edge, mode });
    if (!move) return;
    this.move = move;
    const [from, end] = placement.local;
    if (move.kind !== 'reorder') {
      // Trims drive the playhead and live replies update clip positions. Use
      // the stationary targets from the beginning of the gesture throughout.
      const anchors = new Set([this.cursor]);
      for (const target of this.visibleSnapTargets()) {
        if (target.occurrence === placement.path) continue;
        const other = target.occurrence ? this.placements.get(target.occurrence) : undefined;
        if (move.kind === 'ripple' && other && (other.local[0] >= end ||
            (edge === 'start' && other.track !== 'V1' && other.local[0] >= from))) continue;
        // Placement commands accept whole frames, even for cues on a time clock.
        anchors.add(Math.round(target.frame));
      }
      move.snapFrames = [...anchors].sort((a, b) => a - b);
    }
  }

  private dragPlacementTo(x: number, y?: number) {
    const move = this.pressed!;
    const slide = move.kind === 'slide';
    const vertical = slide && y !== undefined ? y - move.grabY : 0;
    const began = !move.active;
    if (began) {
      if (Math.hypot(x - move.grab, vertical) < moveThreshold) return;
      move.active = true;
      if (move.edge) this.editor!.beginPlacementMove(move.path, move.edge, move.kind);
      else this.editor!.beginPlacementMove(move.path);
    }
    const lane = slide && vertical !== 0 && y !== undefined && y >= this.bodyTop
      ? this.layout().rows.find(row => row.kind === 'lane' && y >= row.top && y < row.top + row.height)
      : undefined;
    const pose = placementAtPointer(move, {
      x, pixelsPerFrame: this.pixelsPerFrame, visible: [this.viewportStart, this.last],
      hoveredTrack: lane?.label, siblings: this.siblings(move.current),
    });
    const wasBlocked = move.blocked;
    move.blocked = !pose;
    if (!pose) {
      if (began || !wasBlocked) this.changed(false);
      return;
    }
    const { start, target, track, snappedFrame } = pose;
    if (began || wasBlocked || start !== move.shown || target !== move.target || track !== move.targetTrack || snappedFrame !== move.snappedFrame) {
      move.shown = start;
      move.target = target;
      move.targetTrack = track;
      move.snappedFrame = snappedFrame;
      this.changed();
    }
    const reorder = move.kind === 'reorder';
    const destination = reorder ? target : start;
    if (destination === (move.sent ?? (reorder ? move.index : move.from)) && track === move.sentTrack) return;
    move.sent = destination;
    move.sentTrack = track;
    this.editor!.updatePlacementMove(reorder ? { index: target }
      : move.edge === 'end' ? { end: start } : { start, ...(track && { track }) });
  }

  private endMove(commit: boolean) {
    const move = this.pressed;
    if (!move) return;
    if (!move.active) {
      this.move = undefined;
      return;
    }
    if (move.blocked || (move.shown === move.from && move.target === move.index && move.targetTrack === undefined)) commit = false;
    // Hold the released position, or the first one, until the engine has installed it.
    move.settling = true;
    if (!commit) {
      move.shown = move.from;
      move.target = move.index;
      move.targetTrack = undefined;
    } else if (move.kind === 'reorder') {
      // A released shot drops into the gap that was held open for it.
      move.shown = reorderStart(move, move.target);
    }
    const settled = commit ? this.editor!.finishPlacementMove() : this.editor!.cancelPlacementMove();
    this.changed();
    const finish = () => {
      if (this.move !== move) return;
      this.move = undefined;
      this.changed();
      this.resumePlacementInputs();
    };
    if (!settled) {
      finish();
      return;
    }
    const pending = settled.then(finish, finish).finally(() => {
      if (this.settlingPlacement === pending) this.settlingPlacement = undefined;
    });
    this.settlingPlacement = pending;
    return pending;
  }

  private resumePlacementInputs() {
    while (!this.move && !this.drag && !this.scrubPress && !this.band && (!this.keyDrag || this.keyDrag.sent)) {
      const input = this.queuedPlacementInputs.shift();
      if (!input) return;
      if (this.heldPlacementInput === input) this.heldPlacementInput = undefined;
      if (input.scope !== this.scopePath) continue;
      const { press, shiftedStart, placement, edge, mode, crossed, last, release } = input;
      // The engine returns the edited clip's address. For a sibling shifted
      // by a ripple, roll or reorder, find the clip at its projected start.
      const shifted = shiftedStart === undefined ? undefined : this.siblings(press.path).find(candidate =>
        candidate.track === placement.track && candidate.project[0] === shiftedStart &&
        candidate.name === placement.name && candidate.definition === placement.definition);
      const accepted = shifted ?? this.placements.get(press.path);
      if (!accepted) continue;
      if (input.travelled) this.clearClipClicks();
      else {
        this.clipPress = { ...press, path: accepted.path };
        if (press.kind !== 'clip') this.lastClipClick = undefined;
      }
      this.heldKey = null;
      this.clearSkim();
      this.press(accepted, press.x, press.y, edge, mode);
      const terminal = release ?? last;
      const dy = !terminal || edge || placement.track === 'V1' ? 0 : (terminal.y ?? press.y) - press.y;
      if (crossed && terminal && Math.hypot(terminal.x - press.x, dy) < moveThreshold)
        this.movePointer(crossed.x, crossed.y);
      if (release) this.finishPointer(release.x, release.y, release.time);
      else if (last) this.movePointer(last.x, last.y);
    }
  }

  private releasePlacementInput(x?: number, y?: number, time = performance.now()) {
    const input = this.heldPlacementInput;
    if (!input) return false;
    this.heldPlacementInput = undefined;
    if (x === undefined) this.queuedPlacementInputs = this.queuedPlacementInputs.filter(queued => queued !== input);
    else input.release = { x, y, time };
    return true;
  }

  private clearClipClicks() {
    this.clipPress = undefined;
    this.lastClipClick = undefined;
  }

  private finishClipClick(x: number, y: number, time: number) {
    const press = this.clipPress;
    if (!press) return;
    const previous = this.lastClipClick;
    this.clearClipClicks();
    const hit = this.hitTest(x, y);
    if ((hit?.kind !== 'clip' && hit?.kind !== 'edge') || hit.clip.placement.path !== press.path) return;
    // A completed click owns selection. A drag selects as part of its edit in the session.
    this.editor?.select({ kind: 'placement', occurrence: press.path });
    if (press.kind !== 'clip' || hit.kind !== 'clip') return;
    if (this.editor) this.seek(press.snapFrame ?? this.frameForClick(press.x), 'exact');
    if (previous?.path === press.path && time >= previous.time && time - previous.time <= doubleClickMs &&
        Math.hypot(x - previous.x, y - previous.y) < moveThreshold) this.enter(press.path);
    else this.lastClipClick = { ...press, x, y, time };
  }

  cancelDrag() {
    this.releasePlacementInput();
    this.scrubPress = undefined;
    this.clearClipClicks();
    if (this.band) {
      this.band = undefined;
      this.changed();
    }
    if (this.pressed) this.endMove(false);
    if (this.keyDrag && !this.keyDrag.sent) {
      this.keyDrag = undefined;
      this.changed();
    }
    if (this.drag) {
      this.drag = undefined;
      this.seek(this.cursor, 'exact');
    }
    this.resumePlacementInputs();
    if (this.settlingPlacement) return this.waitForPlacementEdits();
  }

  private async waitForPlacementEdits() {
    // Settling one released edit can start another that was already entered.
    while (this.settlingPlacement) await this.settlingPlacement;
  }

  pointerUp(x?: number, y?: number, time = performance.now()) {
    if (this.releasePlacementInput(x, y, time)) return;
    this.finishPointer(x, y, time);
    this.resumePlacementInputs();
  }

  private finishPointer(x: number | undefined, y: number | undefined, time: number) {
    if (x === undefined || y === undefined) this.clearClipClicks();
    if (x !== undefined && !this.drag) this.movePointer(x, y);
    if (this.scrubPress !== undefined) {
      const { snapFrame } = this.scrubPress;
      this.scrubPress = undefined;
      if (x !== undefined) this.seek(snapFrame ?? this.frameForClick(x), 'exact');
      return;
    }
    const band = this.band;
    const key = this.keyDrag;
    if (key && !key.sent) {
      if (x === undefined || key.to === key.frame) {
        this.keyDrag = undefined;
        if (x !== undefined && y !== undefined && key.tap)
          this.editor!.select({ kind: 'layer', ...key.layer });
        this.changed();
        return;
      }
      key.sent = true;
      this.heldKey = { layer: key.layer, property: key.property, frame: key.to };
      this.changed(false);
      const settled = () => {
        if (this.keyDrag !== key) return;
        this.keyDrag = undefined;
        this.changed();
      };
      void Promise.resolve(this.editor!.moveKey!(key.layer, key.property, key.frame, key.to)).then(settled, settled);
      return;
    }
    if (band) {
      const area = this.marquee;
      const keyRows = x !== undefined && area && band.kind === 'keys' ? this.layout().rows : null;
      this.band = undefined;
      if (x === undefined) this.changed();
      else if (keyRows) {
        this.pickedKeys.clear();
        if (!this.editor) this.selection = null;
        for (const row of keyRows) {
          const frames = row.keys.filter(key => key.selected).map(key => key.frame);
          if (frames.length) this.pickedKeys.set(row.id, new Set(frames));
        }
        this.changed();
      } else if (area) {
        // The marquee replaces the selection with what it covered.
        this.pickedKeys.clear();
        const clips = this.covered(this.layout().rows, area);
        this.picked = new Set(clips.map(clip => clip.placement.path));
        this.editor!.select(clips.map(clip => ({ kind: 'placement' as const, occurrence: clip.placement.path })));
        this.changed();
      } else {
        // A click on the empty part of a lane moves the playhead and lets go of the selection.
        if (this.pickedKeys.size) {
          this.pickedKeys.clear();
          this.changed();
        }
        if (this.editorState?.selections.length) this.editor!.select([]);
        this.seek(band.snapFrame ?? this.frameForClick(x), 'exact');
      }
      return;
    }
    if (this.pressed) this.endMove(x !== undefined);
    if (x !== undefined && y !== undefined) this.finishClipClick(x, y, time);
    if (!this.drag) return;
    if (x !== undefined) this.scrubTo(x, 'exact');
    else {
      this.drag = undefined;
      this.seek(this.cursor, 'exact');
    }
  }

  keyboard(key: string, shift = false, command = false) {
    const [start, end] = this.sourceRange();
    switch (key) {
      case 'ArrowLeft':
      case 'ArrowRight': {
        const skim = this.skimFrame;
        const frame = skim ?? this.previewFrame;
        const position = this.playheadPosition;
        const atEnd = skim === null && this.completedPlayback;
        const direction = key === 'ArrowLeft' ? -1 : 1;
        if (command) this.jumpToSnap(frame, direction);
        else if (!atEnd || direction < 0 || position < end) {
          this.seek(clamp((atEnd && direction < 0 ? position : frame) + direction * (shift ? 10 : 1), start, end - 1), 'exact');
        }
        break;
      }
      case 'ArrowDown':
        this.scrollRows(this.heights.row);
        break;
      case 'ArrowUp':
        this.scrollRows(-this.heights.row);
        break;
      case 'PageDown':
        this.scrollRows(this.bodyHeight);
        break;
      case 'PageUp':
        this.scrollRows(-this.bodyHeight);
        break;
      case 'Home':
        this.seek(start, 'exact');
        break;
      case 'End':
        this.seek(end - 1, 'exact');
        break;
      case '+':
      case '=':
        this.zoom(0.5);
        break;
      case '-':
        this.zoom(2);
        break;
      case 'Escape':
        if (this.heldPlacementInput || this.clipPress || this.moving || this.band || (this.keyDrag && !this.keyDrag.sent)) {
          this.cancelDrag();
          break;
        }
        if (this.pickedKeys.size) {
          this.pickedKeys.clear();
          this.changed();
          break;
        }
        this.up();
        break;
      // Backspace removes what is selected, as Delete does. Escape leaves a scope.
      case 'Enter':
        if (this.editor) {
          const selected = this.editorState?.selection;
          return selected?.kind === 'placement' && this.enter(selected.occurrence);
        }
        return !!this.selection && this.enter(this.selection.id);
      default:
        return false;
    }
    return true;
  }
}
