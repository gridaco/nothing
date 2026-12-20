import assert from 'node:assert/strict';

// Sample interiors. Leave room for paper grain and differences in edge
// rasterization across the native platforms.
const colors = {
  ink: (r, g, b) => Math.max(r, g, b) < 90,
  paper: (r, g, b) => r > 205 && g > 195 && b > 165,
  red: (r, g, b) => r > 195 && g < 110 && b < 85,
  palm: (r, g, b) => r > 230 && g > 155 && g < 200 && b > 115 && b < 165,
};

function checkPixel(name, { frame, width, rgba }, x, y, color) {
  const offset = 4 * (y * width + x);
  const pixel = rgba.subarray(offset, offset + 4);
  assert(pixel[3] === 255 && colors[color](...pixel),
    `${name} frame ${frame} at (${x}, ${y}) expected ${color}, got RGBA ${pixel.join(', ')}`);
}

export const examples = [
  {
    name: 'offbeat',
    size: [1920, 1080],
    samples: [
      // Refitting the strip reverses the first two samples. The third
      // point changes from paper to ink as the write-on advances.
      [13, [[880, 980, 'ink'], [720, 460, 'paper'], [970, 470, 'paper']]],
      [29, [[970, 470, 'ink']]],
      [123, [[300, 565, 'red']]],
      [174, [[1104, 184, 'ink'], [1000, 230, 'paper'], [1248, 448, 'red']]],
    ],
  },
  {
    name: 'wren',
    size: [720, 1080],
    // Seek directly into the second play of the wave, then back six
    // frames to the curled hand. Delaying that play breaks the first probe.
    samples: [
      [210, [[575, 353, 'palm']]],
      [204, [[575, 353, 'paper']]],
    ],
  },
];

export async function verifyExample(NativeSession, host, project, { name, size, samples }) {
  const session = await NativeSession.open(host, project, AbortSignal.timeout(120_000), { renderPolicy: 'strict' });
  try {
    for (const [frame, probes] of samples) {
      const picture = await session.seek(frame);
      assert.deepEqual([picture.frame, picture.width, picture.height], [frame, ...size], name);
      for (const [x, y, color] of probes) checkPixel(name, picture, x, y, color);
    }
    console.log(`Verified ${name} at frames ${samples.map(([frame]) => frame).join(', ')}`);
  } finally {
    await session.close();
    await session.closed;
  }
}
