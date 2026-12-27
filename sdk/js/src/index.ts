import { identifier } from './controls.js';
import { type Drawing, sequence } from './composition.js';
import { field, pair } from './batches.js';
import { group } from './groups.js';
import { type Filtered, filtered } from './shader.js';
import { type Address, frames, type Rate, rate, type Ratio, type Seconds, span, time } from './time.js';
import { type Channel, type Fill, type Keys, type Targets } from './tracks.js';
import { type Attributes, canvas, fields, type Part, type Point, positive, scalar, serialize, tag } from './xml.js';

export { controls } from './controls.js';
export { type Address, type Rate, type Ratio, ratio, seconds } from './time.js';
export { Composition, type Drawing, type Placement, Shot } from './composition.js';
export type { Group } from './groups.js';
export type { Filtered, Shader } from './shader.js';
export type { Channel, Keys, Track } from './tracks.js';

type Play = {
  /** Absolute start on the scene clock. */
  start: Address;
  /** Playback speed as a positive integer or ratio, default 1. */
  rate?: Rate;
  /** Total passes as a positive integer, default 1. */
  repeat?: number;
  /** Fade-in duration on the scene clock, default 0. */
  fadeIn?: Address;
  /** Fade-out duration on the scene clock, default 0. A frozen play cannot fade out. */
  fadeOut?: Address;
  /** Release the action after playback by default. Use 'freeze' to hold the final pose. */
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
    /** Current start in the frame or seconds unit supplied to play or retime. */
    get start() {
      return current.start;
    },
    /** Replace only the supplied options on this play. A rejected edit leaves its previous timing intact. */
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

/** Create a drawing with positive dimensions and a frame rate. Omit background for transparency or supply #RRGGBBAA. */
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

  /**
   * Link a relative .nothing path for a positive duration. Use parent frames
   * or seconds for start and duration. The source starts at seconds(0) and
   * the translation at [0, 0] by default. Nothing checks the link and its controls.
   */
  sequence(
    href: string, options: { start: Address; duration: Address; sourceStart?: Seconds; at?: Point },
  ): ReturnType<typeof sequence>['handle'] {
    const { handle, draw } = sequence(href, this.#fps, options);
    this.#parts.push(draw);
    return handle;
  }

  /** Append a group at [x, y] with opacity between 0 and 1. Defaults to [0, 0] and 1. */
  group(options?: { at?: Point; opacity?: number }) {
    return group(this.#parts, this.#fps, this.#tracks, options);
  }

  /**
   * Show the scene through a camera, so that a shader can repaint the finished
   * picture (provisional). Omit center or give null on an axis to follow the
   * middle of the canvas there. Zoom is positive and defaults to 1. Positive
   * roll turns the camera clockwise in degrees. A scene takes one camera here.
   */
  camera(
    name: string,
    options: { center?: readonly [number | null, number | null]; zoom?: number; roll?: number } = {},
  ): Filtered {
    fields(options, 'center', 'zoom', 'roll');
    const { center = [null, null], zoom = 1, roll = 0 } = options;
    if (this.#attrs.camera !== undefined) throw new Error('This scene already has camera ' + this.#attrs.camera);
    const [x, y] = pair('center', center, '[x, y]').map((at, i) =>
      at === null ? undefined : field('center[' + i + ']', () => scalar(at))
    );
    const attrs = {
      id: identifier(name, 'a camera name'),
      'center-x': x,
      'center-y': y,
      zoom: field('zoom', () => positive(zoom)),
      roll: field('roll', () => scalar(roll)),
    };
    const parts: Part[] = [];
    this.#attrs.camera = name;
    this.#parts.push(() => tag('camera', attrs, parts.map((draw) => draw())));
    return filtered(parts, this.#fps);
  }

  /** Define a uniquely named gesture with positive duration on this scene's clock. Schedule at least one play before freezing. */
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
      /** Bind an unused numeric group channel in this scene. Keep the track to revise every play. Keys must fit the action. */
      linear(target: Channel<number>, keys: Keys) {
        if (arguments.length > 2) throw new TypeError('action.linear accepts only a target and keys');
        if (typeof target?.linear !== 'function') {
          throw new TypeError(
            'Bind a group property such as group.x to the action. Keep the track for setKey.',
          );
        }
        const add = tracks.get(target);
        if (!add) throw new Error('Target must be a group property of this scene');
        return add(keys, { name, duration: length });
      },
      /**
       * Start on the scene clock. Defaults to one pass at normal speed,
       * no fades and release at the end. Fades must fit the total duration
       * after speed and repeat. Use 'freeze' to hold the last pose without a fade-out.
       */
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
