import { sameEditorTarget, type EditorTarget, type MediaItem, type Picture } from '@nothing/host-kit/types';
import { imageData } from '@nothing/host-kit/preview';
import type { TimelineController } from '@nothing/host-kit/timeline';
import type { EditorPreviewSnapshot, EditorViewInspection, EditorViewSnapshot } from '@nothing/host-kit/viewer';
import { maxEditorCommentImageLength, type EditorComment, type EditorCommentContext } from '../assistant/types.ts';

type Capture = Omit<EditorComment, 'text'>;
type Point = [number, number];
type Region = NonNullable<EditorCommentContext['region']>;

function contextAt({ sessionId, revision, scope, frame, fps }: EditorViewSnapshot): EditorCommentContext {
  return { version: 1, sessionId, revision, scope, projectFrame: frame, fps, targets: [] };
}

function selectionAt(hit: EditorTarget, selection: readonly EditorTarget[]) {
  const selected = selection.some(target => sameEditorTarget(hit, target) ||
    (target.kind === 'layer' && hit.kind === 'layer' && target.occurrence === hit.occurrence &&
      target.layers.length < hit.layers.length && target.layers.every((layer, index) => layer === hit.layers[index])));
  return selected ? selection : [hit];
}

function pictureRegion(anchor: EditorPreviewSnapshot, start: Point, end: Point): Region | undefined {
  const { left, right, top, bottom } = anchor.bounds;
  const x = Math.max(left, Math.min(start[0], end[0]));
  const y = Math.max(top, Math.min(start[1], end[1]));
  const u = Math.min(right, Math.max(start[0], end[0]));
  const v = Math.min(bottom, Math.max(start[1], end[1]));
  if (x >= u || y >= v) return;
  const [a, b] = anchor.toPicture([x, y]), [c, d] = anchor.toPicture([u, v]);
  const first = Math.max(0, Math.floor(a)), second = Math.max(0, Math.floor(b));
  const width = Math.min(anchor.pictureSize[0], Math.ceil(c)) - first;
  const height = Math.min(anchor.pictureSize[1], Math.ceil(d)) - second;
  if (width > 0 && height > 0) return [first, second, width, height];
}

/** Encode only accepted picture pixels, at a bounded size even for large films. */
async function contextImage(picture: Picture, region?: Region): Promise<Capture['image']> {
  const [x, y, width, height] = region ?? [0, 0, picture.width, picture.height];
  const scale = Math.min(1, 640 / Math.max(width, height));
  const canvas = document.createElement('canvas');
  canvas.width = Math.max(1, Math.round(width * scale));
  canvas.height = Math.max(1, Math.round(height * scale));
  const graphics = canvas.getContext('2d');
  if (!graphics) return;
  const bitmap = await createImageBitmap(imageData(picture), x, y, width, height, {
    resizeWidth: canvas.width, resizeHeight: canvas.height, resizeQuality: 'high',
  });
  graphics.drawImage(bitmap, 0, 0);
  bitmap.close();
  const encode = (mimeType: 'image/png' | 'image/jpeg') => {
    const url = canvas.toDataURL(mimeType, 0.85);
    const header = `data:${mimeType};base64,`;
    if (url.startsWith(header) && url.length - header.length <= maxEditorCommentImageLength)
      return { mimeType, data: url.slice(header.length) };
  };
  return encode('image/png') ?? encode('image/jpeg');
}

export function createCommentCapture(inspection: EditorViewInspection, timeline: Pick<TimelineController, 'describeTarget'>) {
  function describe(hit: EditorTarget, selection: readonly EditorTarget[]) {
    return selectionAt(hit, selection).flatMap(target => {
      const detail = target.kind === 'layer' || target.kind === 'placement' ? timeline.describeTarget(target) : undefined;
      return detail ? [detail] : [];
    });
  }

  return {
    previewStart: inspection.preview,
    async previewContext(start: Point, end?: Point, anchor = inspection.preview()): Promise<Capture | undefined> {
      if (!anchor || !inspection.isCurrent(anchor)) return;
      const { picture, bounds } = anchor;
      const context = contextAt(anchor);
      context.pictureSize = anchor.pictureSize;
      let crop: Region | undefined;
      if (end) {
        const region = pictureRegion(anchor, start, end);
        if (!region) return;
        context.region = region;
        const [x, y, width, height] = region;
        const scaleX = picture.width / anchor.pictureSize[0], scaleY = picture.height / anchor.pictureSize[1];
        const left = Math.floor(x * scaleX), top = Math.floor(y * scaleY);
        const right = Math.min(picture.width, Math.ceil((x + width) * scaleX));
        const bottom = Math.min(picture.height, Math.ceil((y + height) * scaleY));
        crop = [left, top, right - left, bottom - top];
      } else {
        if (start[0] < bounds.left || start[0] >= bounds.right || start[1] < bounds.top || start[1] >= bounds.bottom) return;
        const point = anchor.toPicture(start);
        context.point = [Math.floor(point[0]), Math.floor(point[1])];
        const pick = await inspection.hitPreview(anchor, point);
        if (!pick) return;
        const { hits: [layer], fallbackPlacement } = pick;
        if (layer) context.targets = describe({ kind: 'layer', ...layer }, anchor.selections);
        else if (fallbackPlacement) context.targets = describe({ kind: 'placement', occurrence: fallbackPlacement }, anchor.selections);
      }
      const image = await contextImage(picture, crop).catch(() => undefined);
      if (inspection.isCurrent(anchor)) return { context, image };
    },
    timelineContext(client: Point): Capture | undefined {
      const at = inspection.timelineAt(client);
      if (!at) return;
      const { document, hit, frame } = at;
      const context = contextAt(document);
      if (hit.kind === 'clip' || hit.kind === 'edge') {
        context.targets = describe({ kind: 'placement', occurrence: hit.clip.placement.path }, document.selections);
        context.timelineFrame = frame;
      } else if (hit.kind === 'time') context.timelineFrame = hit.frame;
      else return;
      return { context };
    },
    captureMedia(item: MediaItem, sourceFrame?: number): Capture | undefined {
      const document = inspection.document();
      if (!document) return;
      const context = contextAt(document);
      context.targets = [{ kind: 'media', source: item.source, name: item.name, mediaKind: item.kind, sourceFrame }];
      return { context };
    },
    isCurrent({ context }: Capture) { return inspection.isCurrent(context); },
  };
}
