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

    async function until(condition, message) {
      const deadline = performance.now() + 8000;
      while (!condition()) {
        if (performance.now() > deadline) throw Error(message);
        await new Promise(resolve => setTimeout(resolve, 10));
      }
    }

    async function checkIndependentTimeline(editor, transport, operations, holdMarker) {
      const preview = document.createElement('canvas'), pane = document.createElement('div');
      const timeline = document.createElement('div'), toolbar = document.createElement('div');
      pane.style.height = '240px';
      timeline.style.height = '260px';
      pane.append(preview);
      document.body.replaceChildren(toolbar, pane, timeline);
      const control = (label, run) => {
        const button = document.createElement('button');
        button.textContent = label;
        toolbar.append(button);
        let result;
        button.onclick = () => { result = run(); };
        return () => { button.click(); return result; };
      };
      const seek = control('Seek', () => editor.seek(Number(toolbar.dataset.frame)));
      const seekTo = frame => { toolbar.dataset.frame = frame; seek(); };
      const play = control('Play', () => editor.play());
      const pause = control('Pause', () => editor.pause());
      const undo = control('Undo', () => editor.undo());
      const redo = control('Redo', () => editor.redo());
      const save = control('Save', () => editor.save());
      const markerButton = id => timeline.querySelector('[data-marker-id="' + id + '"]');
      const timelineFrame = () => Number(timeline.querySelector('[role="slider"]').getAttribute('aria-valuenow'));
      const count = op => operations.filter(candidate => candidate === op).length;
      const initial = editor.document;
      let painted;
      await editor.mountPreview({preview,
        onPicture(frame) { painted = frame; },
        onError(error) { document.title = 'failed ' + (error.message ?? error); },
      });
      const states = [];
      const unsubscribe = editor.subscribeState(state => states.push(state));
      seekTo(42);
      await until(() => painted === 42, 'Host seek did not work with no timeline attached');
      if (timeline.hasChildNodes()) throw Error('Mounting the preview also mounted a timeline');

      await editor.mountTimeline({timeline});
      if (timelineFrame() !== 42) throw Error('The timeline ignored the paused host seek');
      const secondTimeline = document.createElement('div');
      const secondRejected = await editor.mountTimeline({timeline:secondTimeline}).then(() => false, () => true);
      if (!secondRejected || secondTimeline.hasChildNodes()) throw Error('The Editor allowed a second attached timeline');
      const existingMarker = markerButton('route-check');
      existingMarker.click();
      await until(() => painted === 24 && editor.state.canUndo && existingMarker.getAttribute('aria-pressed') === 'true',
        'The shipped timeline did not select the marker and seek the existing preview');
      const parked = editor.state.frame;
      await editor.unmountTimeline();
      if (timeline.hasChildNodes() || preview.parentElement !== pane || editor.state.frame !== parked ||
          editor.document.revision !== initial.revision || !editor.state.canUndo)
        throw Error('Paused timeline detachment changed the preview, playhead, document, or undo state');
      await editor.mountTimeline({timeline});
      if (timelineFrame() !== parked || markerButton('route-check').getAttribute('aria-pressed') !== 'true')
        throw Error('The remounted timeline did not restore the parked cursor and selection');

      const staleMarker = markerButton('route-check');
      await editor.unmountTimeline();
      await undo();
      if (editor.document.revision !== initial.revision || !editor.state.canRedo ||
          !states.some(state => state.canRedo))
        throw Error('Selection-only undo was not observed independently of the document revision');
      const selects = count('select');
      staleMarker.click();
      await redo();
      if (count('select') !== selects || !editor.state.canUndo || editor.state.canRedo)
        throw Error('A detached marker reacted to a click, or host redo did not restore the selection');

      seekTo(4);
      await until(() => painted === 4, 'Detached transport did not seek to the playback start');
      const playback = play();
      await until(() => transport.presented > 4, 'Detached preview playback did not present and acknowledge pictures');
      await editor.mountTimeline({timeline});
      if (!editor.state.playing || timelineFrame() !== editor.state.frame)
        throw Error('The timeline did not mount at the live playhead');
      const duringPlayback = transport.presented;
      const pauses = transport.pauses;
      await editor.unmountTimeline();
      await until(() => transport.presented > duringPlayback, 'Timeline detachment interrupted picture presentation');
      await editor.mountTimeline({timeline});
      if (!editor.state.playing || transport.starts !== 1 || transport.pauses !== pauses ||
          timelineFrame() !== editor.state.frame || preview.parentElement !== pane)
        throw Error('Timeline reattachment restarted playback or replaced the preview');
      const remounted = editor.state.frame;
      await until(() => timelineFrame() > remounted, 'The reattached timeline did not follow the playing preview');
      await editor.unmountTimeline();
      pause();
      await playback;
      if (editor.state.playing || states.at(-1)?.playing !== false || !states.some(state => state.playing))
        throw Error('Host controls could not observe and pause playback with the timeline absent');

      seekTo(33);
      await until(() => painted === 33, 'The parked preview did not take the next host seek');
      await editor.mountTimeline({timeline});
      const previousIds = new Set(editor.document.snapshot.markerOccurrences.map(marker => marker.id));
      const add = timeline.querySelector('[aria-label="Add marker"]');
      const marker = holdMarker();
      add.click();
      await marker.submitted;
      let detached = false;
      const detaching = editor.unmountTimeline().then(() => { detached = true; });
      try {
        await until(() => !timeline.hasChildNodes(), 'Timeline UI remained attached while the edit was in flight');
        if (detached) throw Error('Timeline detachment resolved before its submitted edit settled');
      } finally {
        marker.release();
      }
      await detaching;
      const added = editor.document.snapshot.markerOccurrences.find(marker => !previousIds.has(marker.id));
      if (!added) throw Error('Timeline detachment lost a submitted edit');
      await editor.mountTimeline({timeline});
      if (!markerButton(added.id)) throw Error('The remounted timeline missed the in-flight edit');
      await editor.unmountTimeline();
      await undo();
      if (editor.document.snapshot.markerOccurrences.some(marker => marker.id === added.id) || !editor.state.canRedo)
        throw Error('Host undo with no timeline did not undo its edit');
      await editor.mountTimeline({timeline});
      if (markerButton(added.id)) throw Error('The remounted timeline showed an undone edit');
      await editor.unmountTimeline();
      await redo();
      const saves = count('save');
      await save();
      const controller = await editor.mountTimeline({timeline});
      if (!markerButton(added.id) || count('save') !== saves + 1 || editor.state.canRedo)
        throw Error('Host redo or save with no timeline failed to update the remounted view');

      // Leave a real placement trim held, then detach before releasing it.
      const placements = JSON.stringify(editor.document.snapshot.placements);
      const row = controller.layout().rows.find(row => row.label === 'V2');
      const clip = row.clips[0];
      const edge = clip.right - 3, y = row.top + 4;
      if (controller.hitTest(edge, y)?.kind !== 'edge') throw Error('The trim handle was unavailable');
      controller.pointerDown(edge, y);
      controller.pointerMove(edge - 40, y);
      await until(() => JSON.stringify(editor.document.snapshot.placements) !== placements,
        'The held trim did not reach the native session');
      await editor.unmountTimeline();
      if (JSON.stringify(editor.document.snapshot.placements) !== placements || controller.trimming ||
          count('cancelPlacementMove') !== 1)
        throw Error('Timeline detach did not settle the held trim cancellation');
      await undo();
      if (editor.document.snapshot.markerOccurrences.some(marker => marker.id === added.id))
        throw Error('The canceled trim added history or prevented the next host command');
      if ((await window.film.inspectCurrent())?.sessionId !== initial.sessionId)
        throw Error('Independent timeline mounting reopened the worker');
      unsubscribe();
      await editor.unmountViewer();
    }

    async function run() {
      let heldMarker;
      function holdMarker() {
        let accepted, release;
        const submitted = new Promise(resolve => { accepted = resolve; });
        const delay = new Promise(resolve => { release = resolve; });
        heldMarker = {accepted, delay};
        return {submitted, release};
      }
      const transport = {starts: 0, pauses: 0, presented: -1};
      const operations = [];
      const bridge = {
        ...window.film,
        play(...args) { transport.starts++; return window.film.play(...args); },
        pause(...args) { transport.pauses++; return window.film.pause(...args); },
        async presented(frame, generation) {
          await window.film.presented(frame, generation);
          transport.presented = frame;
        },
        async editor(command) {
          operations.push(command.op);
          const gate = command.op === 'addMarker' ? heldMarker : undefined;
          if (gate) heldMarker = undefined;
          const reply = await window.film.editor(command);
          if (gate) {
            gate.accepted();
            await gate.delay;
          }
          return reply;
        },
      };
      const editor = await Editor.open(bridge);
      const initial = editor.document;
      if (!initial.sessionId || !initial.editable || !initial.snapshot.name || document.querySelector('canvas'))
        throw Error('Parent could not inspect the project before mounting surfaces');
      await checkIndependentTimeline(editor, transport, operations, holdMarker);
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
          const held = holdMarker();
          const marker = viewer.timeline.addMarkerAtPlayhead();
          await held.submitted;
          const unmounted = editor.unmountViewer();
          held.release();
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
  console.log('Independent parent exercised session commands, timeline attachment and combined viewer lifecycle.');
} finally {
  rmSync(temp,{recursive:true,force:true});
}
