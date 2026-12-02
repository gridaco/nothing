// Consumer fixture built outside the checkout using only public kit entry points.
import { execFileSync } from 'node:child_process';
import { copyFileSync, cpSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import { build } from 'esbuild';

const host = fileURLToPath(new URL('../', import.meta.url));
const temp = mkdtempSync(join(tmpdir(), 'n4-parent-'));
const require = createRequire(import.meta.url);
async function bundle(name, contents, platform) {
  await build({ stdin: {contents, resolveDir: host}, bundle: true, platform,
    format: platform === 'browser' ? 'iife' : 'cjs', external: ['electron'], outfile: join(temp, name) });
}
try {
  await bundle('preload.cjs', "import {exposeViewer} from '@n4/host-kit/electron-preload'; exposeViewer('film');", 'node');
  await bundle('renderer.js', `
    import {Editor} from '@n4/host-kit/viewer';
    async function run() {
      let markerAccepted, finishMarker;
      const accepted = new Promise(resolve => { markerAccepted = resolve; });
      const delay = new Promise(resolve => { finishMarker = resolve; });
      const bridge = {
        ...window.film,
        async editor(command) {
          const reply = await window.film.editor(command);
          if (command.op === 'addMarker') {
            markerAccepted();
            await delay;
          }
          return reply;
        },
      };
      const editor = await Editor.open(bridge);
      const initial = editor.document;
      if (!initial.sessionId || !initial.editable || !initial.snapshot.name || document.querySelector('canvas'))
        throw Error('Parent could not inspect the project before mounting surfaces');
      let revision, documentReloaded;
      const reloaded = new Promise(resolve => { documentReloaded = resolve; });
      const unsubscribe = editor.subscribe(document => {
        revision = document.revision;
        if (document.snapshot.markerOccurrences?.some(marker => marker.id === 'detached-check')) documentReloaded();
      });
      for (const frame of [42, undefined]) {
        const preview = document.createElement('canvas'), timeline = document.createElement('div');
        timeline.style.height = '260px';
        document.body.replaceChildren(preview, timeline);
        let resolvePicture, rejectPicture;
        const drawn = new Promise((res, rej) => { resolvePicture = res; rejectPicture = rej; });
        const viewer = await editor.mountViewer({preview, timeline, frame,
          onPicture: resolvePicture, onError: rejectPicture});
        if (await drawn !== 42) throw Error('Parent lost the parked picture');
        if (editor.document.sessionId !== initial.sessionId) throw Error('Mount replaced the native session');
        if (frame !== undefined) {
          const marker = viewer.timeline.addMarkerAtPlayhead();
          await accepted;
          const unmounted = editor.unmountViewer();
          finishMarker();
          await Promise.all([marker, unmounted]);
          if (editor.document.revision <= initial.revision || editor.document.revision !== revision)
            throw Error('Editor lost a commit that completed during detachment');
          let stopHint;
          const hint = new Promise(resolve => { stopHint = bridge.onProjectChange(resolve); });
          document.title = 'detached';
          await hint;
          stopHint();
        } else {
          await reloaded;
          await bridge.close();
          await editor.unmountViewer();
          if (await bridge.inspectCurrent() || editor.document.sessionId !== initial.sessionId)
            throw Error('Detaching from a stopped worker opened a new session');
        }
        if (timeline.hasChildNodes()) throw Error('Timeline controls survived disposal');
      }
      unsubscribe();
      if (editor.document.revision !== revision) throw Error('Remount lost the accepted revision');
      await editor.close();
      await editor.close();
      const fresh = await Editor.open(window.film);
      if (fresh.document.sessionId === initial.sessionId) throw Error('Editor close left its native session active');
      const preview = document.createElement('canvas'), timeline = document.createElement('div');
      document.body.replaceChildren(preview, timeline);
      let closeDuringMount;
      try {
        await fresh.mountViewer({preview, timeline,
          onEditorState() { closeDuringMount ??= fresh.close(); }, onError() {}});
        throw Error('An Editor closed by its host callback left a viewer mounted');
      } catch (error) {
        if (error.message !== 'Editor is closed') throw error;
      }
      await closeDuringMount;
      if (timeline.hasChildNodes() || await window.film.inspectCurrent())
        throw Error('Closing the fresh Editor left its view or worker active');
      document.title = 'passed';
    }
    run().catch(e => {document.title = 'failed ' + e.message;});
  `, 'browser');
  await bundle('parent.cjs', String.raw`
    import {app,BrowserWindow} from 'electron';
    import {appendFileSync} from 'node:fs';
    import {join} from 'node:path';
    import {pathToFileURL} from 'node:url';
    import {bindViewer} from '@n4/host-kit/electron-main';
    app.setPath('userData', join(__dirname, 'profile'));
    app.whenReady().then(async () => {
      const win = new BrowserWindow({show:false,webPreferences:{backgroundThrottling:false,
        preload:join(__dirname,'preload.cjs'), sandbox:true, contextIsolation:true, nodeIntegration:false}});
      const rendererURL = pathToFileURL(join(__dirname,'view.html')).href;
      const project = process.argv[2];
      const dispose = bindViewer(win.webContents, {rendererURL, project, executable:process.argv[3], editor:true});
      win.on('page-title-updated', async (_, title) => {
        if (title === 'detached')
          appendFileSync(join(project, 'composition.timeline'), 'marker detached-check at 58f "Changed offscreen"\n');
        if (title === 'passed' || title.startsWith('failed ')) {
          if (title !== 'passed') console.error(title);
          try { await dispose(); }
          catch (error) { console.error(error); app.exit(1); return; }
          win.destroy(); app.exit(title === 'passed' ? 0 : 1);
        }
      });
      await win.loadURL(rendererURL);
    }).catch(e => {console.error(e); app.exit(1);});
  `, 'node');
  copyFileSync(require.resolve('@n4/host-kit/timeline.css'), join(temp, 'timeline.css'));
  writeFileSync(join(temp, 'view.html'), '<!doctype html><meta http-equiv="Content-Security-Policy" content="default-src \'none\'; script-src \'self\'; style-src \'self\'"><link rel="stylesheet" href="timeline.css"><body><script src="renderer.js"></script>');
  const project = join(temp, 'project');
  cpSync(resolve(host, '../../examples/route-card'), project, { recursive: true });
  execFileSync(require('electron'), [join(temp,'parent.cjs'), project, resolve(host,'../../target/debug/n4-host')],
    {cwd:temp, timeout:90000, stdio:'inherit'});
  console.log('Independent parent inspected, mounted, remounted and closed its document session.');
} finally {
  rmSync(temp,{recursive:true,force:true});
}
