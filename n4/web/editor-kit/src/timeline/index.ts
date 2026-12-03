import type { EditorState, EditorTarget, FontReport, MarkerSpan, PlacementDestination, PlacementEdge, RevisionChange, TimelineMarker, TrimMode } from '../client/types.ts';
import { sameEditorTarget } from '../client/types.ts';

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
  definitions: Record<string, { file?: string; layers: Layer[]; duration?: number; rows?: Placement[] }>;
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
  frame: number;
  phase: 'scrub' | 'exact';
}
export interface TimelineEditorActions {
  /** One target, or the clips a marquee covered with the primary first. An empty list clears. */
  select(target: EditorTarget | EditorTarget[]): void;
  enterScope(scope: string): void;
  setTrackEnabled(scope: string, track: string, enabled: boolean): void;
  addMarker?(scope: string, occurrence: string | undefined, span: MarkerSpan, label?: string): Promise<void>;
  setMarker?(marker: TimelineMarker, span: MarkerSpan, label?: string): Promise<void>;
  /**
   * Slide a V2 or A1 placement to a start in its enclosing scope, move a V1 placement
   * among the shots, or with an edge, trim where a V2 or A1 placement ends.
   */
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
/**
 * Which edit a pointer gesture on a shot performs. The engine has every model.
 * A host picks the one its users know and can change it at any time.
 */
export interface EditingModel {
  /** Dragging one end of a shot. */
  shotEdge: 'trim' | 'ripple';
  /** The same with the alternate key held. */
  shotEdgeAlternate: 'trim' | 'ripple';
  /** Dragging the centre of a cut between two touching shots. Without it the centre belongs to the edges. */
  cut?: 'roll';
  /** Letting something go over V1: it goes in between two shots, or over what is there. */
  drop: 'insert' | 'overwrite';
  /** The same with the alternate key held. */
  dropAlternate: 'insert' | 'overwrite';
  /** What Delete does to a shot. */
  remove: RemoveChoice;
  /** The same with Shift or the alternate key held. */
  removeAlternate: RemoveChoice;
}
/**
 * How the film meets a removed shot. With `close` it moves up to fill the gap.
 * With `attached`, an overlay or a sound that starts under the shot goes with it.
 */
export interface RemoveChoice { close: boolean; attached: boolean }
/** Final Cut Pro and iMovie: the film closes up behind a trimmed shot. A gap is the deliberate act. */
export const magneticEditing: EditingModel = {
  shotEdge: 'ripple', shotEdgeAlternate: 'trim', cut: 'roll', drop: 'insert', dropAlternate: 'overwrite',
  // Delete closes up and takes connected clips. Shift-Delete leaves a gap, and they stay over it.
  remove: { close: true, attached: true }, removeAlternate: { close: false, attached: false },
};
/** Premiere, Resolve and Kdenlive: an edge moves alone. A ripple is the deliberate act. */
export const trackEditing: EditingModel = {
  shotEdge: 'trim', shotEdgeAlternate: 'ripple', cut: 'roll', drop: 'overwrite', dropAlternate: 'insert',
  // Delete leaves a gap. The ripple delete closes it, and removes nothing on another track.
  remove: { close: false, attached: false }, removeAlternate: { close: true, attached: false },
};

interface PlacementDrag {
  path: string;
  /** Its address in the snapshot shown now. Every accepted step of a move changes it. */
  current: string;
  scope: string;
  track: string;
  /**
   * An overlay or a sound slides, and lands on another track where its own is taken.
   * A shot trades places with the other shots. An edge trims, ripples or rolls:
   * `from`, `range` and `shown` are then the frame the edge is dragged to.
   */
  kind: 'slide' | 'reorder' | TrimMode;
  edge?: PlacementEdge;
  /** For a roll, the position on the lane of the shot before the cut. */
  before?: number;
  /**
   * For a ripple, where every clip of the scope started when the gesture began,
   * by track in lane order, and where the shot ended. The film after the shot is
   * drawn from these, whatever the engine has accepted so far.
   */
  rest?: Map<string, number[]>;
  end?: number;
  /** The first film frame of the enclosing scope. */
  origin: number;
  /** Position on its lane when pressed. */
  index: number;
  /** Where a reordered shot goes among the other shots. */
  target: number;
  length: number;
  grab: number;
  from: number;
  range: FrameRange;
  /** The start drawn now. It follows the pointer without waiting for the engine. */
  shown: number;
  sent?: number;
  active: boolean;
  /** The engine has acknowledged this gesture. */
  began?: boolean;
  /** Released or cancelled. The clip holds its place until the engine catches up. */
  settling?: boolean;
}
export interface Clip {
  placement: Placement;
  x: number;
  right: number;
  changedRanges: FrameRange[];
  selected?: boolean;
  /** Frames between where a moving clip is drawn and where the accepted revision has it. */
  shift?: number;
  /** The clip in the hand. It is drawn over the clips that make room for it. */
  lifted?: boolean;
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
/** Pointer distance inside a clip's end that grabs the edge. */
export const edgeGrip = 6;
/** Pointer distance from a cut between two touching shots that grabs the cut itself. */
export const cutGrip = 2;

export type Hit =
  | { kind: 'clip'; clip: Clip }
  | { kind: 'edge'; clip: Clip; edge: PlacementEdge; cut?: boolean }
  | { kind: 'key'; row: Row; key: KeyMark }
  | { kind: 'row'; row: Row }
  | { kind: 'time'; frame: number }
  | { kind: TimelineAction };

export type TimelineAction = 'up' | 'fit' | 'closer' | 'wider' | 'nextUse';

export interface TimelineLayout {
  width: number;
  height: number;
  gutter: number;
  rows: Row[];
  /** Continuous project-frame coordinates, including partially visible frames. */
  visible: FrameRange;
  pixelsPerFrame: number;
  scope: FrameRange;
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
/** Pointer travel that turns a click on a clip into a slide. */
export const moveThreshold = 4;
const doubleClickMs = 350;
type ClipPress = { path: string; kind: 'clip' | 'edge'; x: number; y: number };

function clamp(n: number, lo: number, hi: number) {
  return Math.max(lo, Math.min(n, hi));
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
  private sendSkim?: (frame: number | null) => void;
  private skimmingEnabled = true;
  private hoverFrame: number | null = null;
  private placements = new Map<string, Placement>();
  private uses = new Map<string, Placement[]>();
  private occurrenceChanges = new Map<string, FrameRange[]>();
  private unattributedChanges: FrameRange[] = [];
  private scopePath = '';
  private openLayers = new Set<string>();
  private first = 0;
  private span: number;
  private width = 800;
  private height = 260;
  private gutterWidth: number | undefined;
  private scroll = 0;
  private rowsHeight = 0;
  private listeners = new Set<() => void>();
  private cached?: TimelineLayout;
  private drag = false;
  // A clip can be clicked even when it cannot be moved, for example a lone V1 shot.
  private clipPress?: ClipPress;
  private lastClipClick?: ClipPress & { time: number };
  // A press on an overlay or sound clip. It becomes a slide past the threshold.
  private move?: PlacementDrag;
  // A press on the empty part of the lanes. Past the threshold it is a marquee.
  private band?: { from: [number, number]; to: [number, number]; active: boolean };
  // The clips a marquee selected, shown until the engine's selection arrives.
  private picked?: Set<string>;
  private layerKeys: KeyedLayer[] = [];
  // A pressed key. Past the threshold its mark follows the pointer, and once
  // released it stays there until the engine has moved it.
  private keyDrag?: KeyAddress & { to: number; x: number; y: number; tap: boolean; active: boolean; sent: boolean };
  /** The key a press last held. A host takes it away on Delete. */
  heldKey: KeyAddress | null = null;
  /** The edit a drag on a shot's edge performs. A host may assign another model at any time. */
  editing: EditingModel = magneticEditing;
  private editor?: TimelineEditorActions;
  private editorState?: EditorState;
  private revealSelection = false;
  cursor = 0;
  selection: { id: string; frame?: number } | null = null;

  constructor(
    snapshot: Inspection,
    onSeek: (intent: SeekIntent) => void,
    onSkim?: (frame: number | null) => void,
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
    // While an edge is in the hand the playhead rides it locally.
    const frameChanged = !keepPlayhead && !this.drag && !this.trimming && this.cursor !== frame;
    if (frameChanged) this.cursor = frame;
    const selectionChanged = prior?.selections.length !== state.selections.length ||
      state.selections.some((target, index) => !sameEditorTarget(prior?.selections[index], target));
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
          for (const id of found?.ancestry ?? []) this.openLayers.add(id);
        }
      }
      const target = state.selection;
      if (target.kind === 'layer' || target.kind === 'placement') {
        const placement = this.placements.get(target.occurrence);
        if (placement && placement.project[0] < this.scopeRange()[1] &&
            placement.project[1] > this.scopeRange()[0] &&
            (placement.project[0] >= this.last || placement.project[1] <= this.first)) {
          const [lo, hi] = this.scopeRange();
          this.first = clamp(placement.project[0], lo, hi - this.span);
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
    else if (frameChanged) this.changed(false);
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
    return this.drag || this.pressed !== undefined || this.band !== undefined ||
      (this.keyDrag !== undefined && !this.keyDrag.sent);
  }
  /** True once a pressed key has started to move. */
  get movingKey() {
    return !!this.keyDrag?.active;
  }

  /** The keys of the selected layers that the editor can move. They show under each layer's clip. */
  setLayerKeys(keys: KeyedLayer[]) {
    this.layerKeys = keys;
    if (this.keyDrag?.sent) this.keyDrag = undefined;
    const held = this.heldKey;
    if (held && !this.keysOf(held.layer)?.properties.some(property =>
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
  /** True once a pressed clip has started to slide. */
  get moving() {
    return !!this.pressed?.active;
  }
  /** True while an edge of a clip or a cut is being dragged. */
  get trimming() {
    return !!this.pressed?.active && this.pressed.edge !== undefined;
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

  skimAt(x: number) {
    if (!this.sendSkim || !this.skimmingEnabled || this.drag) return;
    const frame = this.frameAt(x);
    if (this.hoverFrame === frame) return;
    this.hoverFrame = frame;
    this.changed(false);
    this.sendSkim(frame);
  }

  clearSkim() {
    if (this.hoverFrame === null) return;
    this.hoverFrame = null;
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
    this.snapshot = snapshot;
    this.index();
    this.changed();
  }

  /** `moving` is the address of the placement being moved in the new snapshot. */
  replace(snapshot: Inspection, change?: RevisionChange, moving?: string) {
    if (this.move && moving !== undefined) this.move.current = moving;
    const range = this.scopeRange();
    const fitted = this.first === range[0] && this.span === range[1] - range[0];
    const prior = this.placements.get(this.scopePath);
    const before = prior?.definition ? this.snapshot.definitions[prior.definition]?.layers ?? [] : [];
    this.snapshot = snapshot;
    this.index();
    this.review(change);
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
    const [lo, hi] = scope;
    this.span = fitted ? hi - lo : Math.min(hi - lo, this.span);
    this.first = clamp(this.first, lo, hi - this.span);
    const place = this.placements.get(this.scopePath);
    const after = place?.definition ? snapshot.definitions[place.definition]?.layers ?? [] : [];
    for (const id of this.openLayers)
      if (!sameLayerRow(id, before, after, scope, undefined, scope[0] - (place?.in ?? 0))) this.openLayers.delete(id);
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

  /** Set the fixed track-label width, or return to a width based on the layout. */
  setGutterWidth(width?: number) {
    const gutter = Number.isFinite(width) ? width : undefined;
    if (gutter === this.gutterWidth) return;
    this.gutterWidth = gutter;
    this.changed();
  }

  resize(width: number, height: number) {
    this.width = Math.max(1, width);
    this.height = Math.max(1, height);
    this.changed();
  }

  private scopeRange(): FrameRange {
    return this.placements.get(this.scopePath)?.project ?? [0, this.duration];
  }

  private get gutter() {
    return this.gutterWidth === undefined
      ? Math.min(210, Math.floor(this.width * 0.31))
      : clamp(this.gutterWidth, 0, this.width - 1);
  }

  private get last() {
    return Math.min(this.first + this.span, this.scopeRange()[1]);
  }

  private get pixelsPerFrame() {
    return (this.width - this.gutter) / this.span;
  }

  enter(path: string) {
    if (path && !this.placements.has(path)) return false;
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
    this.scopePath = path;
    this.openLayers.clear();
    this.selection = null;
    this.drag = false;
    this.endMove(false);
    this.scroll = 0;
    this.clearSkim();
    const [lo, hi] = this.scopeRange();
    this.first = lo;
    this.span = hi - lo;
  }

  up() {
    const slash = this.scopePath.lastIndexOf('/');
    this.enter(slash < 0 ? '' : this.scopePath.slice(0, slash));
  }

  fit() {
    const [lo, hi] = this.scopeRange();
    this.first = lo;
    this.span = hi - lo;
    this.changed();
  }

  frameToX(frame: number) {
    return this.gutter + (frame - this.first) * this.pixelsPerFrame;
  }

  /**
   * Where something dragged in from outside would go: the track under the
   * pointer and the frame on the clock of the scope shown, which may lie after
   * its end. Nothing where the pointer is not over the tracks.
   */
  dropAt(x: number, y: number): { scope: string; track?: string; frame: number; film: number } | null {
    const layout = this.layout();
    if (x < layout.gutter || x > layout.width || y < bodyTop || y > layout.height) return null;
    const row = layout.rows.find(row => row.kind === 'lane' && y >= row.top && y < row.top + row.height);
    const film = Math.max(this.scopeRange()[0], Math.floor(this.frameAtExact(x) + 1e-9));
    return { scope: this.shownScope, ...(row && { track: row.label }), frame: film - this.scopeZero, film };
  }

  /** The scope shown, as the editor names it. */
  get shownScope() {
    return this.scopePath || 'root';
  }

  get markers(): TimelineMarker[] {
    return this.editorState ? this.editorState.markers ?? [] :
      this.scopePath ? [] : this.snapshot.markerOccurrences ?? [];
  }

  get canEditMarkers() {
    return !!this.editor?.addMarker;
  }

  get selectedMarker() {
    const target = this.editorState?.selection;
    return target?.kind === 'marker' ? target : undefined;
  }

  addMarkerAtPlayhead() {
    const target = this.editorState?.selection;
    const path = clipUnderScope(target ?? null, this.scopePath);
    const placement = this.placements.get(path);
    const [start, end] = this.scopeRange();
    const frame = clamp(this.cursor, start, end - 1);
    const clip = placement && frame >= placement.project[0] && frame < placement.project[1] ? placement : undefined;
    const localFrame = clip ? frame - clip.project[0] + (clip.in ?? 0) : frame - this.scopeZero;
    this.clearClipClicks();
    return this.editor?.addMarker?.(this.shownScope, clip?.path, {kind: 'point', at: {kind: 'frames', frame: localFrame}});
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
    return this.first + (x - this.gutter) / this.pixelsPerFrame;
  }

  frameAt(x: number) {
    const frame = this.first + (x - this.gutter) / this.pixelsPerFrame;
    const last = this.last;
    // Keep floating-point error from turning an exact boundary into the previous frame.
    const epsilon = 8 * Number.EPSILON * Math.max(1, last);
    return clamp(Math.floor(frame + epsilon), Math.floor(this.first + epsilon), Math.ceil(last - epsilon) - 1);
  }

  /** A single-frame edit stays visible when zoomed out. */
  markBounds([start, end]: FrameRange, clip?: Clip): [number, number] | null {
    if (end <= this.first || start >= this.last) return null;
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
    const [lo, hi] = this.scopeRange();
    const next = clamp(this.span * factor, 1, hi - lo);
    if (next === this.span) return;
    const fraction = clamp((x - this.gutter) / (this.width - this.gutter), 0, 1);
    this.first = clamp(this.first + fraction * (this.span - next), lo, hi - next);
    this.span = next;
    this.changed();
  }

  pan(pixels: number) {
    const [lo, hi] = this.scopeRange();
    const first = clamp(this.first + pixels / this.pixelsPerFrame, lo, hi - this.span);
    if (first === this.first) return;
    this.first = first;
    this.changed();
  }

  scrollRows(pixels: number) {
    this.layout();
    this.scroll = clamp(this.scroll + pixels, 0, this.maxScroll());
    this.changed();
  }

  private maxScroll() {
    return Math.max(0, this.rowsHeight - Math.max(0, this.height - bodyTop));
  }

  toggleLayer(id: string) {
    if (this.openLayers.has(id)) this.openLayers.delete(id);
    else this.openLayers.add(id);
    this.changed();
  }

  layout(): TimelineLayout {
    if (this.cached) return this.cached;
    const place = this.placements.get(this.scopePath);
    const scope = this.scopeRange();
    const last = this.last;
    const uses = place?.definition ? this.uses.get(place.definition)! : [];
    const use = uses.length > 1 ? uses.indexOf(place!) + 1 + '/' + uses.length : null;
    const rows: Row[] = [];
    const selected = this.editorState?.selections ?? [];
    // A marquee in the hand shows what it would select, in place of the selection.
    const area = this.marquee;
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
    const makeRow = (kind: Row['kind'], id: string, label: string, depth = 0): Row => {
      const height = kind === 'lane' ? trackHeight : rowHeight;
      const row: Row = {
        kind,
        id,
        label,
        depth,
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
    const lanes = new Map<string, Placement[]>();
    for (const p of place ? (place.children ?? []) : this.snapshot.placements) {
      const lane = lanes.get(p.track) ?? [];
      lane.push(p);
      lanes.set(p.track, lane);
    }
    // Video from the top track down, then sound from the first track.
    const rank = (track: string) => {
      const number = Number(track.slice(1));
      return track.startsWith('V') ? [0, -number] : [1, number];
    };
    const orderedLanes = [...lanes].sort(([a], [b]) => {
      const [group, order] = rank(a), [otherGroup, otherOrder] = rank(b);
      return group - otherGroup || order - otherOrder;
    });
    const addInlineLayers = (owner: string) => {
      for (const target of inlineLayers.get(owner) ?? []) {
        const layer = this.findLayer(target);
        const placement = this.placements.get(target.occurrence);
        if (!layer || !placement) continue;
        const row = makeRow('layer', `picked-layer/${target.occurrence}/${target.layers.join('.')}`, layer.label, 1);
        row.target = target;
        row.selected = true;
        // The film frame at which the placement's definition would read its frame 0.
        const zero = placement.project[0] - (placement.in ?? 0);
        row.range = [
          Math.max(placement.project[0], zero + layer.layer.start),
          Math.min(placement.project[1], layer.layer.end === null || layer.layer.end === undefined
            ? placement.project[1] : zero + layer.layer.end),
        ];
        // The keys the editor can move, on a row for each keyed property.
        for (const property of this.keysOf(target)?.properties ?? []) {
          const track = makeRow('property', row.id + '/' + property.name, property.label, 2);
          track.target = target;
          for (const frame of property.frames) {
            const address = { layer: target, property: property.name, frame };
            const moved = this.keyDrag && sameKey(this.keyDrag, address) ? this.keyDrag.to : frame;
            if (moved < this.first || moved >= last) continue;
            track.keys.push({
              frame, value: 0, x: this.frameToX(moved), property: property.name, at: moved,
              held: !!this.heldKey && sameKey(this.heldKey, address),
            });
          }
        }
      }
    };
    const laneRows = new Map<string, Row>();
    let carried: { clip: Clip; track: string; home: Row } | undefined;
    for (const [lane, placements] of orderedLanes) {
      const row = makeRow('lane', 'lane/' + lane, lane);
      if (this.editor) {
        const scope = this.scopePath || 'root';
        row.target = { kind: 'track', scope, track: lane };
        row.selected = selected.some(target => sameEditorTarget(row.target, target));
        row.track = this.editorState?.tracks.find(track => track.scope === scope && track.track === lane);
      }
      const move = this.move?.active && this.move.scope === this.scopePath ? this.move : undefined;
      const drawn = move?.kind === 'reorder' && move.track === lane ? this.drawnStarts(move, placements) : undefined;
      const rolled = move?.kind === 'roll' && move.track === lane ? move : undefined;
      // A ripple moves clips on every lane. A lane that gained or lost a clip follows the engine.
      const starts = move?.kind === 'ripple' ? move.rest!.get(lane) : undefined;
      const rippling = starts?.length === placements.length ? starts : undefined;
      let lifted: Clip | undefined;
      placements.forEach((p, index) => {
        // The clip in the hand is drawn where the pointer has it, whatever the
        // engine has accepted so far. Every position is a frame of the scope.
        const held = move !== undefined && p.path === move.current;
        let lo = p.project[0], hi = p.project[1];
        let shift: number | undefined, grow: number | undefined, front: number | undefined;
        if (drawn?.has(index)) shift = drawn.get(index)! - p.local[0];
        else if (held && move.kind === 'slide') shift = move.shown - p.local[0];
        else if (held && move.kind === 'trim' && move.edge === 'end') grow = move.shown - p.local[1];
        else if (held && move.kind === 'trim') front = move.shown - p.local[0];
        // A rippled shot keeps its first frame. Its end is drawn where the pointer puts it.
        else if (held && move.kind === 'ripple')
          grow = (move.edge === 'end' ? move.shown : move.end! - (move.shown - move.from)) - p.local[1];
        else if (rippling && move) shift = this.rippled(move, lane, rippling[index]!) - p.local[0] || undefined;
        // The cut is where the shot before it ends and the shot after it starts.
        else if (rolled && index === rolled.before) grow = rolled.shown - p.local[1];
        else if (rolled && index === rolled.before! + 1) front = rolled.shown - p.local[0];
        lo += (shift ?? 0) + (front ?? 0);
        hi += (shift ?? 0) + (grow ?? 0);
        if (hi <= this.first || lo >= last) return;
        const clip: Clip = {
          placement: p,
          changedRanges: this.occurrenceChanges.get(p.path) ?? [],
          x: this.frameToX(Math.max(lo, this.first)),
          right: this.frameToX(Math.min(hi, last)),
          selected: markedClips.has(p.path),
          ...(shift !== undefined && { shift }),
          ...(grow !== undefined && { grow }),
          ...(front !== undefined && { front }),
        };
        if (held && shift !== undefined && move.kind !== 'ripple') {
          clip.lifted = true;
          // A slide that lands on another track is drawn there once that lane exists.
          const landing = move.kind === 'slide' ? this.landingTrack(move) : lane;
          if (landing === lane) lifted = clip;
          else carried = { clip, track: landing, home: row };
        } else row.clips.push(clip);
      });
      // Paint and hit the clip in the hand last.
      if (lifted) row.clips.push(lifted);
      laneRows.set(lane, row);
      for (const placement of placements) addInlineLayers(placement.path);
    }
    if (carried) (laneRows.get(carried.track) ?? carried.home).clips.push(carried.clip);
    addInlineLayers('');
    const zero = scope[0] - (place?.in ?? 0);
    const addLayers = (layers: Layer[], prefix: string, depth: number) => {
      layers.forEach((layer, index) => {
        const id = prefix + '/' + index;
        const row = makeRow('layer', id, layer.name, depth);
        if (this.editor && layer.authoredPath) {
          row.target = { kind: 'layer', occurrence: this.scopePath, layers: layer.authoredPath };
          row.selected = selected.some(target => sameEditorTarget(row.target, target));
        }
        // A placement with an in-point shows its definition from that frame on.
        const start = zero + layer.start;
        const end = Math.min(scope[1], layer.end === null ? scope[1] : zero + layer.end);
        row.range = [Math.max(scope[0], start), end];
        row.expandable = layer.children.length + layer.tracks.length > 0;
        row.expanded = this.openLayers.has(id);
        if (!row.expanded) return;
        layer.tracks.forEach((track, i) => {
          const property = makeRow('property', id + '/t' + i, track.name, depth + 1);
          property.target = row.target;
          for (const k of track.keys) {
            const frame = start + k.frame;
            if (frame < scope[0] || frame >= end || frame < this.first || frame >= last) continue;
            property.keys.push({ frame, value: k.value, x: this.frameToX(frame) });
          }
        });
        addLayers(layer.children, id, depth + 1);
      });
    };
    if (place?.definition)
      addLayers(this.snapshot.definitions[place.definition]?.layers ?? [], 'layer', 0);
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
    const visibleRows = rows.filter((row) => {
      row.top -= this.scroll;
      return row.top < this.height && row.top + row.height > bodyTop;
    });
    if (area) for (const clip of this.covered(visibleRows, area)) clip.selected = true;
    const buttons: TimelineLayout['buttons'] = [];
    let right = this.width - 5;
    const button = (action: (typeof buttons)[number]['action'], label: string, width: number) => {
      right -= width;
      buttons.push({ action, label, x: right, width });
      right -= 2;
    };
    button('fit', 'Fit', 32);
    button('closer', '+', 26);
    button('wider', '−', 26);
    if (use) button('nextUse', 'Use ' + use, 62);
    const names = [];
    let path = this.scopePath;
    while (path) {
      names.unshift(this.placements.get(path)?.name ?? path);
      const slash = path.lastIndexOf('/');
      path = slash < 0 ? '' : path.slice(0, slash);
    }
    this.cached = {
      width: this.width,
      height: this.height,
      gutter: this.gutter,
      rows: visibleRows,
      scopePath: this.scopePath,
      rulerChanges: this.occurrenceChanges.get(this.scopePath) ?? this.unattributedChanges,
      scope,
      visible: [this.first, last],
      pixelsPerFrame: this.pixelsPerFrame,
      use,
      buttons,
      breadcrumb: [this.snapshot.name, ...names].join('  ›  '),
    };
    return this.cached;
  }

  hitTest(x: number, y: number): Hit | null {
    const layout = this.layout();
    if (x < 0 || x >= this.width || y < 0 || y >= this.height) return null;
    if (y < headerHeight) {
      const btn = layout.buttons.find((b) => x >= b.x && x < b.x + b.width);
      if (btn) return { kind: btn.action };
      return this.scopePath && x < 32 ? { kind: 'up' } : null;
    }
    const time: Hit = { kind: 'time', frame: this.frameAt(x) };
    if (y < bodyTop) return x < this.gutter ? null : time;
    const row = layout.rows.find((r) => y >= r.top && y < r.top + r.height);
    if (!row) return x >= this.gutter ? time : null;
    if (x < this.gutter) return { kind: 'row', row };
    // Use the closest key when multiple handles share a few screen pixels.
    let key: KeyMark | undefined;
    for (const candidate of row.keys) {
      if (
        Math.abs(candidate.x - x) <= 6 &&
        (!key || Math.abs(candidate.x - x) < Math.abs(key.x - x))
      )
        key = candidate;
    }
    if (key) return { kind: 'key', row, key };
    let clip: Clip | undefined;
    for (const candidate of row.clips)
      if (x >= candidate.x && x < candidate.right) clip = candidate;
    if (!clip) return time;
    // Each end of a clip is a handle, when that end itself is in view and the
    // clip is wide enough to keep a middle to grab.
    const { track, project } = clip.placement;
    if (this.editor && clip.right - clip.x > 3 * edgeGrip) {
      const ends = project[1] + (clip.shift ?? 0) + (clip.grow ?? 0) <= this.last;
      const starts = project[0] + (clip.shift ?? 0) + (clip.front ?? 0) >= this.first;
      // Where another shot touches the edge, the few pixels on the cut are the cut itself.
      const lane = track === 'V1' ? this.lane(clip.placement.path) : [];
      const at = lane.indexOf(clip.placement);
      const [start, end] = clip.placement.local;
      if (ends && x >= clip.right - edgeGrip)
        return { kind: 'edge', clip, edge: 'end', cut: lane[at + 1]?.local[0] === end && x >= clip.right - cutGrip };
      if (starts && x < clip.x + edgeGrip)
        return { kind: 'edge', clip, edge: 'start', cut: at > 0 && lane[at - 1]!.local[1] === start && x < clip.x + cutGrip };
    }
    return { kind: 'clip', clip };
  }

  /** The clips of the lanes a rectangle touches, from the top lane down and left to right. */
  private covered(rows: Row[], [left, top, right, bottom]: [number, number, number, number]) {
    return rows.filter(row => row.kind === 'lane' && row.top < bottom && row.top + row.height > top)
      .flatMap(row => row.clips.filter(clip => clip.x < right && clip.right > left));
  }

  private seek(frame: number, phase: SeekIntent['phase']) {
    this.hoverFrame = null;
    this.cursor = clamp(frame, 0, this.duration - 1);
    this.changed(false);
    this.sendSeek({ frame: this.cursor, phase });
  }

  setPlaybackFrame(frame: number) {
    if (this.drag) return;
    this.hoverFrame = null;
    this.cursor = clamp(frame, 0, this.duration - 1);
    this.changed(false);
  }

  selectRow(id: string) {
    const row = this.layout().rows.find((item) => item.id === id);
    if (!row) return;
    if (this.editor) {
      if (row.target) this.editor.select(row.target);
    } else this.selection = { id };
    if (row.expandable) this.toggleLayer(id);
    else this.changed(false);
  }

  toggleTrack(id: string) {
    const track = this.layout().rows.find(row => row.id === id)?.track;
    if (track?.editable) this.editor?.setTrackEnabled(track.scope, track.track, !track.enabled);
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
        this.enter(next.path);
        this.seek(clamp(next.project[0] + local, next.project[0], next.project[1] - 1), 'exact');
        break;
      }
    }
  }

  beginScrub(x: number) {
    this.clearClipClicks();
    this.drag = true;
    this.seek(this.frameAt(x), 'scrub');
  }

  /** Start the gesture and report whether to capture the pointer. Alt swaps the shot-edge edit. */
  pointerDown(x: number, y: number, alternate = false) {
    const hit = this.hitTest(x, y);
    this.clipPress = hit?.kind === 'edge' || hit?.kind === 'clip'
      ? { path: hit.clip.placement.path, kind: hit.kind, x, y } : undefined;
    if (this.clipPress?.kind !== 'clip') this.lastClipClick = undefined;
    if (this.heldKey) {
      this.heldKey = null;
      this.changed();
    }
    if (!hit) return false;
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
        if (!this.editor) this.selection = { id: p.path };
        this.seek(this.frameAt(x), 'exact');
        if (this.editor) this.press(p, x);
        break;
      }
      case 'edge': {
        // The trim parks the picture on the edge, so the press itself does not seek.
        const p = hit.clip.placement;
        // Overlays and sound float in film time, so their edges trim. A shot's edge
        // does what the host's editing model says, and the cut itself rolls.
        const mode: TrimMode = p.track !== 'V1' ? 'trim'
          : hit.cut && this.editing.cut ? this.editing.cut
          : alternate ? this.editing.shotEdgeAlternate : this.editing.shotEdge;
        this.press(p, x, hit.edge, mode);
        break;
      }
      case 'key': {
        const { target } = hit.row;
        if (!this.editor) this.selection = { id: hit.row.id, frame: hit.key.frame };
        else if (this.editor.moveKey && hit.key.property && target?.kind === 'layer') {
          if (!this.keyDrag) {
            const { occurrence, layers } = target;
            this.heldKey = { layer: { occurrence, layers }, property: hit.key.property, frame: hit.key.frame };
            this.keyDrag = { ...this.heldKey, to: hit.key.frame, x, y, tap: true, active: false, sent: false };
            this.changed();
          }
        } else if (target) this.editor.select(target);
        this.seek(hit.key.frame, 'exact');
        break;
      }
      case 'time':
        // The ruler scrubs. Below it, a drag draws a marquee and a click moves the playhead.
        if (this.editor && y >= bodyTop) this.band = { from: [x, y], to: [x, y], active: false };
        else this.beginScrub(x);
        break;
    }
    return this.clipPress !== undefined || this.dragging;
  }

  pointerMove(x: number, y?: number) {
    const press = this.clipPress;
    // A drag invalidates the pair even if the pointer returns to the original point.
    if (press && Math.hypot(x - press.x, (y ?? press.y) - press.y) >= moveThreshold) this.clearClipClicks();
    const band = this.band;
    const key = this.keyDrag;
    if (key && !key.sent) {
      key.tap &&= Math.hypot(x - key.x, (y ?? key.y) - key.y) < moveThreshold;
      key.active ||= Math.abs(x - key.x) >= moveThreshold;
      // By how far the pointer has gone, so the mark stays under it.
      const to = key.active ? clamp(key.frame + Math.round((x - key.x) / this.pixelsPerFrame),
        Math.ceil(this.first), Math.ceil(this.last) - 1) : key.frame;
      if (to !== key.to) {
        // The mark follows the pointer at once. The engine hears where it was let go.
        key.to = to;
        this.changed();
      }
    } else if (band) {
      band.to = [x, y ?? band.to[1]];
      band.active ||= Math.hypot(band.to[0] - band.from[0], band.to[1] - band.from[1]) >= moveThreshold;
      if (band.active) this.changed();
    } else if (this.pressed) this.slideTo(x);
    else if (this.drag && this.frameAt(x) !== this.cursor) this.seek(this.frameAt(x), 'scrub');
  }

  /**
   * Remember a pressed clip and where it may go. An overlay or a sound may start
   * wherever its lane and scope leave room. A shot may start anywhere in its scope
   * and lands between two of the other shots.
   */
  private press(placement: Placement, x: number, edge?: PlacementEdge, mode: TrimMode = 'trim') {
    const scope = this.placements.get(this.scopePath);
    // A use that shows a window of its composition lists only the rows in the
    // window, so the limits and positions here would be those of a part. The
    // engine moves such a row by command. Dragging it waits for a timeline that
    // shows the whole composition around the window.
    const whole = scope?.definition ? this.snapshot.definitions[scope.definition]?.duration : undefined;
    if (scope && whole !== undefined &&
        ((scope.in ?? 0) !== 0 || scope.project[1] - scope.project[0] !== whole)) return;
    const duration = scope ? scope.local[1] - scope.local[0] : this.duration;
    const lane = this.lane(placement.path);
    const index = lane.indexOf(placement);
    const [from, end] = placement.local;
    const length = end - from;
    const picture = placement.track === 'V1';
    if (!edge && picture && lane.length < 2) return;
    const before = lane[index - 1], after = lane[index + 1];
    const drag = {
      path: placement.path, current: placement.path, scope: this.scopePath, track: placement.track,
      index, target: index, length, grab: x, origin: placement.project[0] - from, active: false,
    };
    // A start goes no earlier than the first frame of what the clip shows.
    const earliest = Math.max(0, from - (placement.in ?? 0));
    const held = edge === 'end' ? end : from;
    if (!edge) {
      // An overlay or a sound goes anywhere in its scope. A shot lands between two others.
      this.move = { ...drag, kind: picture ? 'reorder' : 'slide', from, shown: from,
        range: [0, Math.max(0, duration - length)] };
    } else if (mode === 'roll') {
      // The cut between this shot and the one that touches it on that side.
      const left = edge === 'end' ? placement : before, right = edge === 'end' ? after : placement;
      if (!picture || !left || !right || left.local[1] !== right.local[0]) return;
      this.move = { ...drag, kind: 'roll', edge, before: lane.indexOf(left), from: held, shown: held,
        range: [Math.max(left.local[0] + 1, held - (right.in ?? 0)), right.local[1] - 1] };
    } else if (mode === 'ripple' && picture) {
      // The film after the shot follows its edge. Remember where everything was.
      const rest = new Map<string, number[]>();
      for (const other of scope ? scope.children ?? [] : this.snapshot.placements)
        rest.set(other.track, [...(rest.get(other.track) ?? []), other.local[0]]);
      this.move = { ...drag, kind: 'ripple', edge, rest, end, from: held, shown: held,
        range: edge === 'end' ? [from + 1, Math.max(duration, end)] : [earliest, end - 1] };
    } else {
      // A plain trim moves this edge alone, up to the next clip on its lane.
      this.move = { ...drag, kind: 'trim', edge, from: held, shown: held,
        range: edge === 'end' ? [from + 1, after?.local[0] ?? Math.max(duration, end)]
          : [Math.max(before?.local[1] ?? 0, earliest), end - 1] };
    }
  }

  /**
   * Where a clip of a rippled scope is drawn, from where it started when the
   * gesture began. What starts after the shot moves with the film. During a
   * ripple at the head, what starts on the shot goes with its picture, no
   * earlier than the shot. The engine applies the same rule.
   */
  private rippled(move: PlacementDrag, track: string, start: number) {
    const shot = move.edge === 'end' ? move.from : move.end! - move.length;
    const shift = move.edge === 'end' ? move.shown - move.from : move.from - move.shown;
    if (start >= move.end!) return start + shift;
    if (move.edge === 'start' && track !== 'V1' && start >= shot) return Math.max(shot, start + shift);
    return start;
  }

  /**
   * The track a sliding clip is drawn on: its own where that is free over the
   * shown interval, or else the nearest free track of its kind. The engine
   * decides with the same rule.
   */
  private landingTrack(move: PlacementDrag) {
    const letter = move.track[0]!, own = Number(move.track.slice(1));
    const lowest = letter === 'V' ? 2 : 1;
    const scope = this.placements.get(move.scope);
    const others = (scope ? scope.children ?? [] : this.snapshot.placements)
      .filter(other => other.path !== move.current && other.track !== 'V1' && other.track[0] === letter);
    const free = (number: number) => !others.some(other => other.track === letter + number &&
      move.shown < other.local[1] && other.local[0] < move.shown + move.length);
    for (let distance = 0; ; distance++)
      for (const number of [own + distance, own - distance])
        if (number >= lowest && free(number)) return letter + number;
  }

  /** The other shots of a reorder in order, with the frame each gap between them starts on. */
  private slots(move: PlacementDrag, lane: Placement[]) {
    const others = lane.filter(shot => shot.path !== move.current);
    const starts = [0];
    for (const shot of others) starts.push(starts.at(-1)! + shot.local[1] - shot.local[0]);
    return { others, starts };
  }

  /** Where each clip of a moving lane is drawn, by its position in the lane. */
  private drawnStarts(move: PlacementDrag, lane: Placement[]) {
    const drawn = new Map<number, number>();
    const { others, starts } = this.slots(move, lane);
    if (others.length === lane.length) return drawn;
    // The other shots close up and leave room where the lifted one would land.
    lane.forEach((shot, index) => {
      const slot = others.indexOf(shot);
      drawn.set(index, slot < 0 ? move.shown : starts[slot] + (slot >= move.target ? move.length : 0));
    });
    return drawn;
  }

  private slideTo(x: number) {
    const move = this.pressed!;
    if (!move.active) {
      if (Math.abs(x - move.grab) < moveThreshold) return;
      move.active = true;
      if (move.edge) this.editor!.beginPlacementMove(move.path, move.edge, move.kind as TrimMode);
      else this.editor!.beginPlacementMove(move.path);
    }
    const start = clamp(move.from + Math.round((x - move.grab) / this.pixelsPerFrame), ...move.range);
    let target = move.target;
    const reorder = move.kind === 'reorder';
    if (reorder) {
      // Land in the gap between shots nearest to where the lifted shot starts.
      const { starts } = this.slots(move, this.lane(move.current));
      target = starts.reduce((best, at, slot) => Math.abs(at - start) < Math.abs(starts[best] - start) ? slot : best, 0);
    }
    if (start !== move.shown || target !== move.target) {
      move.shown = start;
      move.target = target;
      // The playhead rides an edge: on the last frame an end keeps, or the first a start keeps.
      // A shot rippled at its head keeps its first film frame.
      const edge = move.kind === 'ripple' && move.edge === 'start' ? move.from : start;
      if (move.edge) this.cursor = clamp(move.origin + edge - Number(move.edge === 'end'), 0, this.duration - 1);
      this.changed();
    }
    const destination = reorder ? target : start;
    if (destination === (move.sent ?? (reorder ? move.index : move.from))) return;
    move.sent = destination;
    this.editor!.updatePlacementMove(reorder ? { index: target } : move.edge === 'end' ? { end: start } : { start });
  }

  private endMove(commit: boolean) {
    const move = this.pressed;
    if (!move) return;
    if (!move.active) {
      this.move = undefined;
      return;
    }
    // Hold the released position, or the first one, until the engine has installed it.
    move.settling = true;
    if (!commit) {
      move.shown = move.from;
      move.target = move.index;
    } else if (move.kind === 'reorder') {
      // A released shot drops into the gap that was held open for it.
      move.shown = this.slots(move, this.lane(move.current)).starts[move.target];
    }
    const settled = commit ? this.editor!.finishPlacementMove() : this.editor!.cancelPlacementMove();
    this.changed();
    return Promise.resolve(settled).catch(() => {}).then(() => {
      if (this.move !== move) return;
      this.move = undefined;
      this.changed();
    });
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
    if (previous?.path === press.path && time >= previous.time && time - previous.time <= doubleClickMs &&
        Math.hypot(x - previous.x, y - previous.y) < moveThreshold) this.enter(press.path);
    else this.lastClipClick = { ...press, x, y, time };
  }

  cancelDrag() {
    this.clearClipClicks();
    if (this.band) {
      this.band = undefined;
      this.changed();
    }
    const settling = this.pressed ? this.endMove(false) : undefined;
    if (this.keyDrag && !this.keyDrag.sent) {
      this.keyDrag = undefined;
      this.changed();
    }
    if (this.drag) {
      this.drag = false;
      this.seek(this.cursor, 'exact');
    }
    return settling;
  }

  pointerUp(x?: number, y?: number, time = performance.now()) {
    if (x === undefined || y === undefined) this.clearClipClicks();
    if (x !== undefined && !this.drag) this.pointerMove(x, y);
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
      this.band = undefined;
      if (x === undefined) this.changed();
      else if (area) {
        // The marquee replaces the selection with what it covered.
        const clips = this.covered(this.layout().rows, area);
        this.picked = new Set(clips.map(clip => clip.placement.path));
        this.editor!.select(clips.map(clip => ({ kind: 'placement' as const, occurrence: clip.placement.path })));
        this.changed();
      } else {
        // A click on the empty part of a lane moves the playhead and lets go of the selection.
        if (this.editorState?.selections.length) this.editor!.select([]);
        this.seek(this.frameAt(x), 'exact');
      }
      return;
    }
    if (this.pressed) this.endMove(x !== undefined);
    if (x !== undefined && y !== undefined) this.finishClipClick(x, y, time);
    if (!this.drag) return;
    this.drag = false;
    this.seek(x === undefined ? this.cursor : this.frameAt(x), 'exact');
  }

  keyboard(key: string) {
    const [start, end] = this.scopeRange();
    switch (key) {
      case 'ArrowLeft':
        this.seek(clamp(this.cursor - 1, start, end - 1), 'exact');
        break;
      case 'ArrowRight':
        this.seek(clamp(this.cursor + 1, start, end - 1), 'exact');
        break;
      case 'ArrowDown':
        this.scrollRows(rowHeight);
        break;
      case 'ArrowUp':
        this.scrollRows(-rowHeight);
        break;
      case 'PageDown':
        this.scrollRows(this.height - bodyTop);
        break;
      case 'PageUp':
        this.scrollRows(bodyTop - this.height);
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
        if (this.clipPress || this.moving || this.band || (this.keyDrag && !this.keyDrag.sent)) {
          this.cancelDrag();
          break;
        }
        this.up();
        break;
      // Backspace removes what is selected, as Delete does. Escape leaves a scope.
      case 'Enter':
        if (this.editor) {
          const selected = this.editorState?.selection;
          if (selected?.kind !== 'placement') return false;
          this.enter(selected.occurrence);
        } else {
          if (!this.selection || !this.placements.has(this.selection.id)) return false;
          this.enter(this.selection.id);
        }
        break;
      default:
        return false;
    }
    return true;
  }
}
