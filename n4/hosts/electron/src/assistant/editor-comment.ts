import { maxEditorCommentImageLength, maxEditorCommentLength, type EditorComment, type EditorCommentContext } from './types.ts';

const record = (value: unknown): value is Record<string, unknown> =>
  typeof value === 'object' && value !== null && !Array.isArray(value);
const label = (value: unknown): value is string => typeof value === 'string' && value.length <= 4096;
const address = (value: unknown) => label(value) && value.length > 0;
const frame = (value: unknown): value is number => typeof value === 'number' && Number.isSafeInteger(value) && value >= 0;
const positiveInteger = (value: unknown) => frame(value) && value > 0;
const coordinate = (value: unknown) => typeof value === 'number' && Number.isFinite(value) && value >= 0;
const tuple = (value: unknown, length: number, item: (entry: unknown) => boolean) =>
  Array.isArray(value) && value.length === length && value.every(item);

function target(value: unknown) {
  if (!record(value) || !label(value.name)) return false;
  switch (value.kind) {
    case 'layer':
      return address(value.occurrence) && Array.isArray(value.layers) && value.layers.length <= 128 &&
        value.layers.every(frame) && (value.file === undefined || address(value.file));
    case 'placement':
      return address(value.occurrence) && address(value.track) && Array.isArray(value.project) &&
        tuple(value.project, 2, frame) && value.project[1] > value.project[0] &&
        (value.inpoint === undefined || frame(value.inpoint));
    case 'media':
      return address(value.source) && address(value.mediaKind) && (value.sourceFrame === undefined || frame(value.sourceFrame));
    default:
      return false;
  }
}

function context(value: unknown): value is EditorCommentContext {
  return record(value) && value.version === 1 && address(value.sessionId) && frame(value.revision) &&
    address(value.scope) && frame(value.projectFrame) && tuple(value.fps, 2, positiveInteger) &&
    (value.pictureSize === undefined || tuple(value.pictureSize, 2, positiveInteger)) &&
    (value.point === undefined || tuple(value.point, 2, coordinate)) &&
    (value.region === undefined || tuple(value.region, 4, coordinate)) &&
    (value.timelineFrame === undefined || frame(value.timelineFrame)) &&
    Array.isArray(value.targets) && value.targets.length <= 512 && value.targets.every(target) &&
    (value.targets.length > 0 || value.point !== undefined || value.region !== undefined || value.timelineFrame !== undefined);
}

function image(value: unknown): value is NonNullable<EditorComment['image']> {
  return record(value) && (value.mimeType === 'image/png' || value.mimeType === 'image/jpeg') &&
    typeof value.data === 'string' && value.data.length <= maxEditorCommentImageLength &&
    value.data.length % 4 === 0 && /^[A-Za-z0-9+/]+={0,2}$/.test(value.data);
}

export function readEditorComment(value: unknown): EditorComment {
  if (!record(value) || typeof value.text !== 'string' || !value.text.trim() || value.text.length > maxEditorCommentLength)
    throw new Error('Enter a comment of up to 8,000 characters.');
  if (!context(value.context)) throw new Error('Capture a valid editor target.');
  if (JSON.stringify(value.context).length > 128 * 1024) throw new Error('Select fewer targets for this comment.');
  if (value.image !== undefined && !image(value.image)) throw new Error('The preview image is too large or invalid.');
  return { text: value.text, context: value.context, image: value.image };
}
