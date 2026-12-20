// Run after just host-build with pnpm exec electron hosts/electron/test/electron-project-init.cjs.
const { app, dialog, Menu } = require('electron');
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, writeFileSync } = require('node:fs');
const { tmpdir } = require('node:os');
const { basename, join } = require('node:path');
const { setTimeout: delay } = require('node:timers/promises');

const [scenario, root] = process.argv.slice(2);
const renamed = 'First "Cut" #2';

function fail(error) {
  console.error(error);
  app.exit(1);
}

function runScenarios() {
  const temp = realpathSync(mkdtempSync(join(tmpdir(), 'nothing-project-init-')));
  try {
    for (const test of ['home-create', 'direct-create', 'home-open', 'home-recent', 'cancel', 'reopen', 'direct-scene']) {
      const child = spawnSync(process.execPath, [__filename, test, temp], { encoding: 'utf8', timeout: 30_000 });
      if (child.error) throw child.error;
      assert.equal(child.status, 0, `${test} failed\n${child.stdout}\n${child.stderr}`);
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
  console.log('Electron opens and creates indexed and standalone projects and remembers recent projects.');
  app.exit(0);
}

function runScenario() {
  const home = scenario.startsWith('home-');
  const cancel = scenario === 'cancel';
  const reopen = scenario === 'reopen';
  const standalone = scenario === 'direct-scene';
  const createsFilm = scenario === 'home-create' || scenario === 'direct-create';
  const firstFilm = join(root, 'home-create');
  const secondFilm = join(root, 'direct create');
  const film = standalone ? join(root, 'standalone.nothing')
    : cancel ? join(root, 'cancel')
    : scenario === 'home-open' || scenario === 'direct-create' ? secondFilm
      : firstFilm;
  if (createsFilm || cancel) mkdirSync(film);
  const existingIgnoreFiles = scenario === 'direct-create'
    ? { '.ignore': '/search-only/\n', '.gitignore': '/git-only/\n' }
    : {};
  for (const [name, content] of Object.entries(existingIgnoreFiles)) writeFileSync(join(film, name), content);
  if (cancel) writeFileSync(join(film, '.DS_Store'), 'Finder metadata');
  if (standalone) writeFileSync(film, '<scene width="64" height="36" background="#112233FF"/>\n');
  const index = standalone ? film : join(film, 'composition.timeline');
  const priorIndex = createsFilm || cancel ? undefined : readFileSync(index);
  const profile = join(root, home ? 'home-profile' : `${scenario}-profile`);
  mkdirSync(profile, { recursive: true });
  app.setPath('userData', profile);
  app.commandLine.appendSwitch('disable-renderer-backgrounding');
  app.commandLine.appendSwitch('disable-backgrounding-occluded-windows');

  const calls = [];
  let action;
  let pickedFolder = film;
  let homeWindow;
  let openingInvalid = false;
  let verified = false;
  dialog.showOpenDialog = async (...args) => {
    const options = args.at(-1);
    assert.ok(home && action, 'A home action should be required to open the picker');
    assert.equal(args[0], homeWindow, 'The picker should belong to the home window');
    assert.ok(options.properties.includes('openDirectory'));
    if (action === 'create') assert.ok(options.properties.includes('createDirectory'));
    calls.push(action);
    if (scenario === 'home-create' && action === 'open') return { canceled: true, filePaths: [] };
    return { canceled: false, filePaths: [pickedFolder] };
  };
  dialog.showMessageBox = async (...args) => {
    const options = args.at(-1);
    assert.ok(cancel || scenario === 'direct-create', 'Only an explicit path to a new film folder should need confirmation');
    assert.equal(options.detail, film);
    assert.deepEqual(options.buttons, ['Create Project', 'Cancel']);
    calls.push('confirm');
    return { response: cancel ? options.cancelId : options.defaultId, checkboxChecked: false };
  };
  dialog.showErrorBox = (title, detail) => fail(new Error(`${title}\n${detail}`));

  app.once('will-quit', event => {
    try {
      if (cancel) {
        assert.deepEqual(calls, ['confirm']);
        assert.deepEqual(readdirSync(film), ['.DS_Store']);
        assert.equal(readFileSync(join(film, '.DS_Store'), 'utf8'), 'Finder metadata');
      } else {
        assert.ok(verified, 'The application closed before displaying the project');
      }
    } catch (error) {
      event.preventDefault();
      fail(error);
    }
  });

  app.on('browser-window-created', (_, win) => {
    if (cancel) { fail(new Error('Cancelling initialization opened a viewer')); return; }
    win.webContents.setBackgroundThrottling(false);
    win.webContents.once('did-finish-load', () => {
      const url = new URL(win.webContents.getURL());
      if (url.pathname.endsWith('/home.html')) verifyHome(win).catch(fail);
      else if (!openingInvalid) verifyViewer(win).catch(fail);
    });
  });

  async function waitFor(predicate, description) {
    for (let attempt = 0; attempt < 300; attempt++) {
      const result = await predicate();
      if (result) return result;
      await delay(40);
    }
    throw new Error(`Timed out waiting for ${description}`);
  }

  async function verifyHome(win) {
    assert.ok(home, 'An explicit project path should skip the home window');
    homeWindow = win;
    const run = source => win.webContents.executeJavaScript(source);
    const open = "document.querySelector('[data-role=home-open]')";
    const create = "document.querySelector('[data-role=home-create]')";
    const entries = "Array.from(document.querySelectorAll('[data-role=home-recent-project]'))";
    await waitFor(() => run(`${open} && ${create} && !!document.querySelector('[data-role=home-recent]')`), 'home controls');
    assert.deepEqual(calls, [], 'The home window should start without a folder picker');
    if (scenario === 'home-create') {
      assert.equal(await run(`${entries}.length`), 0, 'A fresh profile should have no recent projects');
      action = 'open';
      await run(`${open}.click()`);
      await waitFor(() => calls.length, 'the open-project picker');
      await waitFor(() => run(`!${open}.disabled && !${create}.disabled`), 'the home screen to become available after cancel');
      assert.equal(win.isDestroyed(), false, 'Cancelling a picker should leave the home window available');
      assert.deepEqual(readdirSync(film), [], 'Cancelling a picker should create nothing');
      action = 'create';
      await run(`${create}.click()`);
    } else if (scenario === 'home-open') {
      await waitFor(() => run(`${entries}.some(button => button.dataset.path === ${JSON.stringify(firstFilm)})`), 'the previously created film');
      action = 'open';
      pickedFolder = join(root, 'invalid film');
      mkdirSync(pickedFolder);
      writeFileSync(join(pickedFolder, 'composition.timeline'), 'This is not a composition.');
      openingInvalid = true;
      await run(`${open}.click()`);
      const error = "document.querySelector('[data-role=home-error]')";
      await waitFor(() => run(`!${error}.hidden && ${error}.textContent.includes('composition') && !${open}.disabled`), 'the inline project error');
      assert.equal(win.isDestroyed(), false, 'An invalid project should leave the home window available');
      const saved = await run('window.nothingHome.recent()');
      assert.deepEqual(saved.map(project => project.path), [firstFilm], 'A failed open should not add a recent project');
      pickedFolder = film;
      openingInvalid = false;
      await run(`${open}.click()`);
    } else {
      const paths = await waitFor(async () => {
        const list = await run(`${entries}.map(button => button.dataset.path)`);
        return list.length ? list : false;
      }, 'saved recent projects');
      assert.deepEqual(paths, [secondFilm, firstFilm], 'The last opened project should come first after restarting');
      const starter = `${entries}.find(button => button.dataset.path === ${JSON.stringify(firstFilm)})`;
      assert.equal(await run(`(${starter}).querySelector('.home-project-name').textContent`), renamed);
      await waitFor(() => run(`(() => {
        const cover = (${starter})?.querySelector('[data-role=home-preview]');
        return cover && !cover.hidden && cover.dataset.tick === '0' && cover.width > 0 && cover.height > 0;
      })()`), 'the generated starter cover in Recent Projects');
      await run(`${starter}.click()`);
    }
  }

  async function verifyViewer(win) {
    if (home) assert.ok(homeWindow, 'Wait for a home action before opening the viewer');
    const expectedFrame = reopen ? '7' : '0';
    await waitFor(() => win.webContents.executeJavaScript(`document.querySelector('[data-role=preview]').dataset.frame === ${JSON.stringify(expectedFrame)}
      && document.querySelector('h1').textContent === ${JSON.stringify(film === firstFilm && !createsFilm ? renamed : basename(film))}
      && !document.querySelector('[data-role=assistant-toggle]').hidden`), 'the requested frame in an editable project');
    if (homeWindow) await waitFor(() => homeWindow.isDestroyed(), 'the home window to close after opening the project');
    assert.deepEqual(calls, {
      'home-create': ['open', 'create'],
      'home-open': ['open', 'open'],
      'home-recent': [],
      'direct-create': ['confirm'],
      'direct-scene': [],
      reopen: [],
    }[scenario]);
    if (createsFilm) {
      for (const file of [
        'composition.timeline', 'thumbnail.nothing', 'scenes/main.nothing', 'scenes/macro.nothing', 'scenes/studies.nothing', 'scenes/center.nothing', 'scenes/period.nothing',
        'assets/cue.wav', 'README.md', 'AGENTS.md', 'llms.txt', 'alpha.txt', '.ignore', '.gitignore',
        '.agents/skills/nothing-film/SKILL.md',
      ]) {
        assert.ok(readFileSync(join(film, file)).length, `${file} should be initialized`);
      }
      assert.deepEqual(readdirSync(join(film, 'exports')), [], 'exports should start empty');
      for (const [name, content] of Object.entries(existingIgnoreFiles)) {
        assert.equal(readFileSync(join(film, name), 'utf8'), content);
      }
      await waitFor(
        () => win.webContents.executeJavaScript(`
          document.querySelector('[data-role=timeline]')?.getAttribute('aria-valuemax') === '107' &&
          document.querySelector('[data-role=timeline-track-toggle][data-track=V2]')?.dataset.state === 'shown' &&
          document.querySelector('[data-role=timeline-track-toggle][data-track=A1]')?.dataset.state === 'muted'`),
        'the 108-frame starter with its overlay shown and audio cue muted',
      );
    } else {
      assert.deepEqual(readFileSync(index), priorIndex);
    }
    const menu = Menu.getApplicationMenu();
    if (standalone) assert.equal(menu.getMenuItemById('rename').enabled, false);
    if (scenario === 'home-create') {
      // The application menu follows the focused window. The home window just closed.
      if (process.platform === 'darwin') app.focus({ steal: true });
      win.focus();
      await waitFor(() => win.isFocused(), 'the project window to own the application menu');
      const before = readFileSync(index, 'utf8');
      const named = before.replace(/^composition [^\r\n]+/m,
        settings => `${settings} name ${JSON.stringify(renamed)}`);
      assert.notEqual(named, before);
      const item = menu.getMenuItemById('rename');
      await waitFor(() => item.enabled, 'the Rename Project menu item');
      item.click(item, win);
      const run = script => win.webContents.executeJavaScript(script);
      const titleIs = title => run(`document.querySelector('h1').textContent === ${JSON.stringify(title)}`);
      await waitFor(() => run("document.querySelector('#rename-project').open"), 'the project name field');
      const leakedKeys = await run(`(() => {
        const button = document.querySelector('#rename-project button[type=button]');
        const keys = [];
        const receive = event => keys.push(event.key);
        button.focus();
        window.addEventListener('keydown', receive);
        for (const key of ['Delete', 'Backspace', 'z']) {
          const code = key === 'z' ? 'KeyZ' : key;
          button.dispatchEvent(new KeyboardEvent('keydown', { key, code, bubbles: true, ctrlKey: key === 'z' }));
        }
        window.removeEventListener('keydown', receive);
        return keys;
      })()`);
      assert.deepEqual(leakedKeys, [], 'Rename dialog keystrokes should stay out of timeline shortcuts');
      await run(`document.querySelector('#project-name').value = ${JSON.stringify(renamed)}; document.querySelector('#rename-project form').requestSubmit()`);
      await waitFor(() => titleIs(renamed), 'the renamed project in the open viewer');
      assert.equal(readFileSync(index, 'utf8'), named);
      assert.ok(!readdirSync(film).includes('project.name'), 'Renaming should only edit the timeline');
      const undo = menu.getMenuItemById('undo');
      await waitFor(() => undo.enabled, 'undo for the rename');
      undo.click(undo, win);
      await waitFor(() => titleIs(basename(film)), 'undo to restore the fallback name');
      assert.equal(readFileSync(index, 'utf8'), before);
      const redo = menu.getMenuItemById('redo');
      await waitFor(() => redo.enabled, 'redo for the rename');
      redo.click(redo, win);
      await waitFor(() => titleIs(renamed), 'redo to restore the authored name');
      assert.equal(readFileSync(index, 'utf8'), named);
    }
    verified = true;
    win.close();
  }

  const args = home ? [] : [reopen ? index : film, '--frame=7'];
  process.argv = [process.argv[0], process.argv[1], ...args];
  require('../dist/main.cjs');
}

if (scenario) runScenario();
else app.whenReady().then(runScenarios).catch(fail);
