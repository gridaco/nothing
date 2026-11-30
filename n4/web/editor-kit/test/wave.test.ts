import assert from 'node:assert/strict';
import test from 'node:test';
import { waveLevel, waveRange } from '../src/timeline/wave.ts';

test('a wave rises with loudness in decibels from silence to full scale', () => {
  assert.equal(waveLevel(0), 0);
  assert.equal(waveLevel(255), 1);
  assert.equal(waveLevel(300), 1);
  // Half the amplitude is 6 dB down: most of the height, not half of it.
  assert.ok(Math.abs(waveLevel(127.5) - (1 - 20 * Math.log10(2) / waveRange)) < 1e-9);
  // The quietest peak that can arrive still shows, just.
  assert.ok(waveLevel(1) >= 0 && waveLevel(1) < 0.01);
  assert.ok(waveLevel(8) > 0.3, 'a quiet sound is drawn tall enough to see');
  for (let peak = 1; peak < 255; peak++) assert.ok(waveLevel(peak + 1) > waveLevel(peak));
});
