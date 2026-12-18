import { type Address, difference, frames, type Ratio, Seconds, seconds, span, time } from './time.js';
import { fields } from './xml.js';

export type Timing<P, S> = {
  /** Keep the source samples between these parent edges. The end is exclusive. */
  crop(options: { start: P; end?: P } | { start?: P; end: P }): void;
  /** Place the existing selection at an absolute parent address. */
  move(options: { start: P }): void;
  /**
   * Set the absolute source in-point without moving or resizing the cut.
   * Pass seconds(...) for a linked sequence or an integer source frame for
   * a shot placement. The selection must fit the shot. A rejected edit keeps
   * the prior selection intact.
   */
  slip(options: { sourceStart: S }): void;
  /**
   * Replace the whole selection, including when extending it.
   * A link accepts parent frames or seconds(...) for start and positive
   * duration, and requires seconds(...) for sourceStart. A shot placement
   * takes integer frames for all three. If sourceStart + duration exceeds
   * the shot length, RangeError leaves the old cut intact. Retry on this handle.
   */
  replaceWindow(options: { start: P; duration: P; sourceStart: S }): void;
  /**
   * Map a parent frame or seconds(...) to exact source seconds.
   * The start maps to sourceStart. A time outside the cut, including
   * the exclusive end, throws RangeError.
   */
  sourceTime(at: Address): Seconds;
};

// A cropped frame span and a checked shot's new head both fit their
// original frame limits. Convert only an exact whole number of frames.
function derived(value: Ratio, original: Address, fps: Ratio): Address {
  if (typeof original === 'number') {
    const count = value.scaled(fps.numerator, fps.denominator);
    if (count.denominator === 1n) return Number(count.numerator);
  }
  return seconds(value.numerator, value.denominator);
}

// Only a checked shot declares a source length and requires frame edits.
export function timing(
  fps: Ratio, start: Address, duration: Address, sourceStart: Address, capacity?: number,
) {
  const owner = capacity === undefined ? 'Sequence' : 'Placement';
  function editFields(args: IArguments, edit: string, ...allowed: string[]) {
    if (args.length !== 1) throw new TypeError(`${owner}.${edit} requires one options object`);
    fields(args[0], ...allowed);
  }
  function frame(value: Address, field: string, allowSeconds = false) {
    if (typeof value !== 'number' || !Number.isInteger(value)) {
      const units = allowSeconds ? 'integer frames or seconds(...)' : 'integer frames';
      throw new TypeError(`${owner} ${field} requires ${units}`);
    }
    return frames(value, 0, `${owner} ${field}`);
  }
  function instant(value: Address, field: string, allowSeconds = capacity === undefined) {
    if (value instanceof Seconds && allowSeconds) return value.value;
    return time(frame(value, field, allowSeconds), fps);
  }
  function checked(start: Address, duration: Address, sourceStart: Address) {
    if (capacity !== undefined) {
      const width = frame(duration, 'duration');
      frames(frame(start, 'start') + width, 0, 'Placement end');
      if (frame(sourceStart, 'sourceStart') + width > capacity) {
        throw new RangeError(`Placement sourceStart + duration exceeds shot length of ${capacity} frames`);
      }
    } else if (!(sourceStart instanceof Seconds)) {
      throw new TypeError('Sequence sourceStart requires seconds(...)');
    }
    const begin = instant(start, 'start');
    const width = instant(duration, 'duration');
    if (!width.numerator) throw new RangeError(owner + ' duration must be positive');
    const head = time(sourceStart, fps);
    const attrs = { begin: span(start), dur: span(duration), 'source-start': head + 's' };
    return { start, duration, sourceStart, begin, end: begin.plus(width), head, attrs };
  }

  let current = checked(start, duration, sourceStart);
  function mapped(at: Ratio) {
    return current.head.plus(difference(at, current.begin));
  }
  const handle: Timing<Address, Address> = {
    sourceTime(at) {
      const t = instant(at, 'at', true);
      if (t.compare(current.begin) < 0n || t.compare(current.end) >= 0n) {
        throw new RangeError(`${owner} time ${t}s outside [${current.begin}s, ${current.end}s)`);
      }
      const result = mapped(t);
      return seconds(result.numerator, result.denominator);
    },
    crop(options) {
      editFields(arguments, 'crop', 'start', 'end');
      const { start, end } = options;
      if (start === undefined && end === undefined) {
        throw new TypeError(owner + ' crop requires start or end');
      }
      const left = start === undefined ? current.begin : instant(start, 'start');
      const right = end === undefined ? current.end : instant(end, 'end');
      if (left.compare(current.begin) < 0n || right.compare(current.end) > 0n || left.compare(right) >= 0n) {
        throw new RangeError(
          `${owner} crop [${left}s, ${right}s) must be nonempty and inside [${current.begin}s, ${current.end}s). ` +
          'Use replaceWindow to extend it.',
        );
      }
      if (!left.compare(current.begin) && !right.compare(current.end)) return;
      current = checked(
        start === undefined || left.compare(current.begin) === 0n ? current.start : start,
        derived(difference(right, left), current.duration, fps),
        derived(mapped(left), current.sourceStart, fps),
      );
    },
    move(options) {
      editFields(arguments, 'move', 'start');
      current = checked(options.start, current.duration, current.sourceStart);
    },
    slip(options) {
      editFields(arguments, 'slip', 'sourceStart');
      current = checked(current.start, current.duration, options.sourceStart);
    },
    replaceWindow(options) {
      editFields(arguments, 'replaceWindow', 'start', 'duration', 'sourceStart');
      current = checked(options.start, options.duration, options.sourceStart);
    },
  };
  return { handle, attrs: () => current.attrs };
}
