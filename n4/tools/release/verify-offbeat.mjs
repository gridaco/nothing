import assert from 'node:assert/strict';

// Sample interiors in the checked-in Offbeat project. Leave room for paper
// grain and differences in edge rasterization across the native platforms.
const colors = {
  ink: (r, g, b) => Math.max(r, g, b) < 90,
  paper: (r, g, b) => r > 205 && g > 195 && b > 165,
  red: (r, g, b) => r > 195 && g < 110 && b < 85,
};

function checkPixel({ frame, width, rgba }, x, y, color) {
  const offset = 4 * (y * width + x);
  const pixel = rgba.subarray(offset, offset + 4);
  assert(pixel[3] === 255 && colors[color](...pixel),
    `Offbeat frame ${frame} at (${x}, ${y}) expected ${color}, got RGBA ${pixel.join(', ')}`);
}

export async function verifyOffbeat(NativeSession, host, project) {
  const session = await NativeSession.open(host, project, AbortSignal.timeout(120_000), { renderPolicy: 'strict' });
  try {
    const seek = async frame => {
      const picture = await session.seek(frame);
      assert.deepEqual([picture.frame, picture.width, picture.height], [frame, 1920, 1080]);
      return picture;
    };

    // Refitting the strip reverses the first two samples. The third point
    // changes from paper to ink as the write-on advances.
    const opening = await seek(13);
    checkPixel(opening, 880, 980, 'ink');
    checkPixel(opening, 720, 460, 'paper');
    checkPixel(opening, 970, 470, 'paper');
    checkPixel(await seek(29), 970, 470, 'ink');

    checkPixel(await seek(123), 300, 565, 'red');
    const trail = await seek(174);
    checkPixel(trail, 1104, 184, 'ink');
    checkPixel(trail, 1000, 230, 'paper');
    checkPixel(trail, 1248, 448, 'red');
    console.log('Verified Offbeat progressive reveal, refitted wave and scatter at frames 13, 29, 123 and 174');
  } finally {
    await session.close();
    await session.closed;
  }
}
