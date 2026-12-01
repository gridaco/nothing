// Run from the repository root with pnpm exec electron hosts/electron/test/electron-theme.cjs.
// The window follows the system between light and dark with no setting of its own. The test
// switches Electron's appearance as the system would, and the panes, the picture's surround, the
// timeline's canvas and the window behind the page each take the scheme's colours. N4_THEME_SHOTS=<folder> also saves
// a picture of the window in each scheme.
const { app, nativeTheme } = require('electron');
const assert = require('node:assert/strict');
const { cpSync, mkdtempSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const temp = mkdtempSync(join(tmpdir(), 'n4-theme-'));
const film = join(temp, 'film');
cpSync(resolve(__dirname, '../../../examples/signal-atlas'), film, { recursive: true });
process.argv = [process.argv[0], process.argv[1], film, '--frame=42'];
app.setPath('userData', join(temp, 'profile'));
// Another window in front must not pause the animation frames this test waits on.
for (const flag of ['disable-backgrounding-occluded-windows', 'disable-renderer-backgrounding']) app.commandLine.appendSwitch(flag);
app.once('quit', () => rmSync(temp, { recursive: true, force: true }));

// The panes and the empty timeline lane share one background in each scheme, and the picture
// sits in a slightly deeper one, as viewer.css sets them.
const schemes = {
  dark: { pane: [0x12, 0x12, 0x12], picture: [0x0a, 0x0a, 0x0a] },
  light: { pane: [0xfb, 0xfb, 0xfb], picture: [0xef, 0xef, 0xef] },
};
const hex = rgb => '#' + rgb.map(v => v.toString(16).padStart(2, '0')).join('').toUpperCase();

async function run(win) {
  const wc = win.webContents;
  wc.setBackgroundThrottling(false);
  app.focus({ steal: true }); win.show(); win.focus();
  const js = code => wc.executeJavaScript(code);
  const role = name => `document.querySelector('[data-role=${name}]')`;
  async function waitFor(code, message) {
    for (let i = 0; i < 300; i++) { if (await js(code)) return; await delay(40); }
    throw Error(typeof message === 'function' ? await message() : message);
  }
  await waitFor(role('preview') + '?.dataset.frame !== undefined', 'no picture');
  await waitFor(role('timeline') + ".dataset.thumbnailsReady === 'true'", 'no filmstrips');

  // The V2 lane between its two clips, at frame 90 of the 192 the plot is fitted to.
  const lane = `(() => {
    const canvas = ${role('timeline')};
    const scale = canvas.width / canvas.getBoundingClientRect().width;
    const x = Math.round(canvas.width * 90.5 / 192), y = Math.round((26 + 28) * scale);
    return [...canvas.getContext('2d').getImageData(x, y, 1, 1).data.slice(0, 3)];
  })()`;
  const pane = `getComputedStyle(${role('properties-pane')}).backgroundColor`;

  // Both ways round, so a switch is seen whichever scheme the system started in.
  for (const scheme of ['light', 'dark', 'light']) {
    nativeTheme.themeSource = scheme;
    const want = schemes[scheme];
    await waitFor(`matchMedia('(prefers-color-scheme: ${scheme})').matches`, `the page did not take the ${scheme} scheme`);
    assert.equal(await js(pane), `rgb(${want.pane.join(', ')})`, `the inspector is not in the ${scheme} pane colour`);
    await waitFor(`(${lane}).join() === '${want.pane.join()}'`,
      async () => `the timeline canvas did not repaint in the ${scheme} scheme: ${await js(lane)}`);
    assert.equal(win.getBackgroundColor(), hex(want.pane), `the window behind the page is not ${scheme}`);
    // The picture's surround is the host's to colour. The engine draws only the picture.
    assert.equal(await js(`getComputedStyle(${role('preview-pane')}).backgroundColor`), `rgb(${want.picture.join(', ')})`,
      `the picture's surround is not in the ${scheme} scheme`);
    if (process.env.N4_THEME_SHOTS) {
      await delay(200);
      writeFileSync(join(process.env.N4_THEME_SHOTS, `theme-${scheme}.png`), (await wc.capturePage()).toPNG());
    }
  }
  nativeTheme.themeSource = 'system';

  console.log('The panes, the picture surround, the timeline canvas and the window follow the system between light and dark.');
  app.exit(0);
}
app.once('browser-window-created', (_, win) => win.webContents.once('did-finish-load', () => run(win).catch(e => { console.error(e); app.exit(1); })));
require('../dist/main.cjs');
