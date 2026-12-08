type FrameRate = readonly [numerator: number, denominator: number];
export type TimelineTimeUnit = 'milliseconds' | 'frames';

function formatMilliseconds(milliseconds: number, precision: number) {
  const seconds = Math.floor(milliseconds / 1000);
  const minutes = Math.floor(seconds / 60);
  const hours = Math.floor(minutes / 60);
  const second = String(seconds % 60).padStart(2, '0');
  const clock = hours > 0 ? hours + ':' + String(minutes % 60).padStart(2, '0') : String(minutes);
  const fraction = String(milliseconds % 1000).padStart(3, '0').slice(0, precision);
  return clock + ':' + second + (fraction ? '.' + fraction : '');
}

/** Elapsed playback time of an integer project frame on the project's rational clock. */
export function formatElapsedTime(frame: number, fps: FrameRate) {
  return formatMilliseconds(Math.round(frame * fps[1] * 1000 / fps[0]), 3);
}

/** Format a scope-relative frame for an editable timeline position. */
export function formatTimelineTime(frame: number, fps: FrameRate, unit: TimelineTimeUnit) {
  return unit === 'frames' ? String(frame) : formatElapsedTime(frame, fps);
}

function parseMilliseconds(input: string): bigint | undefined {
  const milliseconds = /^(\d+)(?:\s*ms)?$/i.exec(input);
  if (milliseconds) return BigInt(milliseconds[1]!);
  // The older minutes:seconds:milliseconds spelling has exactly three trailing digits.
  const clock = input.replace(/^(\d+:[0-5]?\d):(\d{3})(?:\s*ms)?$/i, '$1.$2');
  if (!/^\d+(?::[0-5]?\d){1,2}(?:\.\d{1,3})?$/.test(clock)) return;
  const [whole, fraction = ''] = clock.split('.');
  const seconds = whole!.split(':').reduce((total, part) => total * 60n + BigInt(part), 0n);
  return seconds * 1000n + BigInt(fraction.padEnd(3, '0'));
}

/** Parse a nonnegative position to a safe integer frame, rounding time input to the nearest frame. */
export function parseTimelineTime(text: string, [rate, scale]: FrameRate, unit: TimelineTimeUnit): number | undefined {
  const input = text.trim();
  if (unit === 'frames') {
    if (!/^\d+$/.test(input)) return;
    const frame = Number(input);
    return Number.isSafeInteger(frame) ? frame : undefined;
  }
  const milliseconds = parseMilliseconds(input);
  if (milliseconds === undefined || !Number.isSafeInteger(rate) || rate <= 0 ||
      !Number.isSafeInteger(scale) || scale <= 0) return;
  const denominator = BigInt(scale) * 1000n;
  const frame = Number((milliseconds * BigInt(rate) + denominator / 2n) / denominator);
  return Number.isSafeInteger(frame) ? frame : undefined;
}

const intervals = [
  5, 10, 20, 50, 100, 200, 500, 1000, 2000, 5000, 10_000, 15_000, 30_000, 60_000,
  120_000, 300_000, 600_000, 900_000, 1_800_000, 3_600_000,
];

export const rulerFrameSpacing = 84;

/** Labels are scope-relative. Elapsed time ticks can fall between frame boundaries. */
export function timelineTicks(
  visible: readonly [number, number],
  origin: number,
  fps: FrameRate,
  width: number,
  unit: TimelineTimeUnit = 'milliseconds',
) {
  return rulerMarks(visible, origin, fps, width, 0, unit).ticks;
}

/** Labeled ticks include the left label overhang. Subticks cover the visible ruler. */
export function rulerMarks(
  [start, end]: readonly [number, number],
  origin: number,
  fps: FrameRate,
  width: number,
  leadingPixels: number,
  unit: TimelineTimeUnit = 'milliseconds',
) {
  const ticks: { frame: number; label: string }[] = [];
  const subticks: number[] = [];
  if (width <= 0 || end <= start) return { ticks, subticks };
  const span = end - start;
  const desiredFrameSpacing = rulerFrameSpacing * span / width;
  const firstFrame = leadingPixels > 0 ? Math.max(origin, start - leadingPixels * span / width) : start;
  if (unit === 'frames') return frameMarks(firstFrame, start, end, origin, desiredFrameSpacing);
  if (desiredFrameSpacing <= 1) {
    for (let frame = Math.ceil(firstFrame); frame < end; frame++) {
      ticks.push({ frame, label: formatElapsedTime(frame - origin, fps) });
    }
    return { ticks, subticks };
  }
  const millisecondsPerFrame = fps[1] * 1000 / fps[0];
  const desiredTimeSpacing = desiredFrameSpacing * millisecondsPerFrame;
  const hour = 3_600_000;
  const step = intervals.find(ms => ms >= desiredTimeSpacing)
    ?? Math.ceil(desiredTimeSpacing / hour) * hour;
  const precision = step % 1000 === 0 ? 0 : step % 100 === 0 ? 1 : step % 10 === 0 ? 2 : 3;
  const first = Math.ceil((firstFrame - origin) * millisecondsPerFrame / step) * step;
  for (let ms = first; ms < (end - origin) * millisecondsPerFrame; ms += step) {
    ticks.push({ frame: origin + ms / millisecondsPerFrame, label: formatMilliseconds(ms, precision) });
  }
  // Subdivide the time grid as far as the project's frame clock can resolve.
  const subdivisions = step >= 4 * millisecondsPerFrame ? 4 : step >= 2 * millisecondsPerFrame ? 2 : 1;
  if (subdivisions > 1) {
    const interval = step / subdivisions;
    const firstIndex = Math.ceil(Math.max(0, start - origin) * millisecondsPerFrame / interval);
    const endIndex = (end - origin) * millisecondsPerFrame / interval;
    for (let index = firstIndex; index < endIndex; index++) {
      if (index % subdivisions !== 0) subticks.push(origin + index * interval / millisecondsPerFrame);
    }
  }
  return { ticks, subticks };
}

function frameMarks(first: number, start: number, end: number, origin: number, spacing: number) {
  const decade = 10 ** Math.floor(Math.log10(Math.max(1, spacing)));
  const multiplier = [1, 2, 5, 10].find(value => value * decade >= spacing) ?? 10;
  const step = multiplier * decade;
  const ticks: { frame: number; label: string }[] = [];
  for (let offset = Math.max(0, Math.ceil((first - origin) / step) * step); offset < end - origin; offset += step) {
    ticks.push({ frame: origin + offset, label: String(offset) });
  }
  const subticks: number[] = [];
  // Divide only into whole frames, even when the major step is just two or five frames.
  const interval = step % 4 === 0 ? step / 4 : step % 5 === 0 ? step / 5 : 1;
  if (interval < step) {
    for (let offset = Math.max(0, Math.ceil((start - origin) / interval) * interval); offset < end - origin; offset += interval) {
      if (offset % step !== 0) subticks.push(origin + offset);
    }
  }
  return { ticks, subticks };
}
