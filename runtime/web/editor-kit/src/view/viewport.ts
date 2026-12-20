import type { HudView, PictureTarget } from '../client/types.ts';

/** The zoom levels the keyboard and a menu step through. One is true size. */
export const ZOOM_STEPS = [0.1, 0.25, 0.5, 0.75, 1, 1.5, 2, 4, 8, 16, 32];
const LARGEST = ZOOM_STEPS[ZOOM_STEPS.length - 1];
const SMALLEST = ZOOM_STEPS[0];

type Pair = [number, number];

/**
 * Where the preview shows the picture inside its pane.
 *
 * The zoom level counts screen pixels for one picture pixel, so one is true
 * size on any display. Without a level the picture is fitted to the pane and
 * stays fitted when the pane changes size. This is host state. The engine
 * receives the picture target and the view for its outline.
 */
export class PreviewViewport {
  private picture: Pair;
  private pane: Pair = [0, 0];
  private surface: Pair = [0, 0];
  private density = 1;
  private level?: number;
  /** The picture point at the middle of the pane. */
  private middle: Pair;

  constructor(picture: Pair) {
    this.picture = picture;
    this.middle = [picture[0] / 2, picture[1] / 2];
  }

  /** `pane` is in CSS pixels and `density` is screen pixels for one of them. */
  resize(pane: Pair, density: number, surface?: Pair) {
    this.pane = pane;
    this.density = density > 0 ? density : 1;
    this.surface = surface ?? [Math.round(pane[0] * this.density), Math.round(pane[1] * this.density)];
  }

  setPicture(picture: Pair) {
    if (picture[0] === this.picture[0] && picture[1] === this.picture[1]) return;
    this.picture = picture;
    this.middle = [picture[0] / 2, picture[1] / 2];
  }

  get fitted() { return this.level === undefined; }

  /** Screen pixels for one picture pixel. */
  get zoom() { return this.level ?? this.fitScale * this.density; }

  /** Sample the whole picture at display density, even when the pane clips it. */
  get pictureTarget(): PictureTarget | undefined { return this.targetForDocument(); }

  targetForDocument(nativePictureOnly = false): PictureTarget | undefined {
    if (this.pane[0] <= 0 || this.pane[1] <= 0 || this.surface[0] <= 0 || this.surface[1] <= 0) return;
    const zoom = this.zoom;
    if (nativePictureOnly || zoom >= 1) return { kind: 'native' };
    const [width, height] = this.picture.map(extent => Math.max(1, Math.round(extent * zoom)));
    return { kind: 'fit', width, height };
  }

  /** CSS pixels for one picture pixel. */
  get scale() {
    return this.level === undefined ? this.fitScale : this.level / this.density;
  }

  private get fitScale() {
    const [w, h] = this.picture, [pw, ph] = this.pane;
    const fit = Math.min(pw / w, ph / h);
    return fit > 0 && Number.isFinite(fit) ? fit : 1 / this.density;
  }

  /** The picture's corner in the pane, in CSS pixels, on a whole screen pixel. */
  get origin(): Pair {
    return this.corner.map(at => Math.round(at * this.density) / this.density + 0) as Pair;
  }

  /** The corner before it is moved to a whole pixel. Steps of one gesture build on this, so they do not drift. */
  private get corner(): Pair {
    const scale = this.scale;
    return [0, 1].map(axis => {
      const content = this.picture[axis] * scale, room = this.pane[axis];
      // A picture that fits is centered. A larger one never shows what is beside it.
      return content <= room ? (room - content) / 2
        : Math.max(room - content, Math.min(0, room / 2 - this.middle[axis] * scale));
    }) as Pair;
  }

  /** The view an outline is drawn for: the pane in screen pixels. */
  get view(): HudView {
    const [x, y] = this.origin;
    return {
      scale: this.zoom,
      origin: [Math.round(x * this.density), Math.round(y * this.density)],
      size: [Math.max(1, this.surface[0]), Math.max(1, this.surface[1])],
      density: this.density,
    };
  }

  /** A point of the pane, in CSS pixels, as a point of the picture. */
  toPicture([x, y]: Pair): Pair {
    const scale = this.scale, [left, top] = this.origin;
    return [(x - left) / scale, (y - top) / scale];
  }

  fit() {
    this.level = undefined;
    this.middle = [this.picture[0] / 2, this.picture[1] / 2];
  }

  /** Zoom to `level`, keeping the picture point under `anchor` where it is. */
  zoomTo(level: number, anchor: Pair = [this.pane[0] / 2, this.pane[1] / 2]) {
    if (!(level > 0) || !Number.isFinite(level)) return;
    const before = this.scale, [left, top] = this.corner;
    const held = [(anchor[0] - left) / before, (anchor[1] - top) / before];
    // The fitted size can be smaller than the smallest step. Zooming out stops at whichever is less.
    const least = Math.min(SMALLEST, this.fitScale * this.density);
    this.level = Math.max(least, Math.min(LARGEST, level));
    const scale = this.scale;
    this.settle([anchor[0] - held[0] * scale, anchor[1] - held[1] * scale]);
  }

  zoomBy(factor: number, anchor?: Pair) {
    this.zoomTo(this.zoom * factor, anchor);
  }

  /** The next level in `ZOOM_STEPS` above or below the current zoom. */
  step(direction: 1 | -1, anchor?: Pair) {
    const zoom = this.zoom, slack = 1e-6;
    const next = direction > 0 ? ZOOM_STEPS.find(level => level > zoom * (1 + slack))
      : ZOOM_STEPS.findLast(level => level < zoom * (1 - slack));
    if (next !== undefined) this.zoomTo(next, anchor);
  }

  /** Move the picture by CSS pixels. A fitted picture has nowhere to go. */
  pan(dx: number, dy: number) {
    if (this.fitted) return;
    const [x, y] = this.corner;
    this.settle([x + dx, y + dy]);
  }

  /** Keep the middle that the limits allow, so a push past an edge is not remembered. */
  private settle(corner: Pair) {
    const scale = this.scale;
    this.middle = [(this.pane[0] / 2 - corner[0]) / scale, (this.pane[1] / 2 - corner[1]) / scale];
    const [x, y] = this.corner;
    this.middle = [(this.pane[0] / 2 - x) / scale, (this.pane[1] / 2 - y) / scale];
  }
}
