import type { ChildProcess } from 'node:child_process';
import { createInterface } from 'node:readline';
import type { Readable, Writable } from 'node:stream';
import type {
  AffineRows, AudioSkimRequest, EditorCommand, EditorReply, EditorResult, EditorTarget, ExportReport, ExportStatus, HudSample, HudTransform, HudView, MediaPicture, Picture,
  MetadataDocument, OpeningPicture, OpeningPictureRequest, ProjectShaders, RenderDiagnostic, RenderPolicy, PictureTargetRequest, PlaybackSample, ReopenedDocument, RevisionChange, TransformPicture, ViewerBridge, ViewerDocument,
} from './types.ts';
import type { Placement } from '../timeline/index.ts';
import { continuesSession } from './live-reload.ts';
import { sameEditorTarget } from './types.ts';
import { confirmRenderPolicy, refusedShaders, RenderRequestError, renderDiagnosticRanges, renderDiagnostics, renderRequestError, renderResult } from './render-result.ts';
export { refusedShaders, RenderRequestError, renderFailureReply } from './render-result.ts';
import { PayloadReader, spawnWorker } from './worker.ts';

type Json = Record<string, unknown>;
type Reply = { fields: Json; rgba?: Uint8Array };
type Waiter = { resolve: (reply: Reply) => void; reject: (error: Error) => void; longest: number };
export * from './types.ts';
export { LiveReload } from './live-reload.ts';
export { findProjectCover, SceneRenderClient, type RenderableScene, type ScenePicture } from './scene-render.ts';

function integer(value: unknown, name: string, max = Number.MAX_SAFE_INTEGER): number {
  if (typeof value !== 'number' || !Number.isSafeInteger(value) || value < 0 || value > max)
    throw new Error('Invalid host ' + name);
  return value;
}

function object(value: unknown): value is Json {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}

function affine(value: unknown): value is AffineRows {
  return Array.isArray(value) && value.length === 2 && value.every(row =>
    Array.isArray(row) && row.length === 3 && row.every(item => typeof item === 'number' && Number.isFinite(item)));
}

function hudTransform(value: unknown): HudTransform | undefined {
  if (value === undefined) return undefined;
  if (!object(value) || !affine(value.matrix)) throw new Error('Invalid host HUD transform');
  return {
    gesture: integer(value.gesture, 'HUD gesture'),
    sequence: integer(value.sequence, 'HUD transform sequence'),
    matrix: value.matrix,
  };
}

function indexPath(value: unknown): boolean {
  return Array.isArray(value) && value.every(index => Number.isSafeInteger(index) && index >= 0);
}

function range(value: unknown): value is [number, number] {
  return Array.isArray(value) && value.length === 2 &&
    value.every(v => Number.isSafeInteger(v) && v >= 0) && value[1] >= value[0];
}

function placement(value: unknown): boolean {
  return object(value) && typeof value.name === 'string' && typeof value.path === 'string' &&
    typeof value.track === 'string' && range(value.local) && range(value.project) &&
    (value.in === undefined || Number.isSafeInteger(value.in) && Number(value.in) > 0) &&
    (value.enabled === undefined || typeof value.enabled === 'boolean') &&
    (value.definition === undefined || typeof value.definition === 'string') &&
    (value.children === undefined || Array.isArray(value.children) && value.children.every(placement));
}

function layer(value: unknown): boolean {
  return object(value) && typeof value.kind === 'string' && typeof value.name === 'string' &&
    (value.authoredPath === undefined || indexPath(value.authoredPath)) &&
    Number.isSafeInteger(value.start) && (value.end === null || Number.isSafeInteger(value.end)) &&
    Array.isArray(value.children) && value.children.every(layer) && Array.isArray(value.tracks) &&
    value.tracks.every(t => object(t) && typeof t.name === 'string' && Array.isArray(t.keys) &&
      t.keys.every(k => object(k) && Number.isSafeInteger(k.frame) && Number.isFinite(k.value)));
}

function fontReport(value: unknown): boolean {
  return object(value) && Array.isArray(value.missingFamilies) && value.missingFamilies.every(family =>
    object(family) && typeof family.family === 'string' && Array.isArray(family.uses) && family.uses.every(site =>
      object(site) && typeof site.file === 'string' && typeof site.element === 'string' &&
      Number.isSafeInteger(site.line) && Number(site.line) > 0 &&
      Number.isSafeInteger(site.column) && Number(site.column) > 0 &&
      (site.weight === null || Number.isSafeInteger(site.weight)) &&
      (site.substitute === null || typeof site.substitute === 'string')));
}

function projectShaders(value: unknown): value is ProjectShaders {
  return object(value) && typeof value.allowed === 'boolean' &&
    Array.isArray(value.files) && value.files.length > 0 && value.files.every(file => typeof file === 'string');
}

function document(fields: Json): ViewerDocument {
  const { size, snapshot, waveforms } = fields;
  if (fields.protocol !== 6 || typeof fields.sessionId !== 'string' || !fields.sessionId || !Array.isArray(size) || size.length !== 2 ||
      !object(snapshot) || !Array.isArray(snapshot.fps) || snapshot.fps.length !== 2 ||
      !fontReport(snapshot.fontReport) ||
      !Array.isArray(snapshot.placements) || !snapshot.placements.every(placement) || !object(snapshot.definitions) ||
      (snapshot.markerOccurrences !== undefined &&
        !(Array.isArray(snapshot.markerOccurrences) && snapshot.markerOccurrences.every(timelineMarker))) ||
      !Object.values(snapshot.definitions).every(d => object(d) && Array.isArray(d.layers) && d.layers.every(layer) &&
        (d.rows === undefined || Array.isArray(d.rows) && d.rows.every(placement)) &&
        (d.sourceDuration === undefined || Number.isSafeInteger(d.sourceDuration) &&
          Number(d.sourceDuration) > 0 && Number(d.sourceDuration) <= 0xffffffff)) ||
      typeof snapshot.name !== 'string' || !object(waveforms) ||
      (fields.nativePictureOnly !== undefined && fields.nativePictureOnly !== true) ||
      (fields.shaders !== undefined && !projectShaders(fields.shaders)) ||
      !Object.values(waveforms).every(peaks => Array.isArray(peaks) && peaks.every(v => Number.isFinite(v))))
    throw new Error('Invalid Nothing host handshake or inspection');
  const width = integer(size[0], 'width', 8192), height = integer(size[1], 'height', 8192);
  if (!width || !height || !integer(snapshot.duration, 'duration') ||
      snapshot.fps.some(v => !integer(v, 'fps'))) throw new Error('Empty Nothing project profile');
  return { sessionId: fields.sessionId, revision: integer(fields.revision, 'revision'), size: [width, height],
    snapshot: snapshot as unknown as ViewerDocument['snapshot'], waveforms: waveforms as ViewerDocument['waveforms'],
    ...(fields.editable === true && { editable: true as const }),
    ...(fields.supportsAudioSkim === true && { supportsAudioSkim: true as const }),
    ...(fields.supportsAudioLevels === true && { supportsAudioLevels: true as const }),
    ...(fields.supportsLoopPlayback === true && { supportsLoopPlayback: true as const }),
    ...(fields.supportsPlaybackRange === true && { supportsPlaybackRange: true as const }),
    ...(fields.editable === true && fields.supportsAddressedHover === true && { supportsAddressedHover: true as const }),
    ...(projectShaders(fields.shaders) && { shaders: fields.shaders }),
    ...(fields.nativePictureOnly === true && { nativePictureOnly: true as const }) };
}

function picture(reply: Reply, expectedGeneration: number, expectedFrame?: number): Picture {
  const { fields, rgba } = reply;
  const frame = integer(fields.frame, 'frame');
  const generation = integer(fields.generation, 'generation');
  if (!rgba || generation !== expectedGeneration || (expectedFrame !== undefined && frame !== expectedFrame))
    throw new Error('Host returned a mismatched picture');
  const pictureTargetGeneration = fields.pictureTargetGeneration === undefined ? undefined
    : integer(fields.pictureTargetGeneration, 'picture target generation');
  return { frame, generation, revision: integer(fields.revision, 'revision'),
    width: Number(fields.width), height: Number(fields.height), rgba, ...renderResult(fields), ...(pictureTargetGeneration !== undefined && { pictureTargetGeneration }) };
}

export type NativeExportStatus = Exclude<ExportStatus, { state: 'completed' }>
  | { state: 'completed'; report: ExportReport };

function validRanges(value: unknown, min: number, max: number): boolean {
  if (!Array.isArray(value) || value.length === 0) return false;
  let previousEnd = -1;
  for (const span of value) {
    if (!Array.isArray(span) || !range(span)) return false;
    const [start, end] = span;
    if (start < min || end > max || start <= previousEnd || start === end) return false;
    previousEnd = end;
  }
  return true;
}

function outputDamage(value: unknown, duration: number): boolean {
  return object(value) && (value.kind === 'all' || value.kind === 'none' ||
    value.kind === 'ranges' && validRanges(value.ranges, 0, duration));
}

function isRevisionChange(value: unknown, snapshot: ViewerDocument['snapshot']): value is RevisionChange {
  if (!object(value) || !Number.isSafeInteger(value.fromRevision) || !Number.isSafeInteger(value.toRevision) ||
      !object(value.damage) || !outputDamage(value.damage.picture, snapshot.duration) ||
      !outputDamage(value.damage.audio, snapshot.duration) || !object(value.timeline)) return false;
  const timeline = value.timeline;
  if (timeline.kind === 'unknown') return true;
  if (timeline.kind !== 'known') return false;

  const placements = new Map<string, Placement>();
  function visit(items: Placement[]): boolean {
    for (const p of items) {
      if (placements.has(p.path)) return false;
      placements.set(p.path, p);
      if (p.children && !visit(p.children)) return false;
    }
    return true;
  }
  if (!visit(snapshot.placements)) return false;
  function scopedRanges(items: unknown, thumbnails: boolean): boolean {
    if (!Array.isArray(items)) return false;
    const seen = new Set<string>();
    for (const item of items) {
      if (!object(item) || typeof item.path !== 'string' || seen.has(item.path)) return false;
      const p = placements.get(item.path);
      // Every video track has filmstrips: the picture and each overlay track.
      if (!p || (thumbnails && !/^V[1-9]\d*$/.test(p.track)) ||
          !validRanges(item.ranges, p.project[0], p.project[1])) return false;
      seen.add(item.path);
    }
    return true;
  }
  return scopedRanges(timeline.occurrences, false) && scopedRanges(timeline.thumbnails, true);
}

function layerRef(value: unknown): boolean {
  return object(value) && typeof value.occurrence === 'string' && indexPath(value.layers);
}

function transformPropertyValues(value: unknown): boolean {
  const finite = (item: unknown) => typeof item === 'number' && Number.isFinite(item);
  return Array.isArray(value) && value.every(member => object(member) && layerRef(member.layer) &&
    object(member.values) && Object.values(member.values).every(field => typeof field === 'string' ||
      finite(field) || (Array.isArray(field) && field.length === 2 && field.every(finite))));
}

function geometry(value: unknown): boolean {
  return object(value) && layerRef(value.target) &&
    ['visible', 'disabled', 'inactive', 'indeterminate'].includes(String(value.visibility));
}

function editorTarget(value: unknown): value is EditorTarget {
  return object(value) &&
    (value.kind === 'layer' && layerRef(value) ||
     value.kind === 'placement' && typeof value.occurrence === 'string' ||
     value.kind === 'track' && typeof value.scope === 'string' && typeof value.track === 'string' ||
     value.kind === 'marker' && typeof value.file === 'string' && typeof value.id === 'string');
}

function markerTime(value: unknown): boolean {
  return object(value) && (value.kind === 'frames' && Number.isSafeInteger(value.frame) && Number(value.frame) >= 0 ||
    value.kind === 'seconds' && Number.isSafeInteger(value.numerator) && Number(value.numerator) >= 0 &&
    Number.isSafeInteger(value.denominator) && Number(value.denominator) > 0);
}

function timelineMarker(value: unknown): boolean {
  return object(value) && typeof value.id === 'string' && typeof value.file === 'string' &&
    typeof value.occurrence === 'string' && typeof value.scope === 'string' && typeof value.projected === 'boolean' &&
    typeof value.visible === 'boolean' &&
    (value.clip == null || typeof value.clip === 'string') && (value.label == null || typeof value.label === 'string') &&
    Number.isFinite(value.start) && typeof value.exactStart === 'string' &&
    (value.end == null || Number.isFinite(value.end) && typeof value.exactEnd === 'string') &&
    object(value.span) && (value.span.kind === 'point' && markerTime(value.span.at) ||
      value.span.kind === 'range' && markerTime(value.span.start) && markerTime(value.span.end));
}

function marqueeBounds(value: unknown, [width, height]: ViewerDocument['size']): boolean {
  return Array.isArray(value) && value.length === 4 &&
    value.every(coordinate => Number.isFinite(coordinate) && coordinate >= 0) &&
    value[0] <= value[2] && value[1] <= value[3] && value[2] <= width && value[3] <= height;
}

function editorState(value: unknown, doc: ViewerDocument): boolean {
  if (!object(value) || value.sessionId !== doc.sessionId || value.revision !== doc.revision ||
      integer(value.frame, 'editor frame') >= doc.snapshot.duration ||
      !Number.isSafeInteger(value.hudVersion) || Number(value.hudVersion) < 0 ||
      typeof value.scope !== 'string' || typeof value.dirty !== 'boolean' ||
      typeof value.conflict !== 'boolean' || typeof value.canUndo !== 'boolean' || typeof value.canRedo !== 'boolean' ||
      !Array.isArray(value.tracks) || !value.tracks.every(track => object(track) &&
        typeof track.scope === 'string' && typeof track.track === 'string' &&
        typeof track.enabled === 'boolean' && typeof track.editable === 'boolean'))
    return false;
  if ((value.undoReplacesPreview !== undefined && typeof value.undoReplacesPreview !== 'boolean') ||
      (value.redoReplacesPreview !== undefined && typeof value.redoReplacesPreview !== 'boolean')) return false;
  if (value.markers !== undefined && !(Array.isArray(value.markers) && value.markers.every(timelineMarker))) return false;
  const { selection, selections, selectionSource, hud, marquee, hover, placementMove } = value;
  if (placementMove !== null && !(object(placementMove) && typeof placementMove.occurrence === 'string' &&
      ['slide', 'reorder', 'trim', 'ripple', 'roll'].includes(String(placementMove.kind)) &&
      (placementMove.edge === undefined || placementMove.edge === 'start' || placementMove.edge === 'end') &&
      typeof placementMove.track === 'string' &&
      Number.isSafeInteger(placementMove.from) && Array.isArray(placementMove.range) &&
      placementMove.range.length === 2 && placementMove.range.every(Number.isSafeInteger) &&
      0 <= placementMove.range[0] && placementMove.range[0] <= placementMove.range[1]))
    return false;
  const finite = (item: unknown) => typeof item === 'number' && Number.isFinite(item);
  const pair = (item: unknown) => Array.isArray(item) && item.length === 2 && item.every(finite);
  const segment = (item: unknown) => Array.isArray(item) && item.length === 2 && item.every(pair);
  const quad = (item: unknown) => Array.isArray(item) && item.length === 4 && item.every(pair);
  const held = (item: unknown) => object(item) && typeof item.kind === 'string' &&
    ['move', 'rotate', 'scale', 'resizeGeometry', 'editPivot'].includes(item.kind) && pair(item.edge);
  const pointControl = (item: unknown) => object(item) && pair(item.point) &&
    typeof item.editable === 'boolean' && (item.reason === undefined || typeof item.reason === 'string');
  const { transform, textEdit, handle, viewportGesture, resizeMode, pointControls, pointTool } = value;
  if (resizeMode !== undefined && (typeof resizeMode !== 'string' ||
      !['scale', 'geometryAtPlayhead', 'geometryWholeShot'].includes(resizeMode))) return false;
  if (pointTool !== undefined && pointTool !== 'pivot' && pointTool !== 'geometryAnchor') return false;
  if (pointControls !== undefined && !(object(pointControls) &&
      (pointControls.pivot === undefined || pointControl(pointControls.pivot)) &&
      (pointControls.geometryAnchor === undefined || object(pointControls.geometryAnchor) &&
        pointControl(pointControls.geometryAnchor) && pair(pointControls.geometryAnchor.anchor)))) return false;
  if (textEdit !== undefined && !(object(textEdit) && Number.isSafeInteger(textEdit.session) &&
      Number(textEdit.session) >= 0 && Number.isSafeInteger(textEdit.sequence) &&
      Number(textEdit.sequence) >= 0 && layerRef(textEdit.layer) && typeof textEdit.text === 'string' &&
      typeof textEdit.selectedText === 'string' && typeof textEdit.composing === 'boolean' &&
      segment(textEdit.caret) && quad(textEdit.bounds) && Array.isArray(textEdit.selection) &&
      textEdit.selection.every(quad) && Array.isArray(textEdit.preedit) && textEdit.preedit.every(segment) &&
      (textEdit.detached === undefined || typeof textEdit.detached === 'boolean') &&
      (textEdit.error === undefined || typeof textEdit.error === 'string'))) return false;
  if (viewportGesture !== undefined && !(object(viewportGesture) &&
      Number.isSafeInteger(viewportGesture.pointer) && Number(viewportGesture.pointer) >= 0 &&
      Number(viewportGesture.pointer) <= 0xffffffff && ['pending', 'transform', 'marquee'].includes(String(viewportGesture.kind)) &&
      typeof viewportGesture.marqueeOnDrag === 'boolean' && finite(viewportGesture.dragThreshold) &&
      Number(viewportGesture.dragThreshold) > 0)) return false;
  if (handle !== null && !(held(handle) && finite((handle as Record<string, unknown>).angle))) return false;
  if (transform !== null && !(held(transform) && object(transform) && layerRef(transform.layer) &&
      Number.isSafeInteger(transform.gesture) && Number(transform.gesture) >= 0 &&
      Number.isSafeInteger(transform.sequence) && Number(transform.sequence) >= 0 &&
      [transform.from, transform.center, transform.anchor, transform.held].every(pair) &&
      (affine(transform.matrix) || (transform.kind === 'resizeGeometry' || transform.kind === 'editPivot') &&
        transform.matrix === undefined) &&
      (transform.scaleCenter === undefined || pair(transform.scaleCenter)) &&
      (transform.rotationStart === undefined || finite(transform.rotationStart)) &&
      (transform.previewMatrix === undefined || affine(transform.previewMatrix)) &&
      (transform.previewValues === undefined || transformPropertyValues(transform.previewValues)) &&
      (transform.layers === undefined || Array.isArray(transform.layers) && transform.layers.every(layerRef)) &&
      (transform.hasSnapGuides === undefined || typeof transform.hasSnapGuides === 'boolean') &&
      (transform.affectedFrames === undefined || range(transform.affectedFrames) &&
        transform.affectedFrames[0] < transform.affectedFrames[1] &&
        transform.affectedFrames[1] <= doc.snapshot.duration)))
    return false;
  return Array.isArray(selections) && selections.every(editorTarget) &&
    (selections.length === 0 ? selection === null : editorTarget(selection) && sameEditorTarget(selection, selections[0])) &&
    (selectionSource === null || object(selectionSource) && typeof selectionSource.file === 'string' &&
      indexPath(selectionSource.layers)) && (hud === null || geometry(hud)) &&
    (marquee === null || marqueeBounds(marquee, doc.size)) && (hover === null || layerRef(hover));
}

function landing(value: unknown) {
  return object(value) && Array.isArray(value.rows) && value.rows.every(row =>
    object(row) && typeof row.occurrence === 'string' && typeof row.track === 'string' &&
    Number.isSafeInteger(row.start) && Number.isSafeInteger(row.end));
}

/** Edits that place a layer say which values they wrote. A drag says so when it ends. */
function placesLayer(command: EditorCommand): boolean {
  switch (command.op) {
    case 'finishTransform':
    case 'transformLayer':
    case 'nudgeSelection':
    case 'centerPivot':
    case 'setGeometryAnchor':
      return true;
    default:
      return command.op === 'viewportInput' && command.phase === 'up';
  }
}

function validateEditorResult(
  command: EditorCommand, result: unknown, doc: ViewerDocument, transition?: MetadataDocument,
) {
  if (!object(result)) throw new Error('Invalid native editor reply');
  let valid;
  switch (command.op) {
    case 'renameTimeline':
    case 'addMarker':
    case 'setMarker':
    case 'setTrackEnabled':
    case 'movePlacement':
    case 'updatePlacementMove':
    case 'cancelPlacementMove':
    case 'updateTransform':
    case 'finishTransform':
    case 'cancelTransform':
    case 'transformLayer':
    case 'nudgeSelection':
    case 'viewportInput':
    case 'beginTextEdit':
    case 'textEditInput':
    case 'textEditPoint':
    case 'finishTextEdit':
    case 'setProperty':
    case 'setKeyed':
    case 'moveKey':
    case 'removeKey':
    case 'setEasing':
    case 'centerPivot':
    case 'setGeometryAnchor':
    case 'placeMedia':
    case 'remove':
    case 'undo':
    case 'redo':
    case 'reload':
      valid = editorState(result.state, doc) &&
        (transition
          ? object(result.change) && result.change.fromRevision === transition.change.fromRevision &&
            result.change.toRevision === transition.change.toRevision
          : result.change === null) &&
        (result.feedback === undefined || (!transition && object(result.feedback) &&
          result.feedback.kind === 'rejection' &&
          typeof result.feedback.code === 'string' && result.feedback.code.length > 0 &&
          typeof result.feedback.message === 'string' && result.feedback.message.trim().length > 0)) &&
        (result.placed === undefined || landing(result.placed)) &&
        (result.transformValues === undefined ||
          Boolean(transition && placesLayer(command) && transformPropertyValues(result.transformValues)));
      break;
    case 'layerGeometry':
      valid = geometry(result);
      break;
    case 'handleAt':
      valid = result.handle === null || object(result.handle) && typeof result.handle.kind === 'string';
      break;
    case 'properties':
      valid = Number.isSafeInteger(result.frame) && Array.isArray(result.easings) &&
        result.easings.every(name => typeof name === 'string') &&
        Array.isArray(result.layers) && result.layers.every(listed =>
          object(listed) && layerRef(listed.layer) && typeof listed.kind === 'string' &&
          Array.isArray(listed.properties) && listed.properties.every(property =>
            object(property) && typeof property.name === 'string' && typeof property.type === 'string' &&
            typeof property.state === 'string' &&
            (property.keys === undefined || Array.isArray(property.keys) && property.keys.every(key =>
              object(key) && Number.isSafeInteger(key.frame)))));
      break;
    case 'listMedia':
      valid = Array.isArray(result.items) && result.items.every(item =>
        object(item) && typeof item.source === 'string' && typeof item.name === 'string' && typeof item.kind === 'string');
      break;
    case 'importMedia':
      valid = Array.isArray(result.sources) && result.sources.every(source => typeof source === 'string');
      break;
    case 'landMedia':
      valid = landing(result);
      break;
    case 'hitTest':
      valid = typeof result.indeterminate === 'boolean' && Array.isArray(result.hits) &&
        result.hits.every(layerRef) && (result.obstruction === undefined || layerRef(result.obstruction)) &&
        (result.fallbackPlacement === undefined || typeof result.fallbackPlacement === 'string' &&
          !result.indeterminate && result.hits.length === 0);
      break;
    case 'inspect':
      valid = result.duration === doc.snapshot.duration && Array.isArray(result.placements) &&
        result.placements.every(placement) && object(result.definitions) && fontReport(result.fontReport);
      break;
    case 'render':
      valid = result.revision === doc.revision && result.frame === command.frame && Array.isArray(result.pixels);
      break;
    default:
      valid = editorState(result, doc);
  }
  if (!valid) throw new Error('Invalid native editor result for ' + command.op);
}

class EditorRequestError extends RenderRequestError {
  readonly detail: { code: string; message: string; diagnostics?: RenderDiagnostic[] };
  constructor(code: string, message: string, diagnostics?: RenderDiagnostic[]) {
    super(message, diagnostics ?? []);
    this.detail = { code, message, ...(diagnostics && { diagnostics }) };
  }
}

function exportStatus(value: unknown): NativeExportStatus {
  if (object(value)) {
    switch (value.state) {
      case 'idle':
      case 'cancelled':
        return { state: value.state };
      case 'running':
      case 'cancelling': {
        const frames = integer(value.frames, 'export duration');
        const rendered = integer(value.rendered, 'export progress', frames);
        if (frames > 0) return { state: value.state, rendered, frames };
        break;
      }
      case 'completed': {
        const report = value.report;
        if (object(report) && typeof report.rgba_sha256 === 'string' && /^[0-9a-f]{64}$/i.test(report.rgba_sha256)) {
          return { state: 'completed', report: {
            frames: integer(report.frames, 'exported frames'),
            audio_sample_frames: integer(report.audio_sample_frames, 'exported audio samples'),
            audio_sample_rate: integer(report.audio_sample_rate, 'exported audio sample rate'),
            rgba_sha256: report.rgba_sha256,
            diagnostics: renderDiagnosticRanges(report.diagnostics),
            painter: typeof report.painter === 'string' ? report.painter : undefined,
          } };
        }
        break;
      }
      case 'failed':
        if (typeof value.error === 'string') return { state: 'failed', error: value.error, diagnostics: renderDiagnosticRanges(value.diagnostics) };
        break;
    }
  }
  throw new Error('Invalid Nothing export status');
}

export interface SessionOptions {
  renderPolicy?: RenderPolicy;
  /** The shaders of the project may run. A shader is a program, so say this only for a project that somebody trusts. */
  allowShaders?: boolean;
}

export class NativeSession implements ViewerBridge {
  document!: ViewerDocument;
  private readonly child: ChildProcess;
  private readonly requests = new Map<number, Waiter>();
  private serial = 0;
  private stopped?: Error;
  private closing?: Promise<void>;
  readonly closed: Promise<void>;
  private changeListeners = new Set<() => void>();
  private missedChange?: number;
  private readonly refusal = Promise.withResolvers<string[]>();
  private strictRenderAvailable = false;

  private constructor(executable: string, project: string, mode: string[], { renderPolicy, allowShaders }: SessionOptions, signal?: AbortSignal) {
    const flags = [...(renderPolicy === 'strict' ? ['--strict'] : []), ...(allowShaders ? ['--allow-shaders'] : [])];
    this.child = spawnWorker(executable, [...mode, ...flags, project], signal);
    let diagnostic = '';
    this.child.stderr!.setEncoding('utf8').on('data', data => { diagnostic = (diagnostic + data).slice(-4096); });
    this.child.on('error', error => this.fail(error));
    this.child.stdin!.on('error', error => this.fail(error));
    this.closed = new Promise(done => this.child.once('close', (code, signal) => {
      this.fail(new Error('Nothing process closed (' + (signal ?? code) + ') ' + diagnostic.trim()));
      done();
    }));
    void this.receive().catch(error => {
      this.fail(error);
      this.child.kill();
      // Nobody reads the rest of its bytes now, and with some left it would never count as closed.
      this.child.stdio[3]!.destroy();
    });
  }

  static async open(executable: string, project: string, signal?: AbortSignal, options: SessionOptions & { editor?: boolean } = {}): Promise<NativeSession> {
    return new NativeSession(executable, project, options.editor ? ['--editor'] : [], options, signal)
      .acceptInspection(Boolean(options.editor), options.renderPolicy);
  }

  /** Start one staged editor open. The candidate picture and accepted session settle independently. */
  static beginOpening(executable: string, project: string, request: OpeningPictureRequest, signal?: AbortSignal, options: SessionOptions = {}): {
    picture: Promise<OpeningPicture | null>;
    ready: Promise<NativeSession>;
    close(): Promise<void>;
  } {
    signal?.throwIfAborted();
    const { frame, generation, pictureTarget, pictureTargetGeneration } = request;
    const session = new NativeSession(executable, project, ['--editor', '--opening-picture'], options);
    if (signal) {
      const abort = () => { void session.close().catch(() => {}); };
      signal.addEventListener('abort', abort, { once: true });
      void session.closed.then(() => signal.removeEventListener('abort', abort));
    }
    const picture = session.request('openingpicture', { frame, generation, pictureTarget, pictureTargetGeneration }).then(({ fields, rgba }) => {
      if (session.closing) return null;
      const openingId = integer(fields.openingId, 'opening identity');
      if (openingId !== fields.id || fields.revision !== undefined)
        throw new Error('Invalid opening picture identity');
      if (fields.frame !== frame || fields.generation !== generation || fields.pictureTargetGeneration !== pictureTargetGeneration)
        throw new Error('Host returned a mismatched opening picture');
      if (fields.empty === true && !rgba) return null;
      if (!rgba || fields.empty !== undefined)
        throw new Error('Host returned a mismatched opening picture');
      const width = integer(fields.width, 'opening width', 8192);
      const height = integer(fields.height, 'opening height', 8192);
      if (pictureTarget.kind === 'fit' && (width > pictureTarget.width || height > pictureTarget.height))
        throw new Error('Opening picture exceeds the requested bounds');
      return { openingId, frame, generation, pictureTargetGeneration, width, height,
        rgba, ...renderResult(fields) };
    });
    return { picture, ready: session.acceptInspection(true, options.renderPolicy), close: () => session.close() };
  }

  private async acceptInspection(editor: boolean, policy?: RenderPolicy): Promise<NativeSession> {
    try {
      const { fields } = await this.request('inspect');
      if (this.closing) throw new Error('Nothing session disposed');
      confirmRenderPolicy(policy, fields.renderPolicy);
      this.strictRenderAvailable = fields.supportsStrictRender === true;
      this.document = document(fields);
      if (Boolean(this.document.editable) !== editor) throw new Error('Unexpected native editor grant');
      return this;
    } catch (error) {
      if (!this.closing) this.terminate();
      throw error;
    }
  }

  private fail(error: Error) {
    this.stopped ??= error;
    this.changeListeners.clear();
    for (const waiter of this.requests.values()) waiter.reject(this.stopped);
    this.requests.clear();
  }

  private async receive() {
    const payload = new PayloadReader(this.child.stdio[3] as Readable);
    for await (const line of createInterface({ input: this.child.stdout!, crlfDelay: Infinity })) {
      const fields: unknown = JSON.parse(line);
      if (!object(fields)) throw new Error('Invalid Nothing response');
      if (fields.event === 'inputsChanged' && fields.id === undefined) {
        const revision = integer(fields.revision, 'change notice revision');
        if (this.closing || this.stopped || (this.document && revision < this.document.revision)) continue;
        if (!this.changeListeners.size) this.missedChange = revision;
        else for (const listener of this.changeListeners) listener();
        continue;
      }
      if (typeof fields.ok !== 'boolean') throw new Error('Invalid Nothing response');
      const id = integer(fields.id, 'request id'), pending = this.requests.get(id);
      if (!pending) throw new Error('Unknown Nothing response id');
      if (fields.ok === false) {
        if (fields.bytes !== undefined && fields.bytes !== 0) throw new Error('Unexpected failed Nothing picture bytes');
        const editorError = fields.editorError;
        const diagnostics = renderDiagnostics(fields.diagnostics);
        pending.reject(object(editorError) && typeof editorError.code === 'string' &&
          typeof editorError.message === 'string' ? new EditorRequestError(editorError.code, editorError.message, diagnostics)
          : renderRequestError(fields));
        this.noticeShaders({ files: refusedShaders(diagnostics), allowed: false });
      } else {
        if (projectShaders(fields.shaders)) this.noticeShaders(fields.shaders);
        let rgba: Uint8Array | undefined;
        if (fields.bytes !== undefined && fields.bytes !== 0) {
          const { longest } = pending;
          const width = integer(fields.width, 'width', longest), height = integer(fields.height, 'height', longest);
          if (!width || !height || fields.bytes !== width * height * 4) throw new Error('Invalid RGBA payload size');
          rgba = await payload.read(fields.bytes as number);
        }
        pending.resolve({ fields, rgba });
      }
      this.requests.delete(id);
    }
  }

  private request(op: string, args: Json = {}): Promise<Reply> {
    if (this.stopped || (this.closing && op !== 'close')) return Promise.reject(this.stopped ?? new Error('Session closing'));
    if (this.requests.size >= 16) return Promise.reject(new Error('Nothing host command queue full'));
    const id = ++this.serial;
    const revision = op === 'inspect' || op === 'close' ? undefined : this.document?.revision;
    const line = JSON.stringify({ id, op, revision, ...args }) + '\n';
    return new Promise((resolve, reject) => {
      // An outline can take a whole surface, and a surface can be larger than a picture.
      this.requests.set(id, { resolve, reject, longest: op === 'hud' ? 16_384 : 8192 });
      (this.child.stdin as Writable).write(line);
    });
  }

  async inspect() { return document((await this.request('inspect')).fields); }
  async inspectCurrent() { return this.stopped || this.closing ? undefined : this.document; }
  /** Native work counters for a headless benchmark of the accepted revision. */
  async stats() {
    const { fields } = await this.request('stats');
    if (fields.revision !== this.document.revision || !object(fields.frames))
      throw new Error('Invalid Nothing session stats');
    const frames = fields.frames;
    return { revision: fields.revision, audioPreparations: integer(fields.audioPreparations, 'audio preparations'),
      frames: {
        hits: integer(frames.hits, 'frame cache hits'), misses: integer(frames.misses, 'frame cache misses'),
        inherited: integer(frames.inherited, 'inherited frames'), entries: integer(frames.entries, 'resident frames'),
        bytes: integer(frames.bytes, 'resident frame bytes'), budgetBytes: integer(frames.budgetBytes, 'frame budget'),
      } };
  }
  onProjectChange(listener: () => void) {
    if (this.stopped || this.closing) throw this.stopped ?? new Error('Session closing');
    this.changeListeners.add(listener);
    const missed = this.missedChange;
    this.missedChange = undefined;
    if (missed !== undefined && missed >= this.document.revision) listener();
    return () => { this.changeListeners.delete(listener); };
  }
  /**
   * Resolves once the project has shaders that may not run, with their files.
   * That can be as it opens, or later, when somebody links the first one.
   */
  get refusedShaders(): Promise<string[]> { return this.refusal.promise; }
  private noticeShaders({ files, allowed }: ProjectShaders) {
    if (files.length && !allowed) this.refusal.resolve(files);
  }
  /** Give consent. The next revision runs the shaders, and a change notice says that there is one to load. */
  async allowShaders() { await this.request('allowshaders', { revision: undefined }); }
  private transition(reply: Reply, previous: ViewerDocument): ReopenedDocument {
    const accepted = document(reply.fields);
    const change = reply.fields.change;
    if (previous.editable !== accepted.editable || !isRevisionChange(change, accepted.snapshot) ||
        !continuesSession(previous, accepted, change))
      throw new Error('Mismatched project revision change');
    const parked = picture(reply, integer(reply.fields.generation, 'generation'));
    if (parked.revision !== accepted.revision || parked.frame >= accepted.snapshot.duration ||
        (!parked.pictureTargetGeneration && (parked.width !== accepted.size[0] || parked.height !== accepted.size[1])))
      throw new Error('Mismatched parked picture on reopen');
    return { ...accepted, parked, change };
  }

  private metadataTransition(reply: Reply, previous: ViewerDocument): MetadataDocument {
    const accepted = document({ ...reply.fields, waveforms: previous.waveforms });
    const change = reply.fields.change;
    if (reply.rgba || previous.editable !== accepted.editable ||
        !isRevisionChange(change, accepted.snapshot) || !continuesSession(previous, accepted, change) ||
        accepted.size.some((value, i) => value !== previous.size[i]) ||
        accepted.snapshot.fps.some((value, i) => value !== previous.snapshot.fps[i]) ||
        accepted.snapshot.duration !== previous.snapshot.duration ||
        change.damage.picture.kind !== 'none' || change.damage.audio.kind !== 'none' ||
        change.timeline.kind !== 'known' || change.timeline.occurrences.length || change.timeline.thumbnails.length)
      throw new Error('Invalid metadata-only revision');
    return { ...accepted, change };
  }

  async reopen(frame?: number) {
    const previous = this.document;
    const { parked, change, ...accepted } = this.transition(await this.request('reopen', { frame }), previous);
    this.document = accepted;
    return { ...accepted, parked, change };
  }

  async editor<C extends EditorCommand>(command: C): Promise<EditorReply<C>> {
    if (!this.document.editable) throw new Error('Editor session is unavailable');
    if (command.op === 'setHover' && !this.document.supportsAddressedHover)
      throw new Error('Addressed hover is unavailable');
    const previous = this.document;
    try {
      // Read the current state while a commit reply might still be in transit.
      const reply = await this.request('editor', command.op === 'getState' ? { command, revision: undefined } : { command });
      const metadata = reply.fields.metadataOnly === true ? this.metadataTransition(reply, previous) : undefined;
      const transition = metadata || reply.fields.change === undefined ? undefined : this.transition(reply, previous);
      if (reply.rgba && !transition) throw new Error('Unexpected picture in native editor reply');
      const revision = transition ?? metadata;
      validateEditorResult(command, reply.fields.result, revision ?? this.document, revision);
      if (revision) {
        const { parked: _, change: __, ...accepted } = { parked: undefined, ...revision };
        this.document = accepted;
      }
      return { result: reply.fields.result as EditorResult<C>, ...(transition && { transition }), ...(metadata && { metadata }) };
    } catch (error) {
      if (error instanceof EditorRequestError) return { error: error.detail };
      throw error;
    }
  }

  async editorPreview(
    revision: number, frame: number, gesture: number, after: number, measure = false, draft = false,
  ): Promise<TransformPicture | null> {
    const { editable, sessionId, size } = this.document;
    if (!editable) throw new Error('Editor session is unavailable');
    const began = measure ? performance.now() : 0;
    const reply = await this.request('editorpreview', {
      revision, frame, gesture, after, ...(measure && { measure }), ...(draft && { draft }),
    });
    const nativePullMs = measure ? performance.now() - began : 0;
    const { fields } = reply;
    if (fields.empty === true && !reply.rgba) return null;
    const shown = picture(reply, integer(fields.generation, 'generation'), frame);
    const sequence = integer(fields.sequence, 'editor preview sequence');
    if (fields.sessionId !== sessionId || fields.gesture !== gesture || sequence <= after ||
        shown.revision !== revision ||
        (!shown.pictureTargetGeneration && (shown.width !== size[0] || shown.height !== size[1])))
      throw new Error('Host returned a mismatched editor preview');
    const stamp = fields.timing;
    const timing = measure && object(stamp) ? {
      setupUs: integer(stamp.setupUs, 'render setup time'),
      composeUs: integer(stamp.composeUs, 'composition time'),
      submitAndReadbackUs: integer(stamp.submitAndReadbackUs, 'GPU submission and readback time'),
      nativePullMs,
    } : undefined;
    return { ...shown, sessionId, gesture, sequence, ...(timing && { timing }) };
  }

  async hud(revision: number, frame: number, view?: HudView): Promise<HudSample> {
    const doc = this.document;
    if (!doc.editable) throw new Error('Editor HUD is unavailable');
    const surface = view?.size ?? doc.size;
    const reply = await this.request('hud', { revision, frame, ...(view && { view }) });
    const hudVersion = integer(reply.fields.hudVersion, 'HUD version');
    const transform = hudTransform(reply.fields.transform);
    const sample = { hudVersion, ...(transform && { transform }) };
    if (reply.fields.empty === true && !reply.rgba) return { ...sample, tile: null };
    const tile = picture(reply, integer(reply.fields.generation, 'generation'), frame);
    const x = integer(reply.fields.x, 'HUD x'), y = integer(reply.fields.y, 'HUD y');
    if (tile.revision !== revision || tile.width + x > surface[0] || tile.height + y > surface[1])
      throw new Error('Host returned a mismatched HUD tile');
    return { ...sample, tile: { ...tile, x, y } };
  }

  /** A picture of an item of the media list. The film is not changed. Null for a sound. */
  async mediaPicture(source: string, frame: number, width: number): Promise<MediaPicture | null> {
    if (!this.document.editable) throw new Error('The media list is unavailable');
    const reply = await this.request('media', { source, frame, width });
    if (reply.fields.empty === true && !reply.rgba) return null;
    const shown = picture(reply, integer(reply.fields.generation, 'generation'));
    if (shown.width > width || shown.width * shown.height * 4 !== shown.rgba.length)
      throw new Error('Host returned a mismatched media picture');
    return { frame: shown.frame, frames: integer(reply.fields.frames, 'frames'),
      width: shown.width, height: shown.height, rgba: shown.rgba, ...renderResult(reply.fields) };
  }

  async seek(frame: number, generation = 1, previewOnly = false, target?: PictureTargetRequest, draft = false) {
    return picture(await this.request('seek', {
      frame, generation, ...(previewOnly && { previewOnly }), ...target, ...(draft && { draft }),
    }), generation, frame);
  }
  async clearSkim(generation: number) { await this.request('clearskim', { generation, revision: undefined }); }
  async audition({ frame, sequence, revision }: AudioSkimRequest) {
    if (!this.document.supportsAudioSkim) return;
    const { fields, rgba } = await this.request('audition', { frame, sequence, revision });
    if (rgba || fields.sequence !== sequence ||
        !['scheduled', 'silent', 'unavailable', 'superseded'].some(status => status === fields.status))
      throw new Error('Host returned a mismatched audio skim acknowledgement');
  }
  async audioLevels(): Promise<[number, number]> {
    if (!this.document.supportsAudioLevels) return [0, 0];
    const { fields: { peaks }, rgba } = await this.request('audiolevels', { revision: undefined });
    if (rgba || !Array.isArray(peaks) || peaks.length !== 2)
      throw new Error('Invalid Nothing audio levels');
    const [left, right] = peaks;
    if (typeof left !== 'number' || !Number.isFinite(left) || left < 0 ||
        typeof right !== 'number' || !Number.isFinite(right) || right < 0)
      throw new Error('Invalid Nothing audio levels');
    return [left, right];
  }
  async setPictureTarget(target: PictureTargetRequest) {
    // This control is scoped to the process and can race with an accepted revision transition.
    try {
      const reply = await this.request('picturetarget', { revision: undefined, ...target });
      if (integer(reply.fields.pictureTargetGeneration, 'picture target generation') !== target.pictureTargetGeneration)
        throw new Error('Host returned a mismatched picture target');
      return reply.rgba ? picture(reply, integer(reply.fields.generation, 'generation')) : null;
    } catch (error) {
      if (error instanceof Error && error.message === 'seek superseded') return;
      throw error;
    }
  }
  async thumbnail(frame: number, generation = 1, placement?: string) {
    return picture(await this.request('thumbnail', { frame, generation, placement }), generation, frame);
  }
  async setLoopPlayback(enabled: boolean, sessionId = this.document.sessionId): Promise<boolean> {
    if (typeof enabled !== 'boolean') throw new TypeError('Expected a boolean loop playback setting');
    if (sessionId !== this.document.sessionId) throw new Error('Viewer session changed');
    if (!this.document.supportsLoopPlayback) throw new Error('Loop playback is unavailable');
    const { fields, rgba } = await this.request('setloopplayback', { enabled, revision: undefined });
    if (rgba || fields.bytes !== 0 || fields.loopPlayback !== enabled)
      throw new Error('Host returned a mismatched loop playback acknowledgement');
    return fields.loopPlayback;
  }
  async play(
    frame: number, generation: number, target?: PictureTargetRequest, range?: readonly [number, number], draft = false,
  ) {
    if (range && !this.document.supportsPlaybackRange) throw new Error('Bounded playback is unavailable');
    await this.request('play', { frame, generation, ...target, ...(range && { range }), ...(draft && { draft }) });
  }
  async pause(generation: number) { await this.request('pause', { generation }); }
  async next(generation: number): Promise<PlaybackSample> {
    const reply = await this.request('next', { generation });
    const { ended, bytes, playing } = reply.fields;
    if (ended !== undefined) {
      if (ended !== true || bytes !== 0 || playing !== false || reply.fields.generation !== generation)
        throw new Error('Invalid host playback completion');
      return { picture: null, playing: false, ended };
    }
    return reply.rgba ? { picture: picture(reply, generation), playing: true }
      : { picture: null, playing: playing === true };
  }
  async presented(frame: number, generation: number) { await this.request('presented', { frame, generation }); }

  async startExport(path: string, revision = this.document.revision, renderPolicy?: RenderPolicy) {
    if (renderPolicy === 'strict' && !this.strictRenderAvailable)
      throw new Error('Nothing host does not support strict rendering');
    const { fields } = await this.request('export', { path, revision, renderPolicy });
    confirmRenderPolicy(renderPolicy, fields.renderPolicy ?? (object(fields.status) ? fields.status.renderPolicy : undefined));
    return exportStatus(fields.status);
  }

  async exportStatus() { return exportStatus((await this.request('exportstatus')).fields.status); }
  async cancelExport() { return exportStatus((await this.request('cancelexport')).fields.status); }

  terminate() {
    this.fail(new Error('Nothing session disposed'));
    this.child.kill();
  }

  close(): Promise<void> {
    this.changeListeners.clear();
    return this.closing ??= (async () => {
      const deadline = setTimeout(() => this.terminate(), 3000);
      try { if (!this.stopped) await this.request('close'); }
      finally { this.child.stdin?.end(); await this.closed; clearTimeout(deadline); }
    })();
  }
}
