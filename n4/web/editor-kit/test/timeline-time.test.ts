import assert from 'node:assert/strict';
import test from 'node:test';
import { formatElapsedTime, formatTimelineTime, parseTimelineTime, timelineTicks } from '../src/timeline/index.ts';
import { rulerMarks } from '../src/timeline/time.ts';

test('elapsed time uses rational FPS and carries minutes and hours', () => {
  assert.equal(formatElapsedTime(397, [30, 1]), '0:13.233');
  assert.equal(formatElapsedTime(1451, [24000, 1001]), '1:00.519');
  assert.equal(formatElapsedTime(108_090, [30, 1]), '1:00:03.000');
});

test('the frame timer round-trips nonnegative safe integer positions', () => {
  const fps = [24000, 1001] as const;
  assert.equal(formatTimelineTime(1451, fps, 'frames'), '1451');
  assert.equal(parseTimelineTime(' 001451 ', fps, 'frames'), 1451);
  assert.equal(parseTimelineTime('0', fps, 'frames'), 0);
  assert.equal(parseTimelineTime('9007199254740991', fps, 'frames'), Number.MAX_SAFE_INTEGER);
  for (const input of ['', '-1', '3.5', '1f', '1e3', '9007199254740992'])
    assert.equal(parseTimelineTime(input, fps, 'frames'), undefined, input);
});

test('the milliseconds timer accepts elapsed clocks and milliseconds on a rational FPS', () => {
  const fps = [24000, 1001] as const;
  assert.equal(formatTimelineTime(1451, fps, 'milliseconds'), '1:00.519');
  assert.equal(parseTimelineTime('1:00.519', fps, 'milliseconds'), 1451);
  for (const input of ['0:01.500', '0:01:500', '0:01:500 ms', '1500', ' 1500 MS '])
    assert.equal(parseTimelineTime(input, fps, 'milliseconds'), 36, input);
  assert.equal(parseTimelineTime('0:01.001', fps, 'milliseconds'), 24);
  assert.equal(parseTimelineTime('0:01:59', [24, 1], 'milliseconds'), 2856);
  assert.equal(parseTimelineTime('1:00:03.000', [30, 1], 'milliseconds'), 108090);
  assert.equal(parseTimelineTime('125 ms', [20, 1], 'milliseconds'), 3);
  for (const input of ['', '-1 ms', '0:60.1', '0:01.0001', '1.5 ms', '1e3 ms', '1000000000000000000000 ms'])
    assert.equal(parseTimelineTime(input, fps, 'milliseconds'), undefined, input);
  assert.equal(parseTimelineTime('1000', [24, 0], 'milliseconds'), undefined);
});

test('the ruler ticks in local elapsed seconds even on a fractional frame clock', () => {
  const ticks = timelineTicks([100, 172], 100, [24000, 1001], 320);
  assert.deepEqual(ticks.map(tick => tick.label), ['0:00', '0:01', '0:02', '0:03']);
  assert.equal(ticks[0]!.frame, 100);
  assert.equal(ticks[1]!.frame, 100 + 24000 / 1001);
  assert.equal(ticks[3]!.frame < 172, true);

  assert.deepEqual(timelineTicks([224, 284], 200, [30, 1], 240), [
    { frame: 230, label: '0:01' },
    { frame: 260, label: '0:02' },
  ]);
});

test('deep zoom labels individual frame boundaries as elapsed time', () => {
  assert.deepEqual(timelineTicks([100.25, 103.75], 100, [24000, 1001], 600), [
    { frame: 101, label: '0:00.042' },
    { frame: 102, label: '0:00.083' },
    { frame: 103, label: '0:00.125' },
  ]);
});

test('ruler overscan preserves tick spacing and starts at the scope origin', () => {
  assert.deepEqual(rulerMarks([124.25, 172.25], 100, [24, 1], 192, 32).ticks, [
    { frame: 124, label: '0:01' },
    { frame: 148, label: '0:02' },
    { frame: 172, label: '0:03' },
  ]);
  assert.deepEqual(rulerMarks([100, 103.5], 100, [24, 1], 294, 120).ticks,
    timelineTicks([100, 103.5], 100, [24, 1], 294));
  assert.deepEqual(rulerMarks([101.25, 104.75], 100, [24, 1], 294, 32).ticks, [
    { frame: 101, label: '0:00.042' },
    { frame: 102, label: '0:00.083' },
    { frame: 103, label: '0:00.125' },
    { frame: 104, label: '0:00.167' },
  ]);
});

test('subticks fill partial ruler intervals and disappear at frame-level zoom', () => {
  assert.deepEqual(rulerMarks([106, 147], 100, [24, 1], 192, 0), {
    ticks: [{ frame: 124, label: '0:01' }],
    subticks: [106, 112, 118, 130, 136, 142],
  });
  assert.deepEqual(rulerMarks([106, 109], 100, [24, 1], 360, 0).subticks, []);
});

test('the frame ruler uses whole, scope-relative ticks on a fractional clock', () => {
  const fps = [24000, 1001] as const;
  assert.deepEqual(rulerMarks([110.25, 131.75], 100, fps, 192, 24, 'frames'), {
    ticks: [{ frame: 110, label: '10' }, { frame: 120, label: '20' }, { frame: 130, label: '30' }],
    subticks: [112, 114, 116, 118, 122, 124, 126, 128],
  });
  assert.deepEqual(timelineTicks([110.25, 131.75], 100, fps, 192, 'frames'), [
    { frame: 120, label: '20' }, { frame: 130, label: '30' },
  ]);
  assert.deepEqual(rulerMarks([100, 109], 100, fps, 475, 0, 'frames'), {
    ticks: [0, 2, 4, 6, 8].map(offset => ({ frame: 100 + offset, label: String(offset) })),
    subticks: [101, 103, 105, 107],
  });
  assert.deepEqual(rulerMarks([100.25, 103.75], 100, fps, 360, 0, 'frames'), {
    ticks: [{ frame: 101, label: '1' }, { frame: 102, label: '2' }, { frame: 103, label: '3' }],
    subticks: [],
  });
});
