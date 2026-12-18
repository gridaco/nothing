import { identifier } from './controls.js';
import { type Drawing, sequence } from './composition.js';
import { group } from './groups.js';
import { type Address, frames, type Rate, rate, type Ratio, type Seconds, span, time } from './time.js';
import { type Channel, type Fill, type Keys, type Targets } from './tracks.js';
import { type Attributes, canvas, fields, type Part, type Point, serialize, tag } from './xml.js';

export { controls } from './controls.js';
export { type Address, type Rate, type Ratio, ratio, seconds } from './time.js';
export { Composition, type Drawing, type Placement, Shot } from './composition.js';
export type { Group } from './groups.js';
export type { Channel, Keys, Track } from './tracks.js';

type Play = {
  start: Address;
  rate?: Rate;
  repeat?: number;
  fadeIn?: Address;
  fadeOut?: Address;
  fill?: Fill;
};

// Build a complete candidate before swapping the occurrence's state.
function occurrence(options: Play, fps: Ratio, duration: Ratio) {
  function checked(p: Play) {
    fields(p, 'start', 'rate', 'repeat', 'fill', 'fadeIn', 'fadeOut');
    const { start, rate: speed = 1, repeat, fill = 'remove', fadeIn, fadeOut } = p;
    const r = rate(speed);
    const passes = repeat === undefined ? 1 : frames(repeat, 1);
    const total = duration.scaled(BigInt(passes) * r.denominator, r.numerator);
    const entry = time(fadeIn === undefined ? 0 : fadeIn, fps);
    const exit = time(fadeOut === undefined ? 0 : fadeOut, fps);
    if (entry.plus(exit).compare(total) > 0n) {
      throw new RangeError('Play fades must fit the scaled duration of ' + total + 's');
    }
    if (fill !== 'remove' && fill !== 'freeze') throw new TypeError('Expected remove or freeze');
    if (fill === 'freeze' && exit.numerator) throw new RangeError('A frozen play cannot fade out');
    return tag('play', {
      rate: String(r),
      fill,
      begin: span(start),
      repeatCount: repeat,
      'fade-in': fadeIn === undefined ? undefined : span(fadeIn),
      'fade-out': fadeOut === undefined ? undefined : span(fadeOut),
    });
  }
  let current = { ...options };
  let xml = checked(current);
  const handle = {
    get start() {
      return current.start;
    },
    retime(change: Partial<Play>) {
      if (!change || typeof change !== 'object' || Array.isArray(change)) {
        throw new TypeError('Expected play options');
      }
      const next = { ...current, ...change };
      xml = checked(next);
      current = next;
    },
  };
  return { handle, draw: () => xml };
}

/** Author one .nothing scene. Frame addresses use this scene's clock. */
export class Scene {
  #parts: Part[] = [];
  #actions = new Set<string>();
  #tracks: Targets = new Map();
  #attrs: Attributes;
  #fps: Ratio;

  constructor(width: number, height: number, options: { fps: Rate; background?: string }) {
    fields(options, 'fps', 'background');
    this.#fps = rate(options.fps);
    this.#attrs = canvas(width, height, this.#fps, options.background);
  }

  /** Link an external drawing. N4 resolves its inputs and source clock at validation. */
  sequence(href: string, options: { start: Address; duration: Address; sourceStart?: Seconds; at?: Point }) {
    const { handle, draw } = sequence(href, this.#fps, options);
    this.#parts.push(draw);
    return handle;
  }

  group(options?: { at?: Point; opacity?: number }) {
    return group(this.#parts, this.#fps, this.#tracks, options);
  }

  /** Bind local tracks to a gesture. Schedule at least one play before freezing. */
  action(name: string, options: { duration: Address }) {
    fields(options, 'duration');
    const { duration } = options;
    if (this.#actions.has(identifier(name))) throw new Error('Duplicate action ' + name);
    const length = time(duration, this.#fps);
    if (!length.numerator) throw new RangeError('Duration must be positive');
    const plays: Part[] = [];
    this.#actions.add(name);
    this.#parts.push(() => {
      if (!plays.length) throw new Error('Action ' + name + ' needs a play');
      return tag('action', { id: name, dur: span(duration) }, plays.map((draw) => draw()));
    });
    const tracks = this.#tracks;
    return {
      linear(target: Channel<number>, keys: Keys) {
        if (arguments.length > 2) throw new TypeError('action.linear accepts only a target and keys');
        if (typeof target?.linear !== 'function') {
          throw new TypeError(
            'Bind a group property such as group.x to the action. Keep the track for setKey.',
          );
        }
        const add = tracks.get(target);
        if (!add) throw new Error('Target must belong to this scene');
        return add(keys, { name, duration: length });
      },
      play: (options: Play) => {
        const { handle, draw } = occurrence(options, this.#fps, length);
        plays.push(draw);
        return handle;
      },
    };
  }

  /** Capture this revision. Calling ncf() always returns a fresh copy of its UTF-8 bytes. */
  freeze(): Drawing {
    const bytes = serialize(this.#attrs, this.#parts);
    return Object.freeze({ ncf: () => bytes.slice() });
  }
}
