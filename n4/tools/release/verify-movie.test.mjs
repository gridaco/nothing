import assert from 'node:assert/strict';
import test from 'node:test';
import { verifyMovie } from './verify-movie.mjs';

function film() {
  const probe = {
    streams: [
      { codec_type: 'video', codec_name: 'h264', width: 160, height: 90, time_base: '1/12288', duration: '2' },
      { codec_type: 'audio', codec_name: 'aac', sample_rate: '48000', channels: 2, duration: '2' },
    ],
    format: { format_name: 'mov,mp4', duration: '2' },
    frames: [
      { media_type: 'audio', pts: 0 },
      ...Array.from({ length: 48 }, (_, i) => ({ media_type: 'video', pts: i * 512 })),
    ],
  };
  const pcm = Buffer.alloc(96000 * 4, Buffer.from([100, 0]));
  return { probe, pcm };
}

test('a one-tick shift at the cut fails even with unchanged frame count and duration', () => {
  const { probe, pcm } = film();
  verifyMovie(probe, pcm, 'clean');
  probe.frames[25].pts++;
  assert.throws(() => verifyMovie(probe, pcm, 'shifted'), /Frame 24 has PTS/);
});

test('delayed audio fails even with a full-length decoded signal', () => {
  const { probe, pcm } = film();
  probe.frames[0].pts = 1024;
  assert.throws(() => verifyMovie(probe, pcm, 'delayed'), /First audio timestamp/);
});

test('sparse stereo impulses cannot substitute for sustained audio', () => {
  const { probe, pcm } = film();
  for (const period of [48000, 4800]) {
    pcm.fill(0);
    for (let i = period / 2; i < 96000; i += period) pcm.fill(0x7f, 4 * i, 4 * (i + 1));
    assert.throws(() => verifyMovie(probe, pcm, 'sparse'), /Missing tone/);
  }
});

test('stereo audio tolerates one AAC packet of padding and catches truncation or a muted channel', () => {
  const { probe, pcm } = film();
  verifyMovie(probe, Buffer.concat([pcm, Buffer.alloc(1024 * 4)]), 'padded');
  assert.throws(() => verifyMovie(probe, pcm.subarray(0, -1025 * 4), 'short'), /stereo frames/);
  for (let i = 48000; i < 96000; i++) pcm.writeInt16LE(0, 4 * i + 2);
  assert.throws(() => verifyMovie(probe, pcm, 'muted'), /channel 1 at second 1/);
});
