import { batch, field, pair } from './batches.js';
import { type Address, frames, type Ratio, span, time } from './time.js';
import { fields, type Part, tag } from './xml.js';

export type Fill = 'remove' | 'freeze';
/** An array of [integer frame or seconds(...), value] pairs in strictly increasing time order. */
export type Keys<T = number> = readonly (readonly [Address, T])[];
type Key<T> = { unit: 'frame' | 'time'; at: Address; instant: Ratio; value: T };
type KeyEdit<T> = { value: T } & ({ frame: number; at?: never } | { at: Address; frame?: never });
type Options = {
  /** By default the track stops contributing at its end. Use 'freeze' to keep the last value. */
  fill?: Fill;
  /** Total passes, a positive integer. Omit for a single pass. */
  repeat?: number;
  /** Allow another track on the same channel. Defaults to false. Save each returned track for edits. */
  overlap?: boolean;
};
type Action = { name: string; duration: Ratio };
/** The track returned by a binding edits existing keys on that contribution only. */
export type Track<T> = {
  /**
   * Replace a key on the track returned by linear or hold. T is the property's
   * value type. Use frame for an integer frame, or at for either kind of
   * Address (a frame or seconds(...)). Match the original unit. An unknown
   * address leaves the track intact.
   */
  setKey(edit: KeyEdit<T>): void;
};
/**
 * Animate a property with linear or hold. Both play once and release the
 * property at the last key by default. Use a positive repeat count for more
 * passes. To add a second track, opt in with overlap and keep each track.
 * Direct setKey requires a single ordinary track on the property's own clock.
 */
export type Channel<T> = Track<T> & {
  /** Interpolate at least two [time, value] pairs. Use fill: 'freeze' to hold the final value. */
  linear(keys: Keys<T>, options?: Options): Track<T>;
  /** Step through an array of at least two [time, value] pairs. Keep the track for setKey. */
  hold(keys: Keys<T>, options?: Options): Track<T>;
};
export type Targets = Map<Channel<number>, (keys: Keys, action: Action) => Track<number>>;

// A linked file can defer cross-unit comparisons. A known clock cannot.
export function keysOf<T>(name: string, keys: Keys<T>, check: (value: T) => T, fps?: Ratio, min = 1): Key<T>[] {
  const rows = batch(name + ' keys', keys, '[time, value] pairs');
  if (rows.length < min) {
    throw new RangeError(`${name} needs at least ${min} ${min === 1 ? 'key' : 'keys'}`);
  }
  const previous = new Map<string, { index: number; instant: Ratio; at: Address }>();
  return rows.map((row, i) => {
    const path = name + ' keys[' + i + ']';
    const [at, value] = pair(path, row, '[time, value]');
    const unit = typeof at === 'number' ? 'frame' : 'time';
    const clock = fps ? 'scene' : unit;
    const instant = field(path + '.time (integer frame or seconds)', () => time(at, fps));
    const last = previous.get(clock);
    if (last && instant.compare(last.instant) <= 0n) {
      throw new RangeError(
        path + '.time (' + span(at) + ') must increase after keys[' + last.index + '] (' +
        span(last.at) + ')' + (fps ? ' at ' + fps + ' fps' : ''),
      );
    }
    if (i && !instant.numerator) throw new RangeError(path + '.time must increase after the first key');
    previous.set(clock, { index: i, instant, at });
    return { unit, at, instant, value: field(path + '.value', () => check(value)) };
  });
}

function selector<T>(edit: KeyEdit<T>): Address {
  fields(edit, 'frame', 'at', 'value');
  if (('frame' in edit) === ('at' in edit)) throw new TypeError('Choose either frame or at');
  return edit.frame !== undefined ? frames(edit.frame) : edit.at!;
}

/** Messages use the label, which differs from the attribute for a shader's control. */
export function channel<T extends number | string>(
  name: string,
  fps: Ratio,
  parts: Part[],
  check: (value: T) => T,
  label = name,
) {
  const tracks: { handle: Track<T>; action: string | undefined }[] = [];
  function add(keys: Keys<T>, ease: 'hold' | 'linear', options: Options = {}, action?: Action) {
    fields(options, 'fill', 'repeat', 'overlap');
    const { fill = 'remove', repeat, overlap = false } = options;
    if (typeof overlap !== 'boolean') throw new TypeError('Expected a boolean overlap');
    if (fill !== 'remove' && fill !== 'freeze') throw new TypeError('Expected remove or freeze');
    if (repeat !== undefined) frames(repeat, 1);
    const saved = keysOf(label, keys, check, fps, 2);
    if (action && saved.at(-1)!.instant.compare(action.duration) > 0n) {
      throw new RangeError(
        `${label} keys[${saved.length - 1}] must fit action "${action.name}" within ${action.duration}s`,
      );
    }
    if (tracks.length && !overlap) {
      const hint = action ? 'Choose an unused target.' : 'Use overlap: true to add another.';
      throw new Error(label + ' already has a track. ' + hint);
    }

    // Bind the returned handle and the serializer to this contribution alone.
    const handle: Track<T> = {
      setKey(edit) {
        const at = selector(edit);
        const instant = time(at, fps);
        const key = saved.find((k) => k.instant.compare(instant) === 0n);
        if (!key || typeof key.at !== typeof at) {
          const hint = !key
            ? ''
            : typeof key.at === 'number'
            ? '. Use frame: ' + key.at
            : '. Use at: seconds(' + key.instant.numerator + ', ' + key.instant.denominator + ')';
          throw new Error('No ' + label + ' key at ' + span(at) + hint);
        }
        key.value = check(edit.value);
      },
    };
    parts.push(() =>
      tag(
        'animate',
        {
          attributeName: name,
          fill,
          repeatCount: repeat,
          action: action?.name,
        },
        saved.map(({ unit, at, value }, i) =>
          tag('key', {
            [unit]: typeof at === 'number' ? at : span(at),
            value,
            ease: i + 1 < saved.length ? ease : undefined,
          })
        ),
      )
    );
    tracks.push({ handle, action: action?.name });
    return handle;
  }
  const property: Channel<T> = {
    linear: (keys, options) => add(keys, 'linear', options),
    hold: (keys, options) => add(keys, 'hold', options),
    setKey(edit) {
      if (!tracks.length) throw new Error(label + ' has no track');
      if (tracks.length > 1) throw new Error(label + " has multiple tracks. Use the returned track's setKey.");
      const { handle, action } = tracks[0];
      if (action !== undefined) {
        throw new Error(
          `${label} belongs to action "${action}". Keep the returned track and use track.setKey.`,
        );
      }
      handle.setKey(edit);
    },
  };
  return { property, bind: (keys: Keys<T>, action: Action) => add(keys, 'linear', {}, action) };
}
