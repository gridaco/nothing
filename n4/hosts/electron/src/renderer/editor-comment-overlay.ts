import type { EditorCommentContext } from '../assistant/types.ts';

type Point = [number, number];

function intersect(first: DOMRectReadOnly, second: DOMRectReadOnly) {
  const left = Math.max(first.left, second.left), top = Math.max(first.top, second.top);
  const right = Math.min(first.right, second.right), bottom = Math.min(first.bottom, second.bottom);
  if (left < right && top < bottom) return new DOMRect(left, top, right - left, bottom - top);
}

const clamp = (value: number, low: number, high: number) => Math.max(low, Math.min(value, high));

export function mountCommentOverlay(pane: HTMLElement, picture: HTMLCanvasElement, signal: AbortSignal) {
  const overlay = document.querySelector<HTMLElement>('[data-role=editor-comment-overlay]')!;
  const composer = overlay.querySelector<HTMLElement>('[data-role=editor-comment]')!;
  const form = composer.querySelector('form')!;
  const marker = overlay.querySelector<HTMLElement>('[data-role=editor-comment-marker]')!;
  const region = overlay.querySelector<HTMLElement>('[data-role=editor-comment-region]')!;
  const skim = pane.querySelector<HTMLElement>('[data-role=media-skim]');
  let draft: { at: Point; context: EditorCommentContext } | undefined;

  function showOverlay() {
    if (!overlay.matches(':popover-open')) overlay.showPopover();
  }

  function position(element: HTMLElement, x: number, y: number) {
    element.style.left = `${x}px`;
    element.style.top = `${y}px`;
  }

  function showRegion(box?: DOMRectReadOnly) {
    region.hidden = !box;
    if (!box) return;
    position(region, box.left, box.top);
    region.style.width = `${box.width}px`;
    region.style.height = `${box.height}px`;
  }

  function placeComposer([x, y]: Point) {
    const gap = 8;
    const { offsetWidth: width, offsetHeight: height } = composer;
    const right = x + marker.offsetWidth + gap;
    const left = x - width - gap;
    const fitsRight = right + width <= window.innerWidth - gap;
    const fitsLeft = left >= gap;
    const above = y - marker.offsetHeight - form.offsetHeight - gap;
    const beside = fitsRight || fitsLeft;
    const top = beside ? y - (marker.offsetHeight + form.offsetHeight) / 2 : above >= gap ? above : y + gap;
    const start = fitsRight ? right : fitsLeft ? left : x - width / 2;
    position(composer, clamp(start, gap, window.innerWidth - width - gap), clamp(top, gap, window.innerHeight - height - gap));
  }

  function layoutDraft() {
    if (!draft || composer.hidden) return;
    const { context, at } = draft;
    const { pictureSize, point, region: pixels } = context;
    let anchor = at;
    let outline: DOMRect | undefined;
    let markVisible = true;

    // Preview attachments stay on the captured picture as the viewport moves.
    if (pictureSize && (point || pixels)) {
      const frame = picture.getBoundingClientRect();
      const visiblePicture = intersect(frame, pane.getBoundingClientRect());
      const onFrame = picture.dataset.frame === String(context.projectFrame) &&
        picture.dataset.revision === String(context.revision) && picture.dataset.previewGesture === undefined && (!skim || skim.hidden);
      const scaleX = frame.width / pictureSize[0], scaleY = frame.height / pictureSize[1];
      const clientPoint = ([x, y]: Point): Point => [frame.left + x * scaleX, frame.top + y * scaleY];
      if (pixels) {
        const [left, top, width, height] = pixels;
        const [x, y] = clientPoint([left, top]);
        const box = new DOMRect(x, y, width * scaleX, height * scaleY);
        outline = onFrame && visiblePicture ? intersect(box, visiblePicture) : undefined;
        anchor = outline ? [outline.right, outline.bottom] : [box.right, box.bottom];
        markVisible = !!outline;
      } else if (point && visiblePicture) {
        anchor = clientPoint(point);
        markVisible = onFrame && anchor[0] >= visiblePicture.left && anchor[0] <= visiblePicture.right &&
          anchor[1] >= visiblePicture.top && anchor[1] <= visiblePicture.bottom;
      } else markVisible = false;

      if (visiblePicture) anchor = [clamp(anchor[0], visiblePicture.left, visiblePicture.right),
        clamp(anchor[1], visiblePicture.top, visiblePicture.bottom)];
    }

    showRegion(outline);
    marker.hidden = !markVisible;
    position(marker, ...anchor);
    placeComposer(anchor);
  }

  const resize = new ResizeObserver(layoutDraft);
  resize.observe(pane);
  resize.observe(picture);
  resize.observe(composer);
  const viewport = new MutationObserver(layoutDraft);
  viewport.observe(picture, { attributeFilter: ['style', 'data-frame', 'data-revision', 'data-preview-gesture'] });
  if (skim) viewport.observe(skim, { attributeFilter: ['hidden'] });
  window.addEventListener('resize', layoutDraft, { signal });
  signal.addEventListener('abort', () => {
    resize.disconnect();
    viewport.disconnect();
    overlay.hidePopover();
  }, { once: true });

  function restore() {
    if (draft) {
      composer.hidden = false;
      showOverlay();
      layoutDraft();
      return;
    }
    composer.hidden = marker.hidden = region.hidden = true;
    overlay.hidePopover();
  }

  return {
    composer,
    restore,
    drawRegion(from: Point, to: Point, bounds: DOMRectReadOnly) {
      const box = intersect(new DOMRect(Math.min(from[0], to[0]), Math.min(from[1], to[1]),
        Math.abs(to[0] - from[0]), Math.abs(to[1] - from[1])), bounds);
      if (!box) return restore();
      composer.hidden = marker.hidden = true;
      showOverlay();
      showRegion(box);
    },
    show(at: Point, context: EditorCommentContext) {
      draft = { at, context };
      restore();
    },
    clear() {
      draft = undefined;
      restore();
    },
  };
}
