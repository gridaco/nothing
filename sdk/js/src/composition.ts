import { controls, identifier } from './controls.js';
import { type Address, frames, type Rate, rate, type Ratio, type Seconds, seconds, span } from './time.js';
import { type Timing, timing } from './timing.js';
import { type Channel, channel, type Keys, keysOf } from './tracks.js';
import {
  type Attributes,
  canvas,
  fields,
  type Part,
  type Point,
  position,
  scalar,
  serialize,
  tag,
  transform,
} from './xml.js';

/** An immutable capture from scene.freeze(). Relative links still need their source files. */
export type Drawing = {
  /** Get a fresh copy of the UTF-8 document captured by scene.freeze(). Save it as a .nothing file. */
  ncf(): Uint8Array;
};
type Performance = {
  /**
   * Override a bounded morph on this use. Hold a scalar or interpolate one or
   * more [source time, value] pairs. Pass null to restore the source animation.
   * A checked placement refuses unknown names. Use Nothing to check a relative link.
   */
  parameter(name: string, value: number | Keys | null): void;
  /** Delay every play of this action on this use by a nonnegative number of source frames. Zero clears it. */
  delay(action: string, options: { frames: number }): void;
};
/** One use returned by composition.place(). Its cut, motion and performance are independent of other uses. */
export type Placement = Performance & Timing<number, number> & {
  /** Animate horizontal translation on the parent clock. The initial value is 0. */
  x: Channel<number>;
  /** Animate vertical translation on the parent clock. Positive values move down. */
  y: Channel<number>;
  /** Animate horizontal scale on the parent clock. The initial value is 1. */
  scaleX: Channel<number>;
  /** Animate vertical scale on the parent clock. The initial value is 1. */
  scaleY: Channel<number>;
};

/**
 * Capture bytes or a frozen drawing with a frame rate. Supply a positive frame
 * count and a lowercase file stem such as 'train' (reserved names include 'main').
 * Later edits to an input Buffer leave the captured shot intact.
 */
export class Shot {
  /** File stem used by composition.files(), without the .nothing extension. */
  readonly name: string;
  /** Declared source length. Frame selections must end at or before this exclusive limit. */
  readonly frames: number;
  /** Exact frame rate read from the captured source. */
  readonly fps: Ratio;
  /** Local controls discovered when the shot was captured. Child links remain unresolved. */
  readonly info: ReturnType<typeof controls>;
  #bytes: Uint8Array;

  constructor(name: string, source: Uint8Array | Drawing, options: { frames: number }) {
    fields(options, 'frames');
    if (
      typeof name !== 'string' || !/^[a-z0-9][a-z0-9_-]{0,246}$/.test(name) ||
      /^(main|con|prn|aux|nul|(?:com|lpt)[1-9])$/.test(name)
    ) {
      throw new TypeError('Use a non-reserved lowercase shot name');
    }
    this.name = name;
    this.frames = frames(options.frames, 1);
    const input = source instanceof Uint8Array ? source : source.ncf();
    if (!(input instanceof Uint8Array)) throw new TypeError('Expected drawing bytes');
    this.#bytes = new Uint8Array(input);
    this.info = controls(this.#bytes);
    if (!this.info.fps) throw new Error('A shot needs a frame-rate');
    this.fps = this.info.fps;
    Object.freeze(this);
  }
  /** Copy the captured source bytes without applying any placement's edits. */
  ncf() {
    return this.#bytes.slice();
  }
}

// Every placement owns its assignments, even when its source belongs to several films.
function performance(parts: Part[], shot?: Shot): Performance {
  const inputs = new Map<string, string>();
  const draw = () => {
    const list = [...inputs.keys()].sort().map((key) => key + '=' + inputs.get(key));
    return tag('performance', { inputs: list.join(' ') });
  };
  function assign(key: string, value: string | null) {
    if (value === null) {
      if (inputs.delete(key) && !inputs.size) parts.splice(parts.indexOf(draw), 1);
    } else {
      if (!inputs.size) parts.push(draw);
      inputs.set(key, value);
    }
  }
  return {
    parameter(name, value) {
      identifier(name);
      if (shot && !shot.info.parameters.has(name)) throw new Error(shot.name + ' has no parameter ' + name);
      if (value === null) return assign(name, null);
      const input = typeof value === 'number'
        ? String(scalar(value))
        : keysOf(name, value, scalar, shot?.fps).map((key) => key.value + '@' + span(key.at)).join(',');
      assign(name, input);
    },
    delay(action, options) {
      const key = identifier(action) + '.delay';
      if (shot && !shot.info.actions.includes(action)) {
        throw new Error(shot.name + ' has no action ' + action);
      }
      fields(options, 'frames');
      const count = frames(options.frames);
      assign(key, count ? count + 'f' : null);
    },
  };
}

export function sequence(
  href: string, fps: Ratio, options: { start: Address; duration: Address; sourceStart?: Seconds; at?: Point },
) {
  fields(options, 'start', 'duration', 'sourceStart', 'at');
  if (
    typeof href !== 'string' || !/\.nothing$/i.test(href) ||
    /^[\\/]|[:\x00-\x1f\ufffe\uffff]|\p{Cs}/u.test(href)
  ) {
    throw new TypeError('Use a relative .nothing path');
  }
  const { start, duration, sourceStart = seconds(0), at } = options;
  const clock = timing(fps, start, duration, sourceStart);
  const attrs = { href, ...(at === undefined ? {} : position(at)) };
  const parts: Part[] = [];
  const handle: Performance & Timing<Address, Seconds> = { ...performance(parts), ...clock.handle };
  const draw = () => tag('sequence', { ...clock.attrs(), ...attrs }, parts.map((draw) => draw()));
  return { handle, draw };
}

/** Layer shots in placement order on a canvas of positive width and height. Every shot must match fps. */
export class Composition {
  #attrs: Attributes;
  #fps: Ratio;
  #layers: Part[] = [];
  #shots = new Map<string, Shot>();

  constructor(width: number, height: number, options: { fps: Rate }) {
    fields(options, 'fps');
    this.#fps = rate(options.fps);
    this.#attrs = canvas(width, height, this.#fps);
  }

  /** Place a positive number of frames at start. sourceStart defaults to frame 0. Reuse the same Shot to share its file. */
  place(shot: Shot, options: { start: number; duration: number; sourceStart?: number }): Placement {
    fields(options, 'start', 'duration', 'sourceStart');
    if (!(shot instanceof Shot)) throw new TypeError('Expected a Shot');
    if (shot.fps.compare(this.#fps)) throw new Error('Shot fps must match this composition');
    const existing = this.#shots.get(shot.name);
    if (existing && existing !== shot) throw new Error('Duplicate shot name ' + shot.name);
    const { start, duration, sourceStart = 0 } = options;
    const clock = timing(shot.fps, start, duration, sourceStart, shot.frames);
    const attrs = { ...transform(), href: './' + shot.name + '.nothing' };
    const parts: Part[] = [];
    const axis = (name: string) => channel(name, this.#fps, parts, scalar).property;
    const handle = {
      ...performance(parts, shot),
      ...clock.handle,
      x: axis('translate-x'),
      y: axis('translate-y'),
      scaleX: axis('scale-x'),
      scaleY: axis('scale-y'),
    };
    this.#layers.push(() => tag('sequence', { ...attrs, ...clock.attrs() }, parts.map((draw) => draw())));
    this.#shots.set(shot.name, shot);
    return handle;
  }

  /** Return fresh copies of main.nothing and the source files it references. */
  files(): Map<string, Uint8Array> {
    const files = new Map<string, Uint8Array>();
    files.set('main.nothing', serialize(this.#attrs, this.#layers));
    for (const [name, shot] of this.#shots) files.set(name + '.nothing', shot.ncf());
    return files;
  }
}
