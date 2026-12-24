import { type Filtered, filtered } from './shader.js';
import { type Channel, channel, type Targets } from './tracks.js';
import {
  alpha,
  color,
  fields,
  type Part,
  type Point,
  position,
  positive,
  scalar,
  tag,
  transform,
} from './xml.js';
import type { Ratio } from './time.js';

type GroupOptions = {
  /** Local translation [x, y], initially [0, 0]. */
  at?: Point;
  /** Initial opacity from 0 to 1, default 1. */
  opacity?: number;
};
type TextOptions = {
  /** Local position [x, y] of the anchor. */
  at: Point;
  /** A nonempty font family available to the reader. */
  font: string;
  /** Positive font size in scene units. */
  size: number;
  /** Integer weight from 1 to 1000. */
  weight: number;
  /** Center the text horizontally at the anchor. */
  anchor: 'middle';
  /** Base color in #RRGGBBAA. */
  fill: string;
};
/** A live container from scene.group() or group.group(). Its transforms affect every child. */
export type Group = Filtered & {
  /** Exact local frame rate. Read it before adding a child with mixed frame and seconds keys. */
  readonly fps: Ratio;
  /** Animate horizontal translation in the parent's coordinates. */
  x: Channel<number>;
  /** Animate vertical translation in the parent's coordinates. Positive values move down. */
  y: Channel<number>;
  /** Animate horizontal scale about the local origin. A value of 1 preserves width. */
  scaleX: Channel<number>;
  /** Animate vertical scale about the local origin. A value of 1 preserves height. */
  scaleY: Channel<number>;
  /** Animate group opacity from 0 (invisible) to 1 (opaque). */
  opacity: Channel<number>;
  /** Append a child at local [0, 0] with opacity 1 unless specified. Keep it to animate the children together. */
  group(options?: GroupOptions): Group;
  /** Append a circle centered at [x, y]. Give a positive radius and a #RRGGBBAA fill. */
  circle(options: { at: Point; r: number; fill: string }): void;
  /** Append a centered rectangle with positive dimensions and a #RRGGBBAA fill. Use radius 0 for square corners. */
  rect(options: { at: Point; width: number; height: number; radius: number; fill: string }): void;
  /**
   * Add one centered line using a font available to the reader, a positive
   * size and an integer weight from 1 to 1000. Keep the result to append spans.
   */
  text(copy: string, options: TextOptions): {
    /** Append single-line copy with its own #RRGGBBAA fill. Include any separating space in the copy. */
    span(copy: string, options: { fill: string }): {
      /** Animate just this span's color using #RRGGBBAA keys. */
      fill: Channel<string>;
    };
  };
};

function paint(fill: string, parts: Part[] = []) {
  return tag('fill', {}, [tag('paint', {}, [tag('solid', { color: fill }, parts.map((draw) => draw()))])]);
}

function line(value: string) {
  if (typeof value !== 'string' || /[\x00-\x08\x0a-\x1f\x85\u2028\u2029\ufffe\uffff]|\p{Cs}/u.test(value)) {
    throw new TypeError('Expected single-line text');
  }
  return value;
}

function textContent(value: string) {
  return line(value).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('>', '&gt;');
}

export function group(parent: Part[], fps: Ratio, targets: Targets, options: GroupOptions = {}): Group {
  fields(options, 'at', 'opacity');
  const attrs = transform(options.at, options.opacity);
  const parts: Part[] = [];
  const numeric = (name: string, check = scalar) => {
    const { property, bind } = channel(name, fps, parts, check);
    targets.set(property, bind);
    return property;
  };
  parent.push(() => tag('group', attrs, parts.map((draw) => draw())));
  return {
    ...filtered(parts, fps),
    get fps() {
      return fps;
    },
    x: numeric('translate-x'),
    y: numeric('translate-y'),
    scaleX: numeric('scale-x'),
    scaleY: numeric('scale-y'),
    opacity: numeric('opacity', alpha),
    group: (nested) => group(parts, fps, targets, nested),
    circle(options) {
      fields(options, 'at', 'r', 'fill');
      const shape = tag('shape', position(options.at), [
        tag('circle', { r: positive(options.r) }),
        paint(color(options.fill)),
      ]);
      parts.push(() => shape);
    },
    rect(options) {
      fields(options, 'at', 'width', 'height', 'radius', 'fill');
      const { width, height, radius, at, fill } = options;
      if (scalar(radius) < 0) throw new RangeError('Negative corner radius');
      const rect = tag('rect', {
        width: positive(width),
        height: positive(height),
        'anchor-u': 0.5,
        'anchor-v': 0.5,
        'corner-radius': radius,
      });
      const shape = tag('shape', position(at), [rect, paint(color(fill))]);
      parts.push(() => shape);
    },
    text(copy, options) {
      fields(options, 'at', 'font', 'size', 'weight', 'anchor', 'fill');
      const { font, size, weight, anchor, fill } = options;
      const point = position(options.at);
      // XML preserves tabs in copy but normalizes them to spaces in attributes.
      if (
        !line(font).trim() || font.includes('\t') ||
        anchor !== 'middle' || !Number.isInteger(weight) || weight < 1 || weight > 1000
      ) {
        throw new TypeError('Expected a font, numeric weight and middle anchor');
      }
      const attrs = {
        x: point['translate-x'],
        y: point['translate-y'],
        'font-family': font,
        'font-size': positive(size),
        'font-weight': weight,
        'text-anchor': anchor,
      };
      const base = paint(color(fill));
      const content = textContent(copy);
      const spans: Part[] = [];
      parts.push(() =>
        tag('shape', {}, [tag('text', attrs, content + spans.map((draw) => draw()).join('')), base])
      );
      return {
        span(copy, options) {
          fields(options, 'fill');
          const value = textContent(copy);
          const ink = color(options.fill);
          const tracks: Part[] = [];
          // Whitespace surrounding span markup is literal text.
          spans.push(() => tag('span', {}, value + paint(ink, tracks).replace(/\n */g, '')));
          return { fill: channel('color', fps, tracks, color).property };
        },
      };
    },
  };
}
