import assert from 'node:assert/strict';

export const smokeFilm = { width: 160, height: 90, frames: 48, fps: 24 };

// Check decoded output independently of the exporter's frame and sample counts.
export function verifyMovie({ streams, format, frames }, pcm, file) {
  assert.equal(streams.length, 2, JSON.stringify(streams));
  const video = streams.find(stream => stream.codec_type === 'video');
  const audio = streams.find(stream => stream.codec_type === 'audio');
  const { width, height, fps } = smokeFilm;
  assert.deepEqual([video?.codec_name, video?.width, video?.height], ['h264', width, height], JSON.stringify(video));
  assert.deepEqual([audio?.codec_name, audio?.sample_rate, audio?.channels], ['aac', '48000', 2], JSON.stringify(audio));
  assert(format.format_name.split(',').includes('mp4'), JSON.stringify(format));
  const seconds = smokeFilm.frames / fps;
  for (const stream of [video, audio, format]) {
    // Allow one AAC packet for encoder padding and MP4 timescale rounding.
    assert(Math.abs(Number(stream.duration) - seconds) <= 1024 / 48000, JSON.stringify(stream));
  }

  const pictures = frames.filter(frame => frame.media_type === 'video');
  assert.equal(pictures.length, smokeFilm.frames, `Decoded frame count in ${file}`);
  const [num, den] = video.time_base.split('/').map(Number);
  assert(num > 0 && den > 0, `Invalid video time base in ${file}`);
  for (const [i, { pts }] of pictures.entries()) {
    assert.equal(pts * num * fps, i * den, `Frame ${i} has PTS ${pts} at ${video.time_base} in ${file}`);
  }

  assert.equal(frames.find(frame => frame.media_type === 'audio')?.pts, 0, `First audio timestamp in ${file}`);
  const samples = pcm.length / 4; // Two signed 16-bit samples per stereo frame.
  assert(Number.isInteger(samples) && Math.abs(samples - seconds * 48000) <= 1024,
    `Decoded ${samples} stereo frames in ${file}`);
  // The tone spans the cut. Require signal in at least half of each 100 ms
  // window, excluding one AAC packet at each end of the film.
  const end = seconds * 48000 - 1024;
  for (let start = 0; start < end; start += 4800) {
    const first = Math.max(start, 1024);
    const last = Math.min(start + 4800, end);
    for (let channel = 0; channel < 2; channel++) {
      let active = 0;
      for (let i = first; i < last; i++) {
        if (Math.abs(pcm.readInt16LE(4 * i + 2 * channel)) > 16) active++;
      }
      assert(active >= (last - first) / 2, `Missing tone in channel ${channel} at second ${start / 48000} in ${file}`);
    }
  }
}
