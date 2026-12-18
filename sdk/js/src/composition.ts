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

export type Drawing = { ncf(): Uint8Array };
type Performance = {
  /** Supply a scalar, an array of one or more [time, value] pairs, or null to clear. */
  parameter(name: string, value: number | Keys | null): void;
  delay(action: string, options: { frames: number }): void;
};
export type Placement = Performance & Timing<number, number> & {
  x: Channel<number>;
  y: Channel<number>;
  scaleX: Channel<number>;
  scaleY: Channel<number>;
};

/** Capture one timed source under a portable file stem, even if the input is a mutable Buffer. */
export class Shot {
  readonly name: string;
  readonly frames: number;
  readonly fps: Ratio;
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

/** Place multiple shots on a shared frame clock, keeping separate controls per placement. */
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

  /** Place a window of source frames. Reuse the Shot to share its file across placements. */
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
