// Consumer fixture built outside the checkout using only public kit entry points.
import { execFileSync } from 'node:child_process';
import { appendFileSync, copyFileSync, cpSync, mkdtempSync, writeFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import { build } from 'esbuild';

const host = fileURLToPath(new URL('../', import.meta.url));
const temp = mkdtempSync(join(tmpdir(), 'nothing-parent-'));
const require = createRequire(import.meta.url);
async function bundle(name, contents, platform) {
  await build({ stdin: {contents, resolveDir: host}, bundle: true, platform,
    format: platform === 'browser' ? 'iife' : 'cjs', external: ['electron'], outfile: join(temp, name) });
}
try {
  await bundle('preload.cjs', "import {exposeViewer} from '@nothing/host-kit/electron-preload'; exposeViewer('film');", 'node');
  await bundle('renderer.js', `
    import {Editor} from '@nothing/host-kit/viewer';

    async function until(condition, message) {
      const deadline = performance.now() + 8000;
      while (!condition()) {
        if (performance.now() > deadline) throw Error(message);
        await new Promise(resolve => setTimeout(resolve, 10));
      }
    }

    async function checkIndependentTimeline(editor, transport, commands, holdReply) {
      const preview = document.createElement('canvas'), pane = document.createElement('div');
      const timeline = document.createElement('div'), toolbar = document.createElement('div');
      const timelinePane = document.createElement('div'), rowHeaders = document.createElement('aside');
      pane.style.height = '240px';
      timeline.style.height = '260px';
      timelinePane.style.display = 'grid';
      timelinePane.style.gridTemplateColumns = '140px minmax(0, 1fr)';
      rowHeaders.style.position = 'relative';
      timelinePane.append(rowHeaders, timeline);
      pane.append(preview);
      document.body.replaceChildren(toolbar, pane, timelinePane);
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
      const count = op => commands.filter(command => command.op === op).length;
      const initial = editor.document;
      const playingFrames = [];
      let painted;
      const previewView = await editor.mountPreview({preview,
        onPicture(frame, playing) {
          painted = frame;
          if (playing) playingFrames.push(frame);
        },
        onError(error) { document.title = 'failed ' + (error.message ?? error); },
      });
      if (editor.state.loopPlayback !== true)
        throw Error('Loop playback set before mounting was missing from editor state');
      const states = [];
      const unsubscribe = editor.subscribeState(state => states.push(state));
      seekTo(42);
      await until(() => painted === 42, 'Host seek did not work with no timeline attached');
      const initialTimeline = editor.timeline;
      if (timeline.hasChildNodes() || !initialTimeline.rowLayout().rows.some(row => row.label === 'V1'))
        throw Error('The public row model was unavailable before mounting the plot');

      const heldToggle = holdReply('setLoopPlayback');
      const disabling = editor.setLoopPlayback(false);
      await heldToggle.submitted;
      const beforeAck = editor.state.loopPlayback;
      const firstToggleState = states.length;
      const enabling = editor.setLoopPlayback(true);
      heldToggle.release();
      await Promise.all([disabling, enabling]);
      const toggles = states.slice(firstToggleState);
      if (beforeAck !== true || toggles.length !== 2 || toggles[0].loopPlayback !== false ||
          toggles[1].loopPlayback !== true || toggles.some(state => state.frame !== 42 || state.playing) ||
          editor.document !== initial)
        throw Error('Playback state did not publish acknowledged toggles in order at the parked frame');

      const sized = await editor.mountTimeline({timeline, timelineHeights: {ruler: 36, track: 48, row: 24}});
      const sizedLayout = sized.layout();
      const rows = sized.rowLayout();
      const track = document.createElement('button');
      const lane = rows.rows[0];
      Object.assign(track.style, { position: 'absolute', top: (rows.rulerHeight + lane.top - rows.scrollTop) + 'px',
        height: lane.height + 'px' });
      track.textContent = lane.label;
      rowHeaders.append(track);
      const root = timeline.querySelector('.nothing-timeline-surface');
      if (sized !== initialTimeline || track.getBoundingClientRect().height !== 48 || sizedLayout.heights.row !== 24 ||
          track.getBoundingClientRect().top - root.getBoundingClientRect().top !== sizedLayout.bodyTop ||
          rows.rulerHeight !== 36 || sizedLayout.gutter !== 0 ||
          timeline.querySelector('.nothing-timeline-sidebar, .nothing-timeline-actions, .nothing-timeline-header'))
        throw Error('The canvas plot did not align with the host track headers');
      const rulerCanvas = timeline.querySelector('canvas[data-role=timeline]');
      await until(() => {
        const pixel = rulerCanvas.getContext('2d').getImageData(1, 1, 1, 1).data;
        return String(pixel) === '236,240,244,255';
      }, 'The ruler color and height overrides did not coexist');
      sized.pan(10000);
      const overscroll = sized.layout();
      if (overscroll.visible[1] <= overscroll.scope[1] || overscroll.pixelsPerFrame !== sizedLayout.pixelsPerFrame)
        throw Error('Panning beyond the film changed the time scale or clipped the empty tail');
      sized.fit();
      if (timelineFrame() !== 42) throw Error('The timeline ignored the paused host seek');
      const secondTimeline = document.createElement('div');
      const secondRejected = await editor.mountTimeline({timeline:secondTimeline}).then(() => false, () => true);
      if (!secondRejected || secondTimeline.hasChildNodes()) throw Error('The Editor allowed a second attached timeline');
      const existingMarker = markerButton('route-check');
      if (existingMarker.title.includes('Double-click to edit') ||
          !existingMarker.dispatchEvent(new MouseEvent('contextmenu', {bubbles: true, cancelable: true})))
        throw Error('A plot without a marker presenter advertised or consumed the edit action');
      existingMarker.click();
      await until(() => painted === 24 && editor.state.canUndo && existingMarker.getAttribute('aria-pressed') === 'true',
        'The shipped timeline did not select the marker and seek the existing preview');

      // App appearance switches independently of the renderer's system color scheme.
      const scheme = matchMedia('(prefers-color-scheme: dark)');
      if (scheme.matches) throw Error('The system color scheme was not pinned to light');
      await until(() => rulerCanvas.dataset.thumbnailsReady === 'true', 'The filmstrip did not finish loading');
      const layout = sized.layout();
      const scaleX = rulerCanvas.width / rulerCanvas.clientWidth;
      const scaleY = rulerCanvas.height / rulerCanvas.clientHeight;
      const pixelsAt = (x, y, w = 1, h = 1) => String(rulerCanvas.getContext('2d').getImageData(
        Math.floor(x * scaleX), Math.floor(y * scaleY), w, h).data);
      const shot = layout.rows.find(row => row.label === 'V1');
      const thumbnailY = shot.top + root.getBoundingClientRect().top - rulerCanvas.getBoundingClientRect().top + 26;
      const thumbnailPixels = () => pixelsAt(shot.clips[0].x - layout.gutter + 8, thumbnailY, 8, 8);
      const strip = thumbnailPixels();
      const picture = previewView.inspect.preview().picture;
      const samples = transport.thumbnails;
      const elapsedPosition = rulerCanvas.getAttribute('aria-valuetext');
      sized.setTimeUnit('frames');
      if (sized.timeUnit !== 'frames' || rulerCanvas.getAttribute('aria-valuetext') !== 'Frame 24' || timelineFrame() !== 24)
        throw Error('The public timeline unit did not update the mounted playhead readout');
      await new Promise(requestAnimationFrame);
      if (sized.layout() !== layout || existingMarker.getAttribute('aria-pressed') !== 'true' ||
          previewView.inspect.preview().picture !== picture || transport.thumbnails !== samples)
        throw Error('Switching the timeline unit disturbed the viewport, selection, preview, or filmstrip');
      sized.setTimeUnit('milliseconds');
      if (rulerCanvas.getAttribute('aria-valuetext') !== elapsedPosition)
        throw Error('Restoring elapsed time did not restore the playhead readout');
      const setAppearance = async appearance => {
        document.documentElement.dataset.appearance = appearance;
        editor.refreshTimelinePalette();
        await new Promise(requestAnimationFrame);
      };
      const checkAppearance = async (appearance, ruler, track) => {
        await setAppearance(appearance);
        const rulerPixel = pixelsAt(1, 1), trackPixel = pixelsAt(1, layout.heights.ruler + 1);
        if (rulerPixel !== ruler || trackPixel !== track)
          throw Error('Expected ' + appearance + ' ruler / track pixels ' + ruler + ' / ' + track +
            ' on the next frame but got ' + rulerPixel + ' / ' + trackPixel);
        if (scheme.matches || root !== timeline.firstElementChild || !root.contains(rulerCanvas) ||
            editor.document !== initial || markerButton('route-check') !== existingMarker ||
            existingMarker.getAttribute('aria-pressed') !== 'true' || thumbnailPixels() !== strip ||
            transport.thumbnails !== samples)
          throw Error('Changing appearance disturbed the system scheme, timeline, selection, or filmstrip');
      };
      await checkAppearance('dark', '25,29,33,255', '40,44,48,255');
      await checkAppearance('light', '236,240,244,255', '216,220,224,255');
      if (editor.state.frame !== 24 || preview.parentElement !== pane || previewView.inspect.preview().picture !== picture)
        throw Error('Changing appearance disturbed the parked film preview');

      const parked = editor.state.frame;
      await editor.unmountTimeline();
      if (timeline.hasChildNodes() || editor.timeline !== initialTimeline || preview.parentElement !== pane || editor.state.frame !== parked ||
          editor.document.revision !== initial.revision || !editor.state.canUndo)
        throw Error('Paused timeline detachment changed the preview, playhead, document, or undo state');
      const defaultTimeline = await editor.mountTimeline({timeline});
      const heights = defaultTimeline.layout().heights;
      if (defaultTimeline !== initialTimeline || heights.ruler !== 26 || heights.track !== 56 || heights.row !== 28)
        throw Error('Omitting heights on remount did not restore the defaults');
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
      await setAppearance('dark');
      await setAppearance('light');
      await until(() => transport.presented > duringPlayback, 'Appearance changes stopped picture presentation');
      if (!editor.state.playing || transport.starts !== 1 || transport.pauses !== pauses)
        throw Error('Appearance changes interrupted playback');
      const beforeDetach = transport.presented;
      await editor.unmountTimeline();
      await until(() => transport.presented > beforeDetach, 'Timeline detachment interrupted picture presentation');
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

      const last = initial.snapshot.duration - 1;
      seekTo(last - 1);
      await until(() => painted === last - 1, 'The preview could not park near the end of the film');
      playingFrames.length = 0;
      const beforeWrap = states.length;
      const startsBeforeWrap = transport.starts;
      const pausesBeforeWrap = transport.pauses;
      let loopSettled = false;
      const loop = play().then(() => { loopSettled = true; });
      await until(() => playingFrames.includes(0), 'The SDK did not present a wrapped frame zero');
      if (playingFrames.indexOf(last) < 0 || playingFrames.indexOf(last) >= playingFrames.indexOf(0) ||
          !editor.state.playing || states.slice(beforeWrap).some(state => !state.playing) || loopSettled ||
          transport.starts !== startsBeforeWrap + 1 || transport.pauses !== pausesBeforeWrap)
        throw Error('Wrapping did not preserve the original play run');
      await editor.setLoopPlayback(false);
      if (!editor.state.playing || editor.state.loopPlayback !== false)
        throw Error('Disabling loop playback stopped the current pass');
      pause();
      await loop;

      const fittedEnd = await editor.mountTimeline({timeline});
      fittedEnd.fit();
      function playheadAtEnd(view) {
        const layout = view.layout();
        const canvas = timeline.querySelector('canvas[data-role=timeline]');
        const plot = canvas.getBoundingClientRect();
        const line = timeline.querySelector('[data-role=playhead]').parentElement;
        const box = line.getBoundingClientRect();
        const expected = plot.left + (last + 1 - layout.visible[0]) * layout.pixelsPerFrame;
        const edge = last + 1 === layout.visible[1] ? box.right : box.left;
        return !line.hidden && box.width > 0 && Math.abs(edge - expected) < 0.75 &&
          canvas.getAttribute('aria-valuetext').startsWith('End of film');
      }

      seekTo(last - 1);
      await until(() => painted === last - 1, 'The preview could not park before the final frame');
      await play();
      if (editor.state.playing || editor.state.frame !== last || timelineFrame() !== last || painted !== last ||
          !playheadAtEnd(fittedEnd))
        throw Error('Natural completion did not put the playhead at the fitted edge and retain the final sample');
      const lastPicture = previewView.inspect.preview().picture;
      await editor.unmountTimeline();
      const pannedEnd = await editor.mountTimeline({timeline});
      pannedEnd.pan(pannedEnd.layout().pixelsPerFrame * 8);
      if (pannedEnd.layout().visible[1] <= last + 1 || !playheadAtEnd(pannedEnd) ||
          previewView.inspect.preview().picture !== lastPicture)
        throw Error('The completed playhead did not survive remount and pan at the film boundary');
      pannedEnd.fit();
      await editor.unmountTimeline();
      await editor.setLoopPlayback(true);

      seekTo(33);
      await until(() => painted === 33, 'The parked preview did not take the next host seek');
      const skimHoldListeners = new Set();
      let skimHeld = false;
      const timelineSkimHold = {
        get held() { return skimHeld; },
        subscribe(listener) {
          skimHoldListeners.add(listener);
          return () => skimHoldListeners.delete(listener);
        },
      };
      const setSkimHold = value => {
        skimHeld = value;
        skimHoldListeners.forEach(listener => listener());
      };
      const skimTimeline = await editor.mountTimeline({timeline, timelineSkimHold});
      const previousIds = new Set(editor.document.snapshot.markerOccurrences.map(marker => marker.id));
      const plotCanvas = timeline.querySelector('canvas[data-role=timeline]');
      const plotBox = plotCanvas.getBoundingClientRect();
      const skimPoint = {clientX: plotBox.left + plotBox.width * 70.5 / 96, clientY: plotBox.top + 18};
      const skimAt70 = () => plotCanvas.dispatchEvent(new PointerEvent('pointermove', {
        bubbles: true, pointerType: 'mouse', ...skimPoint,
      }));
      skimAt70();
      await until(() => painted === 70, 'The marker test did not skim frame 70');
      if (timelineFrame() !== 33) throw Error('Skimming moved the playhead before the marker shortcut');
      const skimmer = timeline.querySelector('[data-role=skimmer]');
      const skimStyle = getComputedStyle(skimmer);
      if (skimmer.hidden || skimStyle.backgroundColor !== 'rgb(255, 0, 0)' || skimStyle.opacity !== '1')
        throw Error('The kit stylesheet did not give the default skimmer a solid red line');
      setSkimHold(true);
      plotCanvas.parentElement.dispatchEvent(new PointerEvent('pointerleave', {pointerType: 'mouse', ...skimPoint}));
      if (skimTimeline.skimFrame !== 70 || skimmer.hidden)
        throw Error('The mounted timeline lost the skim when the host took the pointer');
      const surfaceLeft = timeline.querySelector('.nothing-timeline-surface').getBoundingClientRect().left;
      const cueX = surfaceLeft + skimTimeline.frameToX(24) - Math.min(15, skimTimeline.layout().pixelsPerFrame / 2);
      editor.setTimelineSkim([cueX, plotBox.top + 18]);
      await until(() => painted === 24, 'The held skim did not snap at the accepted host target');
      skimTimeline.setSkimSnapEnabled(false);
      await until(() => painted === 23, 'Turning off skim snapping did not update the held target');
      const mac = navigator.platform.startsWith('Mac');
      const modifier = (phase, held) => toolbar.dispatchEvent(new KeyboardEvent(phase, {
        bubbles: true, key: mac ? 'Meta' : 'Control', metaKey: mac && held, ctrlKey: !mac && held,
      }));
      modifier('keydown', true);
      await until(() => painted === 24, 'Holding the modifier did not enable snapping for the held skim');
      if (skimTimeline.skimSnapEnabled || timelineFrame() !== 33 || !skimmer.hasAttribute('data-snapped'))
        throw Error('Temporarily enabling snapping changed the preference or parked playhead, or missed the snap highlight');
      modifier('keyup', false);
      await until(() => painted === 23, 'Releasing the modifier did not restore free skimming');
      skimTimeline.setSkimSnapEnabled(true);
      await until(() => painted === 24, 'Restoring the default preference did not restore the snap');
      const toolbarBox = toolbar.getBoundingClientRect();
      toolbar.addEventListener('pointerup', () => setSkimHold(false), {once: true});
      toolbar.dispatchEvent(new PointerEvent('pointerup', {
        bubbles: true, pointerType: 'mouse', clientX: toolbarBox.left + 1, clientY: toolbarBox.top + 1,
      }));
      if (skimTimeline.skimFrame !== null) throw Error('Releasing the host hold outside the plot kept the skim');
      await until(() => painted === 33, 'Releasing the host hold did not restore the parked picture');
      skimAt70();
      await until(() => painted === 70, 'The timeline did not resume skimming after the host hold');
      const marker = holdReply('addMarker');
      plotCanvas.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: 'm' }));
      await marker.submitted;
      if (timelineFrame() !== 70) throw Error('The marker shortcut did not park at the skimmed frame');
      let detached = false;
      const detaching = editor.unmountTimeline().then(() => { detached = true; });
      try {
        await until(() => !timeline.hasChildNodes(), 'Timeline UI remained attached while the edit was in flight');
        if (skimHoldListeners.size) throw Error('Timeline detachment left the host skim subscription active');
        if (detached) throw Error('Timeline detachment resolved before its submitted edit settled');
      } finally {
        marker.release();
      }
      await detaching;
      const added = editor.document.snapshot.markerOccurrences.find(marker => !previousIds.has(marker.id));
      if (!added) throw Error('Timeline detachment lost a submitted edit');
      if (added.start !== 70) throw Error('The marker was not placed at the skimmed frame');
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
      seekTo(40);
      await until(() => controller.cursor === 40 && painted === 40, 'The parked playhead did not reach the trim snap target');
      const placements = JSON.stringify(editor.document.snapshot.placements);
      const row = controller.layout().rows.find(row => row.label === 'V2');
      const clip = row.clips[0];
      const edge = clip.right - 3, y = row.top + 4;
      if (controller.hitTest(edge, y)?.kind !== 'edge') throw Error('The trim handle was unavailable');
      controller.pointerDown(edge, y);
      controller.pointerMove(edge + controller.frameToX(40) - controller.frameToX(44) - 5, y);
      const guide = timeline.querySelector('[data-role=edit-snap]');
      if (!guide || guide.hidden || getComputedStyle(guide).backgroundColor !== 'rgb(217, 158, 0)')
        throw Error('The snapped trim did not show its amber guide');
      await until(() => editor.document.snapshot.placements.some(item => item.track === 'V2' &&
        item.project[0] === 8 && item.project[1] === 40), 'The snapped trim did not reach the native session');
      await until(() => {
        const row = controller.layout().rows.find(row => row.label === 'V2');
        const clip = row?.clips.find(clip => clip.trimEdge === 'end');
        if (!clip) return false;
        const canvas = timeline.querySelector('canvas[data-role=timeline]');
        const box = canvas.getBoundingClientRect();
        const bounds = canvas.closest('.nothing-timeline-surface').getBoundingClientRect();
        const x = (bounds.left + clip.right - 3 - box.left) * canvas.width / box.width;
        const y = (bounds.top + row.top + row.height / 2 - box.top) * canvas.height / box.height;
        const pixel = canvas.getContext('2d').getImageData(Math.floor(x), Math.floor(y), 1, 1).data;
        return pixel[0] === 255 && pixel[1] === 212 && pixel[2] === 0;
      }, 'The right trim bracket did not appear in the canvas');
      if (timelineFrame() !== 40) throw Error('The native trim preview moved the parked playhead');
      await editor.unmountTimeline();
      if (JSON.stringify(editor.document.snapshot.placements) !== placements || controller.trimming ||
          count('cancelPlacementMove') !== 1)
        throw Error('Timeline detach did not settle the held trim cancellation');
      await undo();
      if (editor.document.snapshot.markerOccurrences.some(marker => marker.id === added.id))
        throw Error('The canceled trim added history or prevented the next host command');
      if ((await window.film.inspectCurrent())?.sessionId !== initial.sessionId)
        throw Error('Independent timeline mounting reopened the worker');
      const commit = await editor.mountTimeline({timeline});
      const commitRow = commit.layout().rows.find(row => row.label === 'V2');
      const commitEdge = commitRow.clips[0].right - 3;
      const commitEnd = commitEdge + commit.frameToX(40) - commit.frameToX(44) - 5;
      commit.pointerDown(commitEdge, commitRow.top + 4);
      commit.pointerMove(commitEnd, commitRow.top + 4);
      await until(() => painted === 39, 'The tentative trim picture did not reach the edge');
      commit.pointerUp(commitEnd, commitRow.top + 4);
      await until(() => painted === 40, 'Finishing a trim did not restore the parked picture');
      if (timelineFrame() !== 40) throw Error('Finishing a trim moved the parked playhead');

      seekTo(24);
      await until(() => painted === 24, 'The playhead did not leave the original trim edge');
      const returnRow = commit.layout().rows.find(row => row.label === 'V2');
      const returnEdge = returnRow.clips[0].right - 3, returnY = returnRow.top + 4;
      const finished = count('finishPlacementMove');
      commit.pointerDown(returnEdge, returnY);
      commit.pointerMove(returnEdge - 42, returnY);
      await until(() => editor.document.snapshot.placements.some(item => item.track === 'V2' &&
        item.project[0] === 8 && item.project[1] < 40), 'The tentative trim did not leave its original placement');
      commit.pointerMove(returnEdge + 10, returnY);
      if (commit.placementSnapFrame !== 40) throw Error('The trim did not snap back to its original edge');
      commit.pointerUp(returnEdge + 10, returnY);
      await until(() => count('cancelPlacementMove') === 2 && painted === 24 &&
        editor.document.snapshot.placements.some(item => item.track === 'V2' && item.project[0] === 8 && item.project[1] === 40),
        'Releasing at the original edge did not restore the placement');
      if (count('finishPlacementMove') !== finished) throw Error('The restored trim was committed as an edit');

      const sourceLane = commit.layout().rows.find(row => row.label === 'V2');
      const targetLane = commit.layout().rows.find(row => row.label === 'V3');
      const grabX = commit.frameToX(20);
      commit.pointerDown(grabX, sourceLane.top + 10);
      commit.pointerMove(grabX, targetLane.top + 10);
      await until(() => editor.document.snapshot.placements.some(item => item.track === 'V3' &&
        item.project[0] === 8 && item.project[1] === 40), 'A vertical overlay drag did not reach the native destination lane');
      commit.pointerUp(grabX, targetLane.top + 10);
      await until(() => count('finishPlacementMove') > finished, 'The vertical drag was not committed');

      await save();
      function dragOverlay(edge, distance) {
        const lane = commit.layout().rows.find(row => row.label === 'V3');
        const clip = lane.clips.find(item => item.placement.project[0] < 74);
        const x = edge ? clip.right - 3 : (clip.x + clip.right) / 2;
        const y = lane.top + 10;
        const target = x + distance * commit.layout().pixelsPerFrame;
        if (commit.hitTest(x, y)?.kind !== (edge ? 'edge' : 'clip'))
          throw Error('The overlay could not be grabbed at its displayed position');
        commit.pointerDown(x, y);
        commit.pointerMove(target, y);
        return () => commit.pointerUp(target, y);
      }
      function at(start, end) {
        return editor.document.snapshot.placements.some(item => item.track === 'V3' &&
          item.project[0] === start && item.project[1] === end);
      }
      const heldMove = holdReply('updatePlacementMove');
      try {
        await until(() => !commit.dragging && at(8, 40), 'The overlay was unavailable for a drag preview');
        dragOverlay(false, 6);
        await heldMove.submitted;
        await until(() => preview.dataset.clipDragFrame === '18',
          'The viewer did not show the isolated overlay sample under the playhead while the move reply was held');
        if (timelineFrame() !== 24 || painted !== 24 || !at(8, 40))
          throw Error('Showing the moving clip changed the parked frame or accepted placement');
      } finally {
        const cancelled = commit.cancelDrag();
        heldMove.release();
        await cancelled;
      }
      if (preview.dataset.clipDragFrame !== undefined || preview.dataset.frame !== '24' || !at(8, 40))
        throw Error('Canceling the drag did not restore the parked film');
      async function editTwice(edge, first, second, expected, detach = false) {
        const held = holdReply('updatePlacementMove');
        const finishes = count('finishPlacementMove');
        const startingRevision = editor.document.revision;
        let removing, secondReply;
        try {
          const release = dragOverlay(edge, first);
          await held.submitted;
          release();
          dragOverlay(edge, second)();
          if (editor.document.revision !== startingRevision) throw Error('The first edit reply escaped its gate');
          if (detach) {
            let detached = false, secondSubmitted = false;
            secondReply = holdReply('updatePlacementMove');
            void secondReply.submitted.then(() => { secondSubmitted = true; });
            removing = editor.unmountTimeline().then(() => { detached = true; });
            await until(() => !timeline.hasChildNodes(), 'The timeline did not detach during the first update');
            held.release();
            await until(() => secondSubmitted || detached, 'The queued move did not reach the native session');
            if (detached) throw Error('Timeline detachment did not wait for the second released move');
          }
        } finally {
          secondReply?.release();
          held.release();
        }
        await removing;
        await until(() => count('finishPlacementMove') === finishes + 2 && at(...expected),
          'The second ' + (edge ? 'trim' : 'move') + ' did not use the first edit as its starting point');
        if (detach) await editor.mountTimeline({timeline});
      }
      await editTwice(false, 6, 16, [30, 62], true);
      await editTwice(true, 4, 4, [30, 70]);
      for (const [start, end] of [[30, 66], [30, 62], [14, 46], [8, 40]]) {
        await undo();
        if (!at(start, end)) throw Error('A consecutive gesture did not produce one undo step');
      }

      // Exercise the default media and delete policies through the mounted SDK.
      const media = previewView.media;
      const item = (await media.list()).find(item => item.source === 'source-preview.mp4');
      if (!item) throw Error('The source movie was missing from the mounted media source');
      const placementText = () => JSON.stringify(editor.document.snapshot.placements);
      const beforeDrop = placementText();
      const landed = () => editor.document.snapshot.placements.find(place =>
        place.track === 'V1' && place.path.includes(item.source));
      for (const alternate of [false, true]) {
        const primary = commit.layout().rows.find(row => row.label === 'V1');
        const surface = timeline.querySelector('.nothing-timeline-surface').getBoundingClientRect();
        const pointer = {clientX: surface.left + commit.frameToX(20.5), clientY: surface.top + primary.top + 10};
        await media.drop(item, pointer, alternate);
        const drop = commands.findLast(command => command.op === 'placeMedia');
        const moved = landed();
        if (drop?.edit !== (alternate ? 'overwrite' : 'insert') || drop.frame !== 20 ||
            moved?.project[0] !== (alternate ? 20 : 0))
          throw Error('The ' + (alternate ? 'alternate' : 'default') + ' drop used the wrong placement policy');

        const deletes = count('remove');
        const canvas = timeline.querySelector('canvas[data-role=timeline]');
        canvas.dispatchEvent(new KeyboardEvent('keydown', {
          bubbles: true, cancelable: true, key: 'Delete', shiftKey: alternate,
        }));
        await until(() => count('remove') === deletes + 1 && !landed(), 'Delete did not remove the newly placed shot');
        const removal = commands.findLast(command => command.op === 'remove');
        const after = editor.document.snapshot.placements;
        if (removal.close !== !alternate || removal.attached !== !alternate ||
            !after.some(place => place.track === 'V1' && place.project[0] === (alternate ? moved.project[1] : 0)))
          throw Error('The ' + (alternate ? 'alternate' : 'default') + ' Delete used the wrong gap policy');
        await undo();
        await undo();
        if (placementText() !== beforeDrop) throw Error('Undo did not restore the placement layout after the policy check');
      }
      unsubscribe();
      await editor.unmountViewer();
    }

    async function checkMarkerDetails(editor, commands, holdReply) {
      const pane = document.createElement('div'), preview = document.createElement('canvas');
      const timeline = document.createElement('div'), finder = document.createElement('button');
      pane.append(preview);
      timeline.style.height = '260px';
      document.body.replaceChildren(finder, pane, timeline);
      let state, previewDetails;
      const view = await editor.mountPreview({preview, onEditorState(next) { state = next; },
        mountMarkerDetails() { return request => { previewDetails = request; }; },
      });
      const marker = state.markers.find(marker => marker.id === 'route-check');
      const address = {file: marker.file, id: marker.id};
      const edited = () => state.markers.find(marker => marker.id === address.id);
      finder.textContent = 'Edit cue';
      finder.onclick = () => editor.openMarkerDetails(address);

      if (editor.openMarkerDetails({...address, file: 'another.timeline'}) || previewDetails)
        throw Error('The host action accepted a marker ID from the wrong owner');
      const frame = editor.state.frame;
      const selection = state.selection;
      finder.click();
      if (previewDetails?.label !== marker.label || timeline.hasChildNodes() || pane.querySelector('dialog'))
        throw Error('The host finder could not present marker details without a timeline');
      if (editor.state.frame !== frame || state.selection !== selection)
        throw Error('Opening marker details changed the playhead or selection');
      await previewDetails.save({...previewDetails, label: 'Edited from the host finder'});
      await until(() => edited().label === 'Edited from the host finder', 'The host finder edit did not save');
      if (editor.state.frame !== frame || state.selection?.kind !== 'marker' || state.selection.id !== address.id)
        throw Error('Saving marker details did not preserve the parked frame and select the edited marker');

      let details, lifetime;
      await editor.mountTimeline({timeline, mountMarkerDetails(_root, signal) {
        lifetime = signal;
        return request => { details = request; };
      }});
      if (pane.querySelector('dialog') || !view.openMarkerDetails(address) || details?.label !== edited().label)
        throw Error('The host action did not use the mounted timeline presenter');
      details = undefined;
      timeline.querySelector('[data-marker-id="route-check"]').dispatchEvent(new MouseEvent('dblclick', {bubbles: true}));
      if (details?.label !== edited().label || details.start !== '24')
        throw Error('The marker gesture did not use the same marker details flow');

      const draft = {...details};
      const held = holdReply('setMarker');
      const fresh = details.save({...draft, label: 'First queued edit'});
      await held.submitted;
      const stale = details.save({...draft, label: 'Stale queued edit'}).then(() => '', error => error.message);
      held.release();
      await fresh;
      if (!(await stale).includes('This marker changed') || edited().label !== 'First queued edit')
        throw Error('A queued save from an outdated marker draft overwrote a newer edit');

      await editor.unmountTimeline();
      const count = commands.length;
      await details.save({...draft, label: 'Detached edit'});
      if (!lifetime.aborted || commands.length !== count || !editor.openMarkerDetails(address) ||
          previewDetails?.label !== 'First queued edit')
        throw Error('The detached presenter stayed active or blocked the standalone marker editor');
      await editor.unmountViewer();
      if (pane.querySelector('dialog') || editor.openMarkerDetails(address))
        throw Error('The marker action survived preview disposal');
    }

    async function run() {
      let heldReply;
      function holdReply(op) {
        let accepted, release;
        const submitted = new Promise(resolve => { accepted = resolve; });
        const delay = new Promise(resolve => { release = resolve; });
        heldReply = {op, accepted, delay};
        return {submitted, release};
      }
      async function replyFor(op, run) {
        const gate = op === heldReply?.op ? heldReply : undefined;
        if (gate) heldReply = undefined;
        const reply = await run();
        if (gate) {
          gate.accepted();
          await gate.delay;
        }
        return reply;
      }
      const transport = {starts: 0, pauses: 0, presented: -1, thumbnails: 0};
      const commands = [];
      const bridge = {
        ...window.film,
        setLoopPlayback(...args) {
          return replyFor('setLoopPlayback', () => window.film.setLoopPlayback(...args));
        },
        play(...args) { transport.starts++; return window.film.play(...args); },
        pause(...args) { transport.pauses++; return window.film.pause(...args); },
        thumbnail(...args) { transport.thumbnails++; return window.film.thumbnail(...args); },
        async presented(frame, generation) {
          await window.film.presented(frame, generation);
          transport.presented = frame;
        },
        editor(command) {
          commands.push(command);
          return replyFor(command.op, () => window.film.editor(command));
        },
      };
      const editor = await Editor.open(bridge);
      const initial = editor.document;
      if (!initial.sessionId || !initial.editable || !initial.snapshot.name || document.querySelector('canvas'))
        throw Error('Parent could not inspect the project before mounting surfaces');
      await editor.setLoopPlayback(true);
      const list = await window.film.editor({op: 'listMedia'});
      if (!list.result?.items.some(item => item.source === 'source-preview.mp4' && item.kind === 'movie'))
        throw Error('The source movie was missing from the media catalog');
      let decoded = false;
      const poster = window.film.mediaPicture('source-preview.mp4', 0, 64).then(picture => {
        decoded = true;
        return picture;
      });
      const duringDecode = await window.film.editor({op: 'getState'});
      if (decoded || duringDecode.result?.sessionId !== initial.sessionId)
        throw Error('The source poster blocked an editor command');
      const sourcePicture = await poster;
      if (sourcePicture?.width !== 32 || sourcePicture.frame !== 0 || sourcePicture.frames < 1)
        throw Error('The isolated source poster did not return a native picture');
      await checkIndependentTimeline(editor, transport, commands, holdReply);
      await checkMarkerDetails(editor, commands, holdReply);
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
        if (editor.state.loopPlayback !== true) throw Error('Remount lost the session loop setting');
        if (frame !== undefined) {
          const held = holdReply('addMarker');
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
      const staleToggle = await window.film.setLoopPlayback(true, initial.sessionId).then(() => false, () => true);
      if (!staleToggle) throw Error('A toggle addressed to the old grant reached the fresh session');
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
    import {app,BrowserWindow,nativeTheme} from 'electron';
    import {appendFileSync} from 'node:fs';
    import {join} from 'node:path';
    import {pathToFileURL} from 'node:url';
    import {bindViewer} from '@nothing/host-kit/electron-main';
    app.setPath('userData', join(__dirname, 'profile'));
    nativeTheme.themeSource = 'light';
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
  copyFileSync(require.resolve('@nothing/host-kit/timeline.css'), join(temp, 'timeline.css'));
  appendFileSync(join(temp, 'timeline.css'), `
    :root {
      --nothing-timeline-ruler: rgb(236, 240, 244);
      --nothing-timeline-background: rgb(216, 220, 224);
    }
    :root[data-appearance="dark"] {
      --nothing-timeline-ruler: rgb(25, 29, 33);
      --nothing-timeline-background: rgb(40, 44, 48);
    }
  `);
  writeFileSync(join(temp, 'view.html'), '<!doctype html><meta http-equiv="Content-Security-Policy" content="default-src \'none\'; script-src \'self\'; style-src \'self\'"><link rel="stylesheet" href="timeline.css"><body><script src="renderer.js"></script>');
  const project = join(temp, 'project');
  cpSync(resolve(host, '../../examples/route-card'), project, { recursive: true });
  appendFileSync(join(project, 'composition.timeline'), '\n[74,88) V3 route.nothing\n');
  execFileSync('ffmpeg', ['-nostdin', '-v', 'error', '-f', 'lavfi', '-i', 'color=c=red:s=32x18:r=24',
    '-vf', 'setparams=range=limited:color_primaries=bt709:color_trc=bt709:colorspace=bt709',
    '-t', '1', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-colorspace', 'bt709',
    '-color_trc', 'bt709', '-color_primaries', 'bt709', '-color_range', 'tv', join(project, 'source-preview.mp4')]);
  const executable = process.env.NOTHING_HOST_BIN ?? resolve(host, '../../target/debug/nothing-host');
  execFileSync(require('electron'), [join(temp,'parent.cjs'), project, executable],
    {cwd:temp, timeout:90000, stdio:'inherit'});
  console.log('Independent parent verified appearance, loop playback, snapping during a host skim hold, and the timeline and viewer lifecycle.');
} finally {
  rmSync(temp,{recursive:true,force:true});
}
