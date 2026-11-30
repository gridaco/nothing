// Run after just host-build with pnpm exec electron hosts/electron/test/electron-project-init.cjs.
const { app, dialog } = require('electron');
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const [scenario, root] = process.argv.slice(2);

function fail(error) {
  console.error(error);
  app.exit(1);
}

function runScenarios() {
  const temp = realpathSync(mkdtempSync(join(tmpdir(), 'n4-project-init-')));
  try {
    for (const test of ['picker-create', 'direct-create', 'cancel', 'reopen']) {
      const child = spawnSync(process.execPath, [__filename, test, temp], { encoding: 'utf8', timeout: 30_000 });
      if (child.error) throw child.error;
      assert.equal(child.status, 0, `${test} failed\n${child.stdout}\n${child.stderr}`);
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
  console.log('Electron creates a starter from the picker or an empty path, preserves files on cancel, and reopens an existing film.');
  app.exit(0);
}

function runScenario() {
  const picker = scenario === 'picker-create';
  const cancel = scenario === 'cancel';
  const reopen = scenario === 'reopen';
  const film = join(root, reopen ? 'picker-create' : scenario === 'direct-create' ? 'direct create' : scenario);
  if (!reopen) mkdirSync(film);
  if (cancel) writeFileSync(join(film, '.DS_Store'), 'Finder metadata');
  const index = join(film, 'composition.n4');
  const priorIndex = reopen ? readFileSync(index) : undefined;
  const profile = join(root, `${scenario}-profile`);
  mkdirSync(profile);
  app.setPath('userData', profile);
  app.commandLine.appendSwitch('disable-renderer-backgrounding');
  app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');

  const calls = [];
  dialog.showOpenDialog = async options => {
    assert.equal(picker, true, 'An explicit path should skip the picker');
    assert.ok(options.properties.includes('openDirectory'));
    assert.ok(options.properties.includes('createDirectory'));
    calls.push('picker');
    return { canceled: false, filePaths: [film] };
  };
  dialog.showMessageBox = async options => {
    assert.equal(reopen, false, 'An existing project should skip the create confirmation');
    assert.equal(options.detail, film);
    assert.deepEqual(options.buttons, ['Create Project', 'Cancel']);
    calls.push('confirm');
    return { response: cancel ? options.cancelId : options.defaultId, checkboxChecked: false };
  };
  dialog.showErrorBox = (title, detail) => fail(new Error(`${title}\n${detail}`));

  if (cancel) app.once('will-quit', event => {
    try {
      assert.deepEqual(calls, ['confirm']);
      assert.deepEqual(readdirSync(film), ['.DS_Store']);
      assert.equal(readFileSync(join(film, '.DS_Store'), 'utf8'), 'Finder metadata');
    } catch (error) {
      event.preventDefault();
      fail(error);
    }
  });

  app.once('browser-window-created', (_, win) => {
    if (cancel) { fail(new Error('Cancelling initialization opened a viewer')); return; }
    win.webContents.setBackgroundThrottling(false);
    win.webContents.once('did-finish-load', () => verifyViewer(win).catch(fail));
  });

  async function verifyViewer(win) {
    const expectedFrame = reopen ? '7' : '0';
    let frame;
    let assistantVisible;
    for (let attempt = 0; attempt < 300; attempt++) {
      [frame, assistantVisible] = await win.webContents.executeJavaScript(`[document.querySelector('[data-role=preview]').dataset.frame,
        !document.querySelector('[data-role=assistant-toggle]').hidden]`);
      if (frame === expectedFrame && assistantVisible) break;
      await delay(40);
    }
    assert.equal(frame, expectedFrame);
    assert.equal(assistantVisible, true, 'The starter should open as an editable project with the Assistant');
    assert.deepEqual(calls, picker ? ['picker', 'confirm'] : reopen ? [] : ['confirm']);
    if (reopen) assert.deepEqual(readFileSync(index), priorIndex);
    else {
      for (const file of ['composition.n4', 'main.xml', 'AGENTS.md', 'llms.txt', 'alpha.txt', '.agents/skills/n4-film/SKILL.md']) {
        assert.ok(readFileSync(join(film, file)).length, `${file} should be initialized`);
      }
    }
    win.close();
  }

  const args = picker ? [] : [reopen ? index : film, '--frame=7'];
  process.argv = [process.argv[0], process.argv[1], ...args];
  require('../dist/main.cjs');
}

if (scenario) runScenario();
else app.whenReady().then(runScenarios).catch(fail);
