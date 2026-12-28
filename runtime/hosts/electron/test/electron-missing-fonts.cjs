// Run after just host-build with pnpm exec electron hosts/electron/test/electron-missing-fonts.cjs.
const { app } = require('electron');
const assert = require('node:assert/strict');
const { copyFileSync, mkdtempSync, renameSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join, resolve } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const project = mkdtempSync(join(tmpdir(), 'nothing-missing-fonts-'));
const manifest = join(project, 'ncf-fonts.json');
const artwork = join(project, 'title.nothing');
const missing = 'Nothing Harness Missing Face';
const replacement = 'Nothing Harness Other Missing Face';
const pinned = 'Nothing Grid Sans';

function replaceFile(path, contents) {
  const pending = path + '.tmp';
  writeFileSync(pending, contents);
  renameSync(pending, path);
}

function binding(family) {
  return JSON.stringify([{ family, weight: 400, path: 'grid.ttf' }]);
}

copyFileSync(resolve(__dirname, '../../../fixtures/fonts/NothingGridSans.ttf'), join(project, 'grid.ttf'));
replaceFile(manifest, binding(pinned));
const scene = `<scene width="320" height="180">
  <shape>
    <text x="20" y="60" font-family="${missing}" font-size="30">TITLE</text>
    <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
  </shape>
</scene>
`;
writeFileSync(join(project, 'composition.timeline'), 'composition fps 24/1 size 320x180\n[0,24) V1 title.nothing\n');
replaceFile(artwork, scene);

process.argv.splice(2, process.argv.length, project);
app.setPath('userData', join(project, 'profile'));
app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');
app.commandLine.appendSwitch('disable-renderer-backgrounding');
app.once('quit', () => rmSync(project, { recursive: true, force: true }));

async function waitFor(check, description) {
  const deadline = Date.now() + 12000;
  while (Date.now() < deadline) {
    const result = await check();
    if (result) return result;
    await delay(30);
  }
  throw new Error(`Timed out waiting for ${description}`);
}

async function verify(win) {
  const contents = win.webContents;
  contents.setBackgroundThrottling(false);
  const js = source => contents.executeJavaScript(source);
  const preview = "document.querySelector('[data-role=preview]')";
  const timeline = "document.querySelector('[data-role=timeline]')";
  const warning = "document.querySelector('[data-role=missing-fonts]')";
  const details = "document.querySelector('dialog[data-role=missing-font-details]')";
  const visible = `${warning}?.getClientRects().length > 0`;
  const initialRevision = await waitFor(() => js(`${preview}?.dataset.frame === '0' && ${preview}.dataset.revision`),
    'the initial composition picture');
  await waitFor(() => js(`${visible} && ${warning}.textContent.trim() === '1 missing font'`),
    'a visible missing-font warning on open');
  await waitFor(() => js(`document.querySelector('.nothing-media-picture')?.width > 1`),
    'the initial media poster');

  await js(`${warning}.click()`);
  await waitFor(() => js(`${details}?.open`), 'the font details dialog');
  const initialDetails = await js(`${details}.textContent`);
  assert.ok(initialDetails.includes(missing), 'Details should name the authored family');
  assert.match(initialDetails, /title\.nothing:3:5/);
  assert.ok(initialDetails.includes(`Substitute: ${pinned}`), 'Details should name the pinned substitute');

  replaceFile(artwork, scene.replace(missing, replacement));
  const revision = await waitFor(() => js(`Number(${preview}.dataset.revision) > ${Number(initialRevision)}
    && ${preview}.dataset.revision`), 'the accepted revision after changing the authored family');
  await waitFor(() => js(`${details}?.open && ${details}.textContent.includes(${JSON.stringify(replacement)})`),
    'the new missing family in the open dialog');
  const acceptedDetails = await js(`${details}.textContent`);
  assert.ok(!acceptedDetails.includes(missing), 'The new report should replace the old family');
  await waitFor(() => js(`${timeline}?.dataset.thumbnailsReady === 'true'`), 'the updated filmstrip');

  replaceFile(manifest, 'invalid JSON');
  await waitFor(() => js(`document.querySelector('#viewer-notifications')?.textContent
    .includes('Showing the last valid revision')`), 'the rejected-reload diagnostic');
  assert.equal(await js(`${preview}.dataset.revision`), revision);
  assert.equal(await js(visible), true);
  assert.equal(await js(`${details}.open`), true);
  assert.equal(await js(`${details}.textContent`), acceptedDetails);

  replaceFile(manifest, binding(replacement));
  await waitFor(() => js(`Number(${preview}.dataset.revision) > ${Number(revision)}`),
    'the accepted revision after repairing the manifest');
  await waitFor(() => js(`!(${visible}) && !${details}?.open`),
    'the warning and dialog to clear after the font is resolved');
  // The dialog clears its list in the asynchronous close event.
  await waitFor(() => js(`!${details}.textContent.includes(${JSON.stringify(replacement)})`),
    'the closed dialog to drop the resolved family');
  await waitFor(() => js(`${timeline}?.dataset.thumbnailsReady === 'true'`),
    'the accepted revision filmstrip');
}

app.once('browser-window-created', (_, win) => {
  win.webContents.once('did-finish-load', () => {
    verify(win).then(() => {
      console.log('Electron verified missing fonts on open and across rejected and accepted manifest reloads.');
      win.close();
    }).catch(error => { console.error(error); app.exit(1); });
  });
});
require('../dist/main.cjs');
