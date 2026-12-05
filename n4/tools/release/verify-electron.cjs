const { app, dialog } = require('electron');
const { join } = require('node:path');
const { setTimeout: sleep } = require('node:timers/promises');

const project = process.argv[2];
app.setPath('userData', join(process.cwd(), 'harness-profile'));
if (process.platform === 'win32') app.disableHardwareAcceleration();
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
dialog.showErrorBox = (title, detail) => fail(new Error(title + ': ' + detail));

function fail(error) {
  console.error(error);
  app.exit(1);
}

async function verify(win) {
  const run = expression => win.webContents.executeJavaScript(expression);
  async function waitFor(expression, description) {
    const deadline = Date.now() + 20_000;
    while (Date.now() < deadline) {
      if (await run(expression)) return;
      await sleep(40);
    }
    throw new Error('Timed out waiting for N4 Electron ' + description);
  }
  const preview = "document.querySelector('[data-role=preview]')";
  const play = "document.querySelector('[data-role=play]')";
  await waitFor(`${preview}?.dataset.frame === '0' && ${play} && !${play}.disabled`, 'first movie frame');
  await run(`${play}.click()`);
  await waitFor(`Number(${preview}.dataset.frame) >= 4`, 'movie playback');
  await waitFor(`${play}.dataset.playing !== 'true'`, 'movie to finish');
  console.log('N4 Electron harness opened and played a film with the relocated release worker.');
  win.close();
}

app.once('browser-window-created', (_, win) => {
  win.webContents.setBackgroundThrottling(false);
  win.webContents.once('did-finish-load', () => verify(win).catch(fail));
});

process.argv = [process.argv[0], process.argv[1], project];
require('../../hosts/electron/dist/main.cjs');
