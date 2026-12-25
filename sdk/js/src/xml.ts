import { field, pair } from './batches.js';
import { type Ratio } from './time.js';

export type Point = readonly [number, number];
export type Part = () => string;
export type Attributes = Record<string, string | number | undefined>;

// Plain JS callers get the same refusal as a typed options literal.
export function fields(options: object, ...allowed: string[]) {
  if (!options || typeof options !== 'object' || Array.isArray(options)) {
    throw new TypeError('Expected an options object');
  }
  for (const [key, value] of Object.entries(options)) {
    if (!allowed.includes(key)) throw new TypeError('Unsupported option ' + key);
    if (value === undefined) throw new TypeError('Omit ' + key + ' instead of passing undefined');
  }
}

export function tag(name: string, attrs: Attributes, children: string[] | string = []) {
  let open = '<' + name;
  for (const [key, value] of Object.entries(attrs)) {
    if (value === undefined) continue;
    const text = String(value).replaceAll('&', '&amp;').replaceAll('<', '&lt;').replaceAll('"', '&quot;');
    open += ' ' + key + '="' + text + '"';
  }
  if (typeof children === 'string') return open + '>' + children + '</' + name + '>';
  if (!children.length) return open + ' />';
  return open + '>\n' + children.join('\n').replace(/^/gm, '  ') + '\n</' + name + '>';
}

/** Keep a relative path as written. Only a reader opens the file. */
export function link(href: string, suffix: string) {
  if (
    typeof href !== 'string' || !href.toLowerCase().endsWith(suffix) ||
    // A file has a name before its ending.
    /(^|\/)$/.test(href.slice(0, -suffix.length)) ||
    /^[\\/]|[:\x00-\x1f\ufffe\uffff]|\p{Cs}/u.test(href)
  ) {
    throw new TypeError('Use a relative ' + suffix + ' path');
  }
  return href;
}

export function scalar(value: number) {
  if (!Number.isFinite(value) || Math.abs(value) > 3.4028234663852886e38) {
    throw new TypeError('Expected a finite scalar within single precision range');
  }
  return value;
}

export function positive(value: number) {
  if (Math.fround(scalar(value)) <= 0) {
    throw new RangeError('Expected a positive dimension at single precision');
  }
  return value;
}

export function position(at: Point) {
  const [x, y] = pair('at', at, '[x, y]');
  return { 'translate-x': field('at[0]', () => scalar(x)), 'translate-y': field('at[1]', () => scalar(y)) };
}

export function transform(at: Point = [0, 0], opacity = 1) {
  return { ...position(at), 'scale-x': 1, 'scale-y': 1, rotate: 0, opacity: alpha(opacity) };
}

export function alpha(n: number) {
  if (scalar(n) < 0 || n > 1) throw new RangeError('Opacity must be in [0, 1]');
  return n;
}

export function color(value: string) {
  if (typeof value !== 'string' || !/^#[0-9a-f]{8}$/i.test(value)) {
    throw new TypeError('Use #RRGGBBAA for a color');
  }
  return value;
}

export function canvas(width: number, height: number, fps: Ratio, background?: string) {
  return {
    width: positive(width),
    height: positive(height),
    'frame-rate': String(fps),
    background: background === undefined ? undefined : color(background),
  };
}

export function serialize(attrs: Attributes, parts: Part[]) {
  return new TextEncoder().encode(tag('scene', attrs, parts.map((draw) => draw())) + '\n');
}
