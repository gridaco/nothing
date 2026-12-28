// Run explicitly on a machine with the native engine, Metal and FFmpeg installed.
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { once } from 'node:events';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { createInterface } from 'node:readline';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { NativeSession } from '@nothing/host-kit/client';
import { PreviewController } from '../src/view/preview.ts';
import { PreviewViewport } from '../src/view/viewport.ts';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const bin = process.env.NOTHING_HOST_BIN || join(root, 'target/debug/nothing-host');
const cli = process.env.NOTHING_BIN || join(root, 'target/debug/nothing');
const temp = mkdtempSync(join(tmpdir(), 'nothing-host-contract-'));
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex');
process.env.SDL_AUDIODRIVER = 'dummy';

async function waitUntil(read, predicate, message) {
  const deadline = Date.now() + 5000;
  do {
    const value = await read();
    if (predicate(value)) return value;
    await delay(5);
  } while (Date.now() < deadline);
  throw Error(message);
}

async function waitForPicture(session, generation) {
  const deadline = Date.now() + 5000;
  do {
    const sample = await session.next(generation);
    if (sample.picture) return sample.picture;
    assert.equal(sample.playing, true);
    await delay(5);
  } while (Date.now() < deadline);
  throw Error('Native playback did not deliver a picture');
}

async function withAudioHost(project, driver, check, {editable = true} = {}) {
  const host = spawn(bin, editable ? ['--editor', project] : [project], {
    stdio: ['pipe', 'pipe', 'inherit', 'pipe'],
    env: {...process.env, SDL_AUDIODRIVER: driver},
    timeout: 30_000,
    // SDL keeps SIGTERM for itself, so a check that fails would wait for good.
    killSignal: 'SIGKILL',
  });
  const closed = once(host, 'close');
  const stdout = createInterface({input: host.stdout});
  const lines = stdout[Symbol.asyncIterator]();
  host.stdio[3].resume();
  let nextId = 0;
  const exchange = async (...requests) => {
    const commands = requests.map(request => ({...request, id: ++nextId}));
    const pending = new Set(commands.map(command => command.id));
    const replies = new Map();
    host.stdin.write(commands.map(command => JSON.stringify(command)).join('\n') + '\n');
    while (pending.size) {
      const line = await lines.next();
      assert.equal(line.done, false, 'Sidecar closed with unanswered commands');
      const message = JSON.parse(line.value);
      if (message.event) continue;
      assert.ok(pending.delete(message.id), JSON.stringify(message));
      replies.set(message.id, message);
    }
    return commands.map(command => replies.get(command.id));
  };
  try {
    const [inspection] = await exchange({op: 'inspect'});
    assert.equal(inspection.ok, true, JSON.stringify(inspection));
    assert.equal(inspection.supportsAudioSkim, true);
    assert.equal(inspection.supportsAudioLevels, true);
    await check(exchange, inspection.revision, inspection);
    assert.equal((await exchange({op: 'close'}))[0].ok, true);
  } finally {
    stdout.close();
    if (host.exitCode === null) host.kill();
    await closed;
  }
}

async function compare(project, frame) {
  const session = await NativeSession.open(bin, project);
  try {
    assert.deepEqual(session.document.snapshot.fontReport, {missingFamilies: []});
    const reference = join(temp, 'ref-' + frame);
    const samples = [frame, frame - 2, frame];
    execFileSync(cli, ['render', project, '--frames', samples.join(','), '--out', reference]);
    const receipt = JSON.parse(readFileSync(join(reference, 'receipt.json'), 'utf8'));
    assert.ok(receipt.adapter);
    assert.deepEqual(receipt.frames.map(entry => entry.trace.request.timeline_frame), samples);
    assert.equal(readFileSync(join(reference, receipt.frames[0].file)).compare(
      readFileSync(join(reference, receipt.frames[2].file))), 0);
    const incomplete = join(temp, 'incomplete');
    assert.throws(() => execFileSync(cli, [
      'render', project, '--frames', `${frame},${session.document.snapshot.duration}`, '--out', incomplete,
    ], {stdio: 'pipe'}), /render frame/);
    assert.equal(existsSync(incomplete), false);
    const png = receipt.frames[0].file;
    const expected = execFileSync('ffmpeg', [
      '-v', 'error', '-i', join(reference, png), '-pix_fmt', 'rgba', '-f', 'rawvideo', 'pipe:1'
    ], { maxBuffer: 40 * 1024 * 1024 });
    const picture = await session.seek(frame, 1);
    assert.equal(picture.frame, frame);
    assert.equal(picture.rgba.byteLength, picture.width * picture.height * 4);
    assert.equal(digest(picture.rgba), digest(expected));
    {
      const burst = await Promise.allSettled(
        [frame - 2, frame + 2, frame].map((target, i) => session.seek(target, i + 2, true))
      );
      assert.equal(burst.at(-1).status, 'fulfilled');
      assert.equal(burst.at(-1).value.generation, 4);
      assert.equal(burst.at(-1).value.revision, session.document.revision);
      assert.equal(digest(burst.at(-1).value.rgba), digest(expected));
      await assert.rejects(session.seek(frame + 2, 2), /stale generation/);
      const thumbnail = await session.thumbnail(frame, 4);
      assert.ok(thumbnail.width > 0 && thumbnail.width < picture.width);
      assert.ok(Object.values(session.document.waveforms).some(peaks => peaks.some(value => value > 0)));
      const file = join(project, 'survey.nothing');
      const original = readFileSync(file, 'utf8');
      const revision = session.document.revision;
      writeFileSync(file, '<scene>');
      await assert.rejects(session.reopen());
      assert.equal(session.document.revision, revision);
      assert.deepEqual(session.document.snapshot.fontReport, {missingFamilies: []});
      assert.equal(digest((await session.seek(frame, 5, true)).rgba), digest(expected));
      const changed = original.replace('background="#eeebdeff"', 'background="#126547ff"')
        .replace('</scene>', '<shape><text font-family="Nothing Host Contract Missing Caption" font-size="12">1</text></shape></scene>');
      assert.notEqual(changed, original);
      writeFileSync(file, changed);
      await session.seek(frame + 2, 6, true);
      const {parked} = await session.reopen();
      assert.ok(session.document.revision > revision);
      const report = JSON.parse(execFileSync(cli, ['fonts', project], {encoding: 'utf8'}));
      assert.equal(report.missingFamilies[0]?.family, 'Nothing Host Contract Missing Caption');
      assert.deepEqual(session.document.snapshot.fontReport, report);
      assert.equal(parked.frame, frame);
      assert.equal(parked.revision, session.document.revision);
      const updated = await session.seek(frame, 6, true);
      assert.equal(updated.revision, session.document.revision);
      assert.notEqual(digest(updated.rgba), digest(expected));
      assert.equal(digest(parked.rgba), digest(updated.rgba));
      await session.play(frame, 7);
      const opening = await waitForPicture(session, 7);
      assert.equal(opening.frame, frame);
      assert.equal(digest(opening.rgba), digest(updated.rgba));
      const held = await session.next(7);
      assert.equal(held.picture, null);
      assert.equal(held.playing, true);
      await session.presented(opening.frame, 7);
      assert.ok((await waitForPicture(session, 7)).frame > opening.frame);
      await session.pause(8);
      writeFileSync(file, '<scene>');
      await assert.rejects(session.reopen(frame));
      assert.equal(session.document.revision, updated.revision);
      assert.deepEqual(session.document.snapshot.fontReport, report);
      writeFileSync(file, changed);
    }
    console.log(JSON.stringify({project: session.document.snapshot.name, frame,
      size: [picture.width, picture.height], rgbaSha256: digest(expected), checkedReload: true}));
  } finally {
    await session.close();
    await session.close();
  }
}

async function checkEditableReport(project) {
  const wrapper = join(temp, 'manual-host');
  const executable = "'" + bin.replaceAll("'", "'\\''") + "'";
  writeFileSync(wrapper, `#!/bin/sh\nshift\nexec ${executable} --editor --manual-save "$@"\n`, {mode: 0o700});
  const session = await NativeSession.open(wrapper, project, undefined, {editor: true});
  try {
    assert.equal(session.document.supportsAddressedHover, true);
    const report = session.document.snapshot.fontReport;
    assert.equal(report.missingFamilies[0]?.family, 'Nothing Host Contract Missing Caption');
    const inspect = await session.editor({op: 'inspect'});
    assert.deepEqual(inspect.result?.fontReport, report);

    const initial = await session.seek(42, 1, true);
    const [preview, marker] = await Promise.all([
      session.seek(41, 2, true),
      session.editor({
        op: 'addMarker', revision: session.document.revision, scope: 'root',
        span: {kind: 'point', at: {kind: 'frames', frame: 42}}, label: 'Caption',
      }),
    ]);
    assert.ok(marker.metadata, JSON.stringify(marker.error));
    assert.equal(marker.metadata.supportsAddressedHover, true);
    assert.deepEqual(marker.metadata.snapshot.fontReport, report);
    assert.deepEqual(session.document.snapshot.fontReport, report);
    assert.equal(preview.generation, 2);
    assert.ok(preview.revision === initial.revision || preview.revision === session.document.revision);
    const afterMarker = await session.seek(42, 3, true);
    assert.equal(afterMarker.revision, session.document.revision);
    assert.equal(digest(afterMarker.rgba), digest(initial.rgba));

    const occurrence = session.document.snapshot.placements.find(place => place.track === 'V1').path;
    const removal = await session.editor({
      op: 'remove', revision: session.document.revision,
      targets: [{kind: 'layer', occurrence, layers: [1]}],
    });
    assert.ok(removal.transition, JSON.stringify(removal.error));
    assert.equal(removal.transition.supportsAddressedHover, true);
    assert.equal(removal.result.state.dirty, true);
    assert.deepEqual(removal.transition.snapshot.fontReport, {missingFamilies: []});
    assert.deepEqual(session.document.snapshot.fontReport, {missingFamilies: []});

    const undo = await session.editor({op: 'undo', revision: session.document.revision});
    assert.ok(undo.transition, JSON.stringify(undo.error));
    assert.deepEqual(session.document.snapshot.fontReport, report);
    const redo = await session.editor({op: 'redo', revision: session.document.revision});
    assert.ok(redo.transition, JSON.stringify(redo.error));
    assert.deepEqual(session.document.snapshot.fontReport, {missingFamilies: []});
    assert.deepEqual(JSON.parse(execFileSync(cli, ['fonts', project], {encoding: 'utf8'})), report);
  } finally {
    await session.close();
  }
}

async function checkPathMorphReload() {
  const project = join(temp, 'path-morph');
  mkdirSync(project);
  writeFileSync(join(project, 'composition.timeline'),
    'composition fps 24/1 size 64x32\n[0,24) V1 morph.nothing\n');
  const source = join(project, 'morph.nothing');
  const draft = join(project, '.morph-draft');
  const replace = (text) => {
    writeFileSync(draft, text);
    renameSync(draft, source);
  };
  const authored = `<scene width="64" height="32" frame-rate="24" background="#000000FF">
    <shape><path d="M4 4H12V20H4Z"><animate attributeName="d" fill="freeze">
      <key frame="0" value="M4 4H12V20H4Z" ease="linear"/>
      <key frame="12" value="M4 4H36V20H4Z" ease="linear"/>
      <key frame="24" value="M4 4H52V20H4Z"/>
    </animate></path><fill><paint><solid color="#FFFFFFFF"/></paint></fill></shape>
  </scene>`;
  replace(authored);
  const session = await NativeSession.open(bin, project, undefined, {editor: true});
  const pixel = (picture, x) => {
    const offset = (12 * picture.width + x) * 4;
    return Array.from(picture.rgba.subarray(offset, offset + 4));
  };
  const white = [255, 255, 255, 255], black = [0, 0, 0, 255];
  try {
    const revision = session.document.revision;
    const midpoint = await session.seek(6, 1);
    assert.deepEqual(pixel(midpoint, 20), white);
    assert.deepEqual(pixel(midpoint, 28), black);

    // Break the later segment while the accepted playhead is in the earlier one.
    replace(authored.replace('M4 4H52V20H4Z', 'M4 4Q28 4 52 4V20H4Z'));
    const rejected = await session.editor({op: 'reload', revision});
    assert.match(rejected.error?.message ?? '', /continuous path keys need matching command structure/);
    assert.equal(session.document.revision, revision);
    assert.equal(digest((await session.seek(6, 2)).rgba), digest(midpoint.rgba));

    replace(authored.replace('M4 4H36V20H4Z', 'M4 4H52V20H4Z'));
    const repaired = await session.editor({op: 'reload', revision});
    assert.ok(repaired.transition, JSON.stringify(repaired.error));
    const {parked} = repaired.transition;
    assert.ok(parked.revision > revision);
    assert.equal(parked.frame, 6);
    assert.deepEqual(pixel(parked, 28), white);
    assert.deepEqual(pixel(parked, 36), black);
    await session.seek(0, 3);
    assert.equal(digest((await session.seek(6, 4)).rgba), digest(parked.rgba));
  } finally {
    await session.close();
  }
}

async function checkPictureTargets() {
  const project = join(temp, 'targets');
  mkdirSync(project);
  writeFileSync(join(project, 'composition.timeline'),
    'composition fps 24/1 size 640x360\n[0,24) V1 picture.nothing\n');
  const source = join(project, 'picture.nothing');
  const authored = '<scene background="#eeebdeff">' +
    '<shape><rect anchor-u="0" anchor-v="0" offset-x="24" offset-y="24" width="96" height="72"/>' +
    '<fill><paint><solid color="#426ab8ff"/></paint></fill></shape></scene>';
  writeFileSync(source, authored);
  const target = (generation, width, height) => ({
    pictureTargetGeneration: generation,
    pictureTarget: {kind: 'fit', width, height},
  });
  const fitA = (generation) => target(generation, 319, 180);
  const fitB = (generation) => target(generation, 401, 300);
  const native = (generation) => ({pictureTargetGeneration: generation, pictureTarget: {kind: 'native'}});
  const check = (picture, frame, generation, size) => {
    assert.ok(picture);
    assert.equal(picture.frame, frame);
    assert.equal(picture.pictureTargetGeneration, generation);
    assert.deepEqual([picture.width, picture.height], size);
    assert.equal(picture.rgba.length, size[0] * size[1] * 4);
    return picture;
  };
  const sizeA = [319, 179], sizeB = [401, 226], nativeSize = [640, 360];
  const session = await NativeSession.open(bin, project, undefined, {editor: true});
  try {
    const revision = session.document.revision;
    const a = check(await session.seek(5, 1, false, fitA(1)), 5, 1, sizeA);
    const pixel = (x, y) => Array.from(a.rgba.subarray((y * a.width + x) * 4, (y * a.width + x) * 4 + 4));
    assert.deepEqual(pixel(20, 20), [0x42, 0x6a, 0xb8, 255]);
    assert.deepEqual(pixel(7, 20), [0xee, 0xeb, 0xde, 255]);
    check(await session.setPictureTarget(fitB(2)), 5, 2, sizeB);
    const a2 = check(await session.setPictureTarget(fitA(3)), 5, 3, sizeA);
    assert.equal(digest(a2.rgba), digest(a.rgba));
    await assert.rejects(session.setPictureTarget(fitB(2)), /stale picture target generation/);
    await assert.rejects(session.setPictureTarget(target(4, 0, 10)));
    assert.equal((await session.seek(5, 2)).pictureTargetGeneration, 3);

    check(await session.seek(9, 3, true), 9, 3, sizeA);
    check(await session.setPictureTarget(fitB(4)), 9, 4, sizeB);
    const state = () => session.editor({op: 'getState'}).then(reply => reply.result);
    assert.equal((await state()).frame, 5);
    const accepted = check(await session.seek(5, 4), 5, 4, sizeB);
    const occurrence = session.document.snapshot.placements.find(place => place.track === 'V1').path;
    const edit = async command => {
      const reply = await session.editor({revision, ...command});
      assert.equal(reply.error, undefined, JSON.stringify(reply.error));
      return reply;
    };
    await edit({op: 'select', target: {kind: 'layer', occurrence, layers: [0]}});
    assert.ok((await edit({op: 'beginTransform', frame: 5, point: [120, 96]})).result.transform);
    const {gesture, sequence} = (await edit({op: 'updateTransform', point: [160, 130]})).result.state.transform;
    assert.ok(sequence > 0);
    const preview = check(await session.editorPreview(revision, 5, gesture, 0), 5, 4, sizeB);
    assert.notEqual(digest(preview.rgba), digest(accepted.rgba));
    const prior = session.editorPreview(revision, 5, gesture, sequence);
    check(await session.setPictureTarget(fitA(5)), 5, 5, sizeA);
    assert.equal(await prior, null);
    const resized = check(await session.editorPreview(revision, 5, gesture, 0), 5, 5, sizeA);
    assert.equal(resized.sequence, sequence);
    assert.notEqual(digest(resized.rgba), digest(a.rgba));
    await edit({op: 'cancelTransform'});
    assert.equal(await session.editorPreview(revision, 5, gesture, 0), null);
    const restored = check(await session.seek(5, 5), 5, 5, sizeA);
    assert.equal(digest(restored.rgba), digest(a.rgba));
    assert.equal((await state()).frame, 5);
    assert.equal(session.document.revision, revision);

    assert.ok((await edit({op: 'beginTransform', frame: 5, point: [120, 96]})).result.transform);
    await edit({op: 'updateTransform', point: [160, 130]});
    const commit = await edit({op: 'finishTransform'});
    assert.ok(commit.transition);
    const committed = check(commit.transition.parked, 5, 5, sizeA);
    assert.equal(committed.revision, revision + 1);
    assert.equal(digest(committed.rgba), digest(resized.rgba));

    await session.play(5, 6);
    const beforeResize = check(await waitForPicture(session, 6), 5, 5, sizeA);
    assert.equal(await session.setPictureTarget(fitB(6)), null);
    assert.equal((await session.next(6)).picture, null);
    await session.presented(beforeResize.frame, 6);
    const start = check(await waitForPicture(session, 6), 5, 6, sizeB);
    await session.presented(start.frame, 6);
    const running = await waitForPicture(session, 6);
    assert.ok(running.frame > start.frame);
    assert.equal(await session.setPictureTarget(fitA(7)), null);
    await session.presented(running.frame, 6);
    const continued = await waitForPicture(session, 6);
    check(continued, continued.frame, 7, sizeA);
    assert.ok(continued.frame >= start.frame);
    await session.presented(continued.frame, 6);
    await session.pause(7);

    const beforeReload = session.document.revision;
    writeFileSync(source, authored.replace('#eeebdeff', '#d4e2ffff'));
    const reloaded = await session.editor({op: 'reload', revision: beforeReload});
    assert.ok(reloaded.transition, JSON.stringify(reloaded.error));
    const parked = check(reloaded.transition.parked, continued.frame, 7, sizeA);
    assert.ok(parked.revision > beforeReload);
    assert.equal((await state()).frame, continued.frame);

    const reference = join(temp, 'export-from-cli.mp4');
    const fromHost = join(temp, 'export-from-fitted-host.mp4');
    const referenceReport = JSON.parse(execFileSync(cli, ['export', project, '--out', reference], {encoding: 'utf8'}));
    await session.startExport(fromHost);
    const resizedWhileExporting = session.setPictureTarget(native(8));
    const deadline = Date.now() + 15_000;
    let exported;
    do {
      exported = await session.exportStatus();
      if (exported.state === 'completed') break;
      assert.equal(exported.state, 'running', JSON.stringify(exported));
      await delay(10);
    } while (Date.now() < deadline);
    assert.equal(exported.state, 'completed');
    assert.equal(exported.report.rgba_sha256, referenceReport.rgba_sha256);
    const decode = file => execFileSync('ffmpeg', ['-v', 'error', '-i', file, '-frames:v', '1',
      '-pix_fmt', 'rgba', '-f', 'rawvideo', 'pipe:1'], {maxBuffer: 4 * 1024 * 1024});
    assert.equal(digest(decode(fromHost)), digest(decode(reference)));
    check(await resizedWhileExporting, continued.frame, 8, nativeSize);

    const last = session.document.snapshot.duration - 1;
    await session.play(last, 8);
    check(await waitForPicture(session, 8), last, 8, nativeSize);
    await session.presented(last, 8);
    await delay(100);
    assert.equal(await session.setPictureTarget(fitB(9)), null);
    check(await waitForPicture(session, 8), last, 9, sizeB);
    await session.presented(last, 8);
    await session.pause(9);

    check(await session.seek(5, 10), 5, 9, sizeB);
    check(await session.seek(9, 11, true), 9, 9, sizeB);
    await session.clearSkim(10);
    check(await session.setPictureTarget(fitA(10)), 9, 10, sizeA);
    await assert.rejects(session.seek(session.document.snapshot.duration, 12, true), /outside project/);
    await session.clearSkim(12);
    check(await session.setPictureTarget(fitB(11)), 5, 11, sizeB);
    assert.equal((await state()).frame, 5);
    console.log('Checked fitted seeks, A/B/A, active preview, playback and native export parity');
  } finally {
    await session.close();
  }
}

/** Send a command for the open revision, which must accept it. */
async function take(session, command) {
  const reply = await session.editor({revision: session.document.revision, ...command});
  assert.equal(reply.error, undefined, JSON.stringify(reply.error));
  return reply;
}

/** A layer that moves without a drag, as with an arrow key, leaves a session that goes on. */
async function checkNudges() {
  const project = join(temp, 'nudges');
  mkdirSync(project);
  const source = join(project, 'box.nothing');
  writeFileSync(join(project, 'composition.timeline'), 'composition fps 24/1 size 160x96\n[0,24) V1 box.nothing\n');
  writeFileSync(source, `<scene background="#102030ff"><shape translate-x="40" translate-y="40"><rect width="32" height="20"/>
    <fill><paint><solid color="#ffc070ff"/></paint></fill></shape></scene>`);
  const session = await NativeSession.open(bin, project, undefined, {editor: true});
  try {
    const layer = {occurrence: session.document.snapshot.placements[0].path, layers: [0]};
    const edit = command => take(session, command);
    const place = () => /translate-x="(.*?)"/.exec(readFileSync(source, 'utf8'))[1];
    await edit({op: 'select', target: {kind: 'layer', ...layer}});
    for (const [command, expected] of [
      [{op: 'nudgeSelection', frame: 0, delta: [1, 0]}, '41'],
      [{op: 'transformLayer', frame: 0, layer, matrix: [[1, 0, 5], [0, 1, 0]]}, '46'],
    ]) {
      const {result, transition} = await edit(command);
      assert.deepEqual(result.transformValues.map(moved => moved.layer), [layer]);
      assert.equal(place(), expected);
      assert.equal(transition.parked.revision, session.document.revision);
    }
    const shown = await session.seek(0, 1);
    assert.equal(shown.revision, session.document.revision);
    // The left edge of the box, which stands around its middle.
    const edge = (40 * shown.width + 46 - 16) * 4;
    assert.deepEqual([...shown.rgba.subarray(edge - 4, edge + 4)], [0x10, 0x20, 0x30, 255, 0xff, 0xc0, 0x70, 255]);
    await edit({op: 'undo'});
    await edit({op: 'undo'});
    assert.equal(place(), '40');
  } finally {
    await session.close();
  }
  console.log('Checked moves without a drag');
}

/**
 * A Mac writes a soft line break as U+2028. It may stand in a text, a marker and the name of a file.
 * A program can also hand over a text with half an emoji.
 */
async function checkUnusualCharacters() {
  const project = join(temp, 'unusual-characters'), copy = 'Two\u2028soft\u2029lines';
  mkdirSync(project);
  const source = join(project, 'title.nothing');
  writeFileSync(join(project, 'composition.timeline'),
    `composition fps 24/1 size 160x96\nmarker 7 at 3f "${copy}"\n[0,24) V1 title.nothing\n`);
  writeFileSync(join(project, `${copy}.nothing`), '<scene/>');
  writeFileSync(source, `<scene><shape translate-x="8" translate-y="40"><text font-family="Sans" font-size="16">Hello</text>
    <fill><paint><solid color="#ffc070ff"/></paint></fill></shape></scene>`);
  const session = await NativeSession.open(bin, project, undefined, {editor: true});
  try {
    const layer = {occurrence: session.document.snapshot.placements[0].path, layers: [0]};
    const ask = async command => (await take(session, command)).result;
    assert.ok(JSON.stringify(await ask({op: 'inspect'})).includes(copy));
    assert.ok(JSON.stringify(await ask({op: 'listMedia'})).includes(copy));
    await ask({op: 'setProperty', frame: 0, layer, property: 'copy', value: copy});
    assert.ok(readFileSync(source, 'utf8').includes(`>${copy}</text>`));
    const {layers: [{properties}]} = await ask({op: 'properties', frame: 0, layer});
    assert.equal(properties.find(({name}) => name === 'copy').value, copy);
    await ask({op: 'setProperty', frame: 0, layer, property: 'copy', value: 'Half \uD83D'});
    assert.ok(readFileSync(source, 'utf8').includes('>Half \uFFFD</text>'));
    assert.equal((await session.seek(0, 1)).revision, session.document.revision);
  } finally {
    await session.close();
  }
  console.log('Checked soft line breaks and half a character');
}

/** The film shows a composition twice, the second time only its first half. That cuts off the end of a row. */
async function checkHiddenTrim() {
  const project = join(temp, 'hidden-trim'), inner = join(project, 'inner'), index = join(inner, 'composition.timeline');
  mkdirSync(inner, {recursive: true});
  writeFileSync(join(project, 'composition.timeline'),
    'composition fps 24/1 size 160x96\n[0,24) V1 inner\n[24,36) V1 inner\n');
  writeFileSync(index, 'composition fps 24/1 size 160x96\n[0,24) V1 box.nothing\n[4,16) V2 box.nothing\n');
  writeFileSync(join(inner, 'box.nothing'), `<scene background="#102030ff"><shape translate-x="40" translate-y="40">
    <rect width="32" height="20"/><fill><paint><solid color="#ffc070ff"/></paint></fill></shape></scene>`);
  const session = await NativeSession.open(bin, project, undefined, {editor: true});
  try {
    await take(session, {op: 'beginPlacementMove', occurrence: 'V1:inner@0/V2:box.nothing@4', edge: 'end', mode: 'trim'});
    const {transition} = await take(session, {op: 'updatePlacementMove', end: 20});
    assert.deepEqual(transition.change.timeline.thumbnails.map(({path}) => path),
      ['V1:inner@0', 'V1:inner@0/V2:box.nothing@4']);
    await take(session, {op: 'finishPlacementMove'});
    assert.match(readFileSync(index, 'utf8'), /^\[4,20\) V2/m);
    assert.equal((await session.seek(30, 1)).revision, session.document.revision);
  } finally {
    await session.close();
  }
  console.log('Checked a trim that a use cuts off');
}

/** Where a client permits drafts, only pictures on the way are drafts. The one that stays is finished. */
async function checkDrafts() {
  const project = join(temp, 'drafts');
  mkdirSync(project);
  writeFileSync(join(project, 'composition.timeline'), 'composition fps 24/1 size 160x96\n[0,24) V1 disc.nothing\n');
  writeFileSync(join(project, 'disc.nothing'), `<scene frame-rate="24" background="#102030ff">
    <shape translate-y="46.6"><ellipse rx="30.5" ry="28.5"/><fill><paint><solid color="#ffc070ff"/></paint></fill>
      <animate attributeName="translate-x">
        <key frame="0" value="40.3" ease="linear"/><key frame="24" value="110.9"/>
      </animate></shape></scene>`);
  const session = await NativeSession.open(bin, project, undefined, {editor: true});
  const shown = (picture, frame, fidelity) => {
    assert.deepEqual([picture.frame, picture.render.fidelity], [frame, fidelity]);
    return digest(picture.rgba);
  };
  const native = generation => ({pictureTargetGeneration: generation, pictureTarget: {kind: 'native'}});
  try {
    const {revision} = session.document;
    const scrubbed = shown(await session.seek(3, 1, false, native(1), true), 3, 'draft');
    const finished = shown(await session.seek(3, 2), 3, 'raster');
    assert.notEqual(scrubbed, finished);
    assert.equal(shown(await session.seek(3, 3, false, undefined, true), 3, 'raster'), finished);
    shown(await session.seek(7, 4, true, undefined, true), 7, 'draft');
    shown(await session.seek(7, 5, true), 7, 'raster');
    await session.clearSkim(6);

    const edit = async command => {
      const reply = await session.editor({revision, ...command});
      assert.equal(reply.error, undefined, JSON.stringify(reply.error));
      return reply.result;
    };
    const {transform: {gesture}} = await edit({op: 'beginTransform', frame: 3, point: [48, 46]});
    const move = async x => (await edit({op: 'updateTransform', point: [x, 46]})).state.transform.sequence;
    const first = await move(52);
    await session.editorPreview(revision, 3, gesture, first - 1, false, true);
    const sequence = await move(57.5);
    const preview = draft => session.editorPreview(revision, 3, gesture, sequence - 1, false, draft);
    const dragged = shown(await preview(true), 3, 'draft');
    assert.notEqual(shown(await preview(false), 3, 'raster'), dragged);
    await edit({op: 'cancelTransform'});

    await session.play(10, 7, undefined, undefined, true);
    shown(await waitForPicture(session, 7), 10, 'draft');
    await session.pause(8);
    shown(await session.seek(10, 9), 10, 'raster');
    await session.play(12, 10);
    shown(await waitForPicture(session, 10), 12, 'raster');
    await session.pause(11);
    // Dragging the playhead there again finds the picture that playback finished.
    shown(await session.seek(12, 12, false, undefined, true), 12, 'raster');
    assert.equal(shown(await session.seek(3, 13), 3, 'raster'), finished);
    console.log('Checked drafts and finished pictures while scrubbing, hovering, dragging and playing');
  } finally {
    await session.close();
  }
}

async function checkFractionalSpatialTarget() {
  const directory = join(temp, 'fractional-spatial');
  mkdirSync(directory);
  copyFileSync(join(root, 'fixtures/usd/enamels.usda'), join(directory, 'enamels.usda'));
  const project = join(directory, 'main.nothing');
  const changeViewport = (width, height) => writeFileSync(project,
    `<scene xmlns:spatial="https://nothing.graphics/ns/spatial-trial"
            width="${width}" height="${height}" frame-rate="24" meters-per-unit="1" camera="close">
      <camera id="close" projection="perspective" focal-length-mm="57" sensor-width-mm="36"
              position-x="3.35" position-y="-3.55" position-z="4.9" rotate-x="29.44" rotate-y="34.36"/>
      <spatial:studio samples="1">
        <spatial:mesh href="enamels.usda" prim="/Swatch"/>
        <spatial:rect-light center="-3.3 -5.4 3.1" aim="0 -0.2 0" size="4 2"
                       intensity="12" color="#FFEDDDFF"/>
      </spatial:studio>
    </scene>`);
  changeViewport(95.5, 63.5);
  let session;
  try {
    session = await NativeSession.open(bin, project);
  } catch (error) {
    if (!String(error).includes('mesh import requires an OpenUSD SDK')) throw error;
    console.log('Skipped fractional spatial studio checks because this build has no OpenUSD SDK');
    return;
  }
  try {
    const viewport = new PreviewViewport(session.document.size);
    viewport.resize([32, 24], 1);
    const selectedTarget = () => viewport.targetForDocument(session.document.nativePictureOnly);
    assert.equal(session.document.nativePictureOnly, true);
    assert.deepEqual(viewport.pictureTarget, {kind: 'fit', width: 32, height: 21});
    assert.deepEqual(selectedTarget(), {kind: 'native'});
    const initial = await session.seek(0, 1, false, {
      pictureTarget: selectedTarget(), pictureTargetGeneration: 1,
    });
    assert.deepEqual([initial.width, initial.height], [96, 64]);
    assert.equal(initial.pictureTargetGeneration, 1);

    for (const zoom of [2, 0.25]) {
      viewport.zoomTo(zoom);
      assert.deepEqual(selectedTarget(), {kind: 'native'});
    }
    const fit = viewport.pictureTarget;
    assert.deepEqual(fit, {kind: 'fit', width: 24, height: 16});
    await assert.rejects(session.setPictureTarget({pictureTarget: fit, pictureTargetGeneration: 2}),
      /fractional spatial studio viewport supports only native output/);
    const retained = await session.seek(0, 2);
    assert.equal(retained.pictureTargetGeneration, 1);
    assert.equal(digest(retained.rgba), digest(initial.rgba));

    changeViewport(96, 64);
    const integer = await session.reopen();
    assert.equal(integer.nativePictureOnly, undefined);
    const fitted = await session.setPictureTarget({pictureTarget: selectedTarget(), pictureTargetGeneration: 2});
    assert.equal(fitted.pictureTargetGeneration, 2);
    assert.deepEqual([fitted.width, fitted.height], [24, 16]);

    changeViewport(97.5, 64.5);
    const reloaded = await session.reopen();
    assert.equal(reloaded.nativePictureOnly, true);
    assert.deepEqual(reloaded.size, [98, 65]);
    assert.deepEqual([reloaded.parked.width, reloaded.parked.height], reloaded.size);
    assert.equal(reloaded.parked.frame, 0);
    viewport.setPicture(reloaded.size);
    const native = await session.setPictureTarget({pictureTarget: selectedTarget(), pictureTargetGeneration: 3});
    assert.equal(native.pictureTargetGeneration, 3);
    assert.equal(digest(native.rgba), digest(reloaded.parked.rgba));
    console.log('Checked fractional spatial native selection, fit refusal and reload fallback');
  } finally {
    await session.close();
  }
}

async function checkReplacedFootage() {
  const project = join(temp, 'footage');
  mkdirSync(project);
  writeFileSync(join(project, 'composition.timeline'),
    'composition fps 24/1 size 32x32\n[0,24) V1 original.mp4\n');
  const original = join(project, 'original.mp4');
  const replacement = join(project, 'replacement.mp4');
  for (const [path, color] of [[original, 'red'], [replacement, 'blue']]) {
    execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i', `color=${color}:s=32x32:r=24:d=1`,
      '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-color_range', 'tv',
      '-x264-params', 'colorprim=bt709:transfer=bt709:colormatrix=bt709', path]);
  }
  const session = await NativeSession.open(bin, project);
  try {
    const parked = await session.seek(3, 1);
    const skimmed = await session.seek(5, 2, true);
    renameSync(replacement, original);
    assert.deepEqual(await session.seek(3, 3, true), {...parked, generation: 3});
    assert.deepEqual(await session.seek(5, 4), {...skimmed, generation: 4});
    await assert.rejects(session.seek(15, 5, true), /movie changed after indexing/);
    const accepted = await session.reopen(15);
    const updated = await session.seek(16, 6, true);
    assert.equal(updated.revision, accepted.parked.revision);
    assert.notEqual(digest(updated.rgba), digest(parked.rgba));
    assert.equal(digest(updated.rgba), digest(accepted.parked.rgba));
  } finally {
    await session.close();
  }
}

async function checkShaders() {
  mkdirSync(join(temp, 'shaders'));
  const project = realpathSync(join(temp, 'shaders'));
  writeFileSync(join(project, 'composition.timeline'),
    'composition fps 24/1 size 32x32\n[0,4) V1 plain.nothing\n[4,8) V1 shaded.nothing\n');
  const scene = filter => `<scene width="32" height="32"><shape><rect width="100" height="100"/>
    <fill><paint><solid color="#FF0000FF"/></paint></fill>${filter}</shape></scene>`;
  writeFileSync(join(project, 'plain.nothing'), scene(''));
  writeFileSync(join(project, 'shaded.nothing'), scene('<filter><shader href="green.wgsl"/></filter>'));
  const file = join(project, 'green.wgsl');
  writeFileSync(file, 'fn effect(p: vec2f, color: vec4f) -> vec4f {\n  return vec4f(0.0, 1.0, 0.0, 1.0);\n}\n');
  const color = ({rgba}) => Array.from(rgba.subarray(0, 4));
  const red = [255, 0, 0, 255], green = [0, 255, 0, 255];
  const refused = ({message, diagnostics}) => {
    assert.match(message, /green\.wgsl/);
    assert.deepEqual(diagnostics.map(({code, source}) => [code, source?.file]), [['shader_refused', file]]);
    return true;
  };
  for (const editor of [false, true]) {
    const session = await NativeSession.open(bin, project, undefined, {editor});
    try {
      assert.deepEqual(session.document.shaders, {files: [file], allowed: false});
      assert.deepEqual(await session.refusedShaders, [file]);
      assert.deepEqual(color(await session.seek(0, 1)), red);
      await assert.rejects(session.seek(4, 2), refused);
      const movie = join(temp, `refused-${editor}.mp4`);
      await session.startExport(movie);
      const status = await waitUntil(() => session.exportStatus(), ({state}) => state !== 'running', 'The export did not end');
      assert.equal(status.state, 'failed', JSON.stringify(status));
      assert.match(status.error, /green\.wgsl/);
      assert.equal(existsSync(movie), false);

      // Consent makes a revision of its own, which is loaded like any other.
      const changed = new Promise(resolve => session.onProjectChange(resolve));
      await session.allowShaders();
      await changed;
      await assert.rejects(session.seek(4, 3), refused);
      if (editor) {
        const reply = await session.editor({op: 'reload', revision: session.document.revision});
        assert.ok(reply.transition, JSON.stringify(reply.error));
      } else {
        await session.reopen(4);
      }
      assert.deepEqual(session.document.shaders, {files: [file], allowed: true});
      assert.deepEqual(color(await session.seek(4, 4)), green);
    } finally {
      await session.close();
    }
  }
  const session = await NativeSession.open(bin, project, undefined, {allowShaders: true});
  try {
    assert.deepEqual(color(await session.seek(4, 1)), green);
  } finally {
    await session.close();
  }
  const still = (name, ...flags) => {
    const out = join(temp, name);
    const run = spawnSync(cli, ['thumbnail', project, '--frame', '4', '--width', '32', '--out', out, ...flags], {encoding: 'utf8'});
    return {written: existsSync(out), text: run.stdout + run.stderr};
  };
  const without = still('refused.png');
  assert.equal(without.written, false);
  assert.match(without.text, /green\.wgsl[^]*--allow-shaders/);
  assert.equal(still('allowed.png', '--allow-shaders').written, true);
  console.log('Checked that the shaders of a project run only with consent');
}

function playbackCommands(exchange) {
  const send = async command => {
    const [reply] = await exchange(command);
    assert.equal(reply.ok, true, JSON.stringify(reply));
    return reply;
  };
  const next = async generation => {
    const sample = await send({op: 'next', generation});
    assert.equal(sample.generation, generation);
    if (sample.playing !== false) assert.equal(sample.ended, undefined);
    return sample;
  };
  return {
    send, next,
    async play(frame, generation) {
      assert.equal((await send({op: 'play', frame, generation})).playing, true);
    },
    async setLoopPlayback(enabled) {
      const reply = await send({op: 'setloopplayback', enabled});
      assert.equal(reply.loopPlayback, enabled);
      assert.equal(reply.bytes, 0);
    },
    async picture(generation, frame) {
      const sample = await waitUntil(async () => {
        const sample = await next(generation);
        if (sample.bytes === 0) assert.equal(sample.playing, true, 'Playback stopped before its next picture');
        return sample;
      }, ({bytes}) => bytes > 0, `Native playback did not deliver frame ${frame}`);
      assert.equal(sample.frame, frame);
      return sample;
    },
    async presented({frame, generation, pictureTargetGeneration}) {
      await send({op: 'presented', frame, generation, pictureTargetGeneration});
    },
    async stopped(generation, ended = false) {
      const stopped = await waitUntil(async () => {
        const sample = await next(generation);
        assert.equal(sample.bytes, 0, 'Playback supplied a picture after its final frame');
        return sample;
      }, ({playing}) => playing === false, 'Native playback did not stop');
      assert.equal(stopped.ended, ended ? true : undefined);
    },
  };
}

async function checkLoopPlayback() {
  const project = join(temp, 'loop-playback');
  mkdirSync(project);
  const index = join(project, 'composition.timeline');
  const scene = join(project, 'picture.nothing');
  const header = 'composition fps 8/1 size 32x32\n';
  writeFileSync(index, header + '[0,2) V1 picture.nothing\n[0,1) A1 bed.wav\n');
  writeFileSync(scene, '<scene background="#eeebdeff"/>');
  copyFileSync(join(temp, 'bed.wav'), join(project, 'bed.wav'));

  await withAudioHost(project, 'dummy', async (exchange, revision, inspection) => {
    assert.equal(inspection.supportsLoopPlayback, true);
    assert.equal(inspection.snapshot.duration, 2);
    const {send, next, play, setLoopPlayback, picture, presented, stopped} = playbackCommands(exchange);
    const editorState = async () => (await send({op: 'editor', command: {op: 'getState'}})).result;
    const levels = async () => (await send({op: 'audiolevels'})).peaks;
    const held = async generation => {
      const {bytes, playing} = await next(generation);
      assert.deepEqual({bytes, playing}, {bytes: 0, playing: true});
    };

    // The final picture must be acknowledged before playback can complete once.
    await play(1, 1);
    const finalPicture = await picture(1, 1);
    await held(1);
    await presented(finalPicture);
    await stopped(1, true);
    await stopped(1);
    assert.equal((await editorState()).frame, 1);

    // A live setting takes effect with the final picture still outstanding.
    await play(1, 2);
    const tail = await picture(2, 1);
    await setLoopPlayback(true);
    await setLoopPlayback(true);
    await held(2);
    await presented(tail);
    const wrapped = await picture(2, 0);
    await setLoopPlayback(false);
    // Only frame zero has audio. Wait several callback periods while it is held.
    await delay(100);
    await held(2);
    assert.deepEqual(await levels(), [0, 0]);
    assert.equal((await editorState()).frame, 1);
    await presented(wrapped);
    assert.equal((await editorState()).frame, 0);
    await waitUntil(levels, ([left]) => left > 0.1, 'Wrapped audio did not start after presentation');
    await presented(await picture(2, 1));
    await stopped(2, true);

    await setLoopPlayback(true);
    await play(1, 3);
    const unloopedTail = await picture(3, 1);
    await setLoopPlayback(false);
    await presented(unloopedTail);
    await stopped(3, true);

    // Replacing the accepted picture revision preserves the session setting.
    await setLoopPlayback(true);
    writeFileSync(scene, '<scene background="#126547ff"/>');
    const reloaded = await send({op: 'editor', command: {op: 'reload', revision}});
    assert.ok(reloaded.revision > revision);
    await play(1, 4);
    await presented(await picture(4, 1));
    const oldTarget = await picture(4, 0);
    assert.equal(oldTarget.revision, reloaded.revision);
    const {bytes, playing} = await send({op: 'picturetarget',
      pictureTarget: {kind: 'fit', width: 16, height: 16}, pictureTargetGeneration: 1});
    assert.deepEqual({bytes, playing}, {bytes: 0, playing: true});
    await held(4);
    await presented(oldTarget);
    const fitted = await picture(4, 0);
    assert.deepEqual([fitted.width, fitted.height, fitted.pictureTargetGeneration], [16, 16, 1]);
    assert.equal((await editorState()).frame, 1);

    // Pause wins over a wrapped picture that has still to be presented.
    assert.equal((await send({op: 'pause', generation: 5})).playing, false);
    const [ack, pull] = await exchange({op: 'presented', frame: fitted.frame, generation: 4},
      {op: 'next', generation: 4});
    assert.equal(ack.ok, false);
    assert.equal(pull.ok, false);
    await stopped(5);
    assert.equal((await editorState()).frame, 1);
    assert.deepEqual(await levels(), [0, 0]);

    await play(0, 6);
    await presented(await picture(6, 0));
    await presented(await picture(6, 1));
    await picture(6, 0);
    const [outgoingPeak] = await levels();
    assert.ok(outgoingPeak > 0.1, 'The wrap discarded the previous pass’s unread audio peaks');
    assert.equal((await send({op: 'pause', generation: 7})).playing, false);

    // Export can park the transport after the last picture without completing the run.
    await setLoopPlayback(false);
    await play(1, 8);
    await presented(await picture(8, 1));
    await send({op: 'export', path: join(temp, 'interrupted-playback.mp4')});
    await stopped(8);
    const exported = () => waitUntil(async () => (await send({op: 'exportstatus'})).status,
      ({state}) => state === 'completed', 'The export did not finish');
    await exported();

    // The picture that was sent last can still be acknowledged, and a seek works.
    await play(0, 9);
    const {frame} = await picture(9, 0);
    const [exporting, late, replay, parked] = await exchange(
      {op: 'export', path: join(temp, 'late-acknowledgement.mp4')},
      {op: 'presented', frame, generation: 9},
      {op: 'play', frame, generation: 10},
      {op: 'seek', frame: 1, generation: 10});
    assert.deepEqual([exporting, late, replay, parked].map(({ok}) => ok), [true, true, false, true]);
    assert.equal(replay.error, 'export in progress');
    assert.equal(parked.frame, 1);
    assert.equal((await editorState()).frame, 1);
    await exported();

    // An export can start before a seek has its picture.
    const [sought, overtaking] = await exchange(
      {op: 'seek', frame: 0, generation: 11, pictureTarget: {kind: 'fit', width: 24, height: 24}, pictureTargetGeneration: 2},
      {op: 'export', path: join(temp, 'overtaken-seek.mp4')});
    assert.equal(overtaking.ok, true);
    assert.deepEqual([sought.ok, sought.frame, sought.width, sought.height], [true, 0, 24, 24], sought.error);
    await exported();
  });

  writeFileSync(index, header + '[0,1) V1 picture.nothing\n');
  await withAudioHost(project, 'dummy', async (exchange, _revision, inspection) => {
    assert.equal(inspection.supportsLoopPlayback, true);
    assert.equal(inspection.supportsAddressedHover, undefined);
    assert.equal(inspection.snapshot.duration, 1);
    const {play, setLoopPlayback, picture, presented, stopped} = playbackCommands(exchange);
    await play(0, 1);
    await presented(await picture(1, 0));
    await stopped(1, true);

    await setLoopPlayback(true);
    await play(0, 2);
    await presented(await picture(2, 0));
    await presented(await picture(2, 0));
    const thirdPass = await picture(2, 0);
    await setLoopPlayback(false);
    await presented(thirdPass);
    await stopped(2, true);
  }, {editable: false});
  console.log('Checked native loop playback, completion, presentation and audio gating, reload and interruptions');
}

/** Playback shows drafts. When an export ends it, the finished picture follows. */
async function checkExportDuringPlayback() {
  const project = join(temp, 'export-during-playback');
  mkdirSync(project);
  writeFileSync(join(project, 'composition.timeline'), 'composition fps 24/1 size 64x64\n[0,96) V1 disc.nothing\n');
  writeFileSync(join(project, 'disc.nothing'), `<scene frame-rate="24" background="#102030ff">
    <shape translate-y="30.6"><ellipse rx="20.5" ry="18.5"/><fill><paint><solid color="#ffc070ff"/></paint></fill>
      <animate attributeName="translate-x">
        <key frame="0" value="0.3" ease="linear"/><key frame="96" value="60.9"/>
      </animate></shape></scene>`);
  const session = await NativeSession.open(bin, project);
  const errors = [];
  let shown;
  const player = new PreviewController(session, session.document,
    {picture() {}, playback() {}, error(error) { errors.push(error.message); }},
    picture => { shown = picture; }, () => delay(8));
  try {
    for (const [start, pauses] of [[2, false], [40, true]]) {
      const playing = player.play(start);
      await waitUntil(() => shown, picture => picture?.frame > start + 1, 'Playback did not start');
      assert.equal(shown.render.fidelity, 'draft');
      if (pauses) player.pause();
      await session.startExport(join(temp, `export-during-playback-${pauses}.mp4`));
      await playing;
      await waitUntil(() => session.exportStatus(), ({state}) => state === 'completed', 'The export did not finish');
      await waitUntil(() => shown, ({render}) => render.fidelity !== 'draft', 'The export left a draft on the screen');
      assert.deepEqual(errors, []);
    }
  } finally {
    await player.dispose();
    await session.close();
  }
  console.log('Checked the finished picture after an export that ends playback');
}

try {
  const missingPipe = spawnSync(bin, ['--home-preview'], {encoding: 'utf8', timeout: 5000});
  assert.equal(missingPipe.status, 1, missingPipe.error?.message ?? missingPipe.stderr);
  const diagnosticLines = missingPipe.stderr.split(/\r?\n/);
  assert(diagnosticLines.includes('Error: nothing-host expects an inherited binary pipe on descriptor 3'), missingPipe.stderr);

  writeFileSync(join(temp, 'composition.timeline'),
    'composition fps 24/1 size 640x360\n[0,96) V1 survey.nothing\n[0,96) A1 bed.wav\n');
  writeFileSync(join(temp, 'survey.nothing'), '<scene background="#eeebdeff">' +
    '<shape><rect anchor-u="0" anchor-v="0" offset-x="24" offset-y="24" width="96" height="72"/>' +
    '<fill><paint><solid color="#426ab8ff"/></paint></fill></shape></scene>');
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i',
    'sine=frequency=440:sample_rate=48000:duration=4',
    '-af', 'pan=stereo|c0=c0|c1=0.5*c0', join(temp, 'bed.wav')]);
  await withAudioHost(temp, 'dummy', async (exchange, revision) => {
    const cue = (frame, sequence, rev = revision) => ({op: 'audition', frame, sequence, revision: rev});
    const check = ({ok, bytes, status, sequence}, expectedStatus, expectedSequence) => {
      assert.deepEqual({ok, bytes, status, sequence},
        {ok: true, bytes: 0, status: expectedStatus, sequence: expectedSequence});
    };
    const levels = async () => {
      const [reading] = await exchange({op: 'audiolevels', revision: revision + 1});
      assert.equal(reading.ok, true);
      assert.equal(reading.bytes, 0);
      return reading.peaks;
    };
    const checkStereo = async () => {
      const [left, right] = await waitUntil(levels, ([left]) => left > 0.1,
        'Native master meter did not receive the test tone');
      assert.ok(Math.abs(left / 2 - right) < 0.001, JSON.stringify([left, right]));
    };
    assert.deepEqual(await levels(), [0, 0]);
    const [parked] = await exchange({op: 'seek', frame: 5, generation: 8});
    assert.equal(parked.frame, 5);
    const [skimmed, audition] = await exchange(
      {op: 'seek', frame: 42, generation: 9, previewOnly: true},
      cue(41, 1),
    );
    assert.equal(skimmed.frame, 42);
    assert.equal(skimmed.generation, 9);
    check(audition, 'scheduled', 1);
    // The 80 ms cue can finish before the meter reads it.
    await delay(200);
    await checkStereo();
    assert.deepEqual(await levels(), [0, 0]);
    const [oldStop, stop, staleCue] = await exchange(cue(null, 0), cue(null, 2, revision + 1), cue(40, 1));
    check(oldStop, 'superseded', 0);
    check(stop, 'silent', 2);
    check(staleCue, 'superseded', 1);
    const [badRevision, badFrame, state] = await exchange(
      cue(30, 3, revision + 1), cue(100, 3), {op: 'editor', command: {op: 'getState'}},
    );
    assert.match(badRevision.error, /stale revision/);
    assert.match(badFrame.error, /outside project/);
    assert.equal(state.result.frame, 5);
    const [beforePlay, play, duringPlay, pause, afterPause] = await exchange(
      cue(12, 3), {op: 'play', frame: 42, generation: 10}, cue(44, 4),
      {op: 'pause', generation: 11}, cue(5, 5),
    );
    check(beforePlay, 'scheduled', 3);
    assert.equal(play.playing, true);
    check(duringPlay, 'silent', 4);
    assert.equal(pause.playing, false);
    check(afterPause, 'scheduled', 5);
    const generation = 12;
    const [{playing}] = await exchange({op: 'play', frame: 5, generation});
    assert.equal(playing, true);
    const picture = await waitUntil(async () => (await exchange({op: 'next', generation}))[0],
      ({bytes}) => bytes > 0, 'Native playback did not produce its opening picture');
    assert.deepEqual(await levels(), [0, 0]);
    assert.equal((await exchange({op: 'presented', frame: picture.frame, generation}))[0].ok, true);
    await checkStereo();
    await exchange({op: 'pause', generation: generation + 1});
    assert.deepEqual(await levels(), [0, 0]);
  });
  await withAudioHost(temp, 'nothing-test-unavailable', async (exchange, revision) => {
    const [audition, picture] = await exchange(
      {op: 'audition', frame: 12, sequence: 1, revision},
      {op: 'seek', frame: 12, generation: 1, previewOnly: true},
    );
    assert.equal(audition.status, 'unavailable');
    assert.equal(audition.bytes, 0);
    assert.equal(picture.frame, 12);
    assert.ok(picture.bytes > 0);
    const [levels] = await exchange({op: 'audiolevels'});
    assert.deepEqual(levels.peaks, [0, 0]);
  });
  console.log('Checked native audio audition, stereo master levels and unavailable output');
  await checkLoopPlayback();
  await compare(temp, 42);
  await checkEditableReport(temp);
  await checkPathMorphReload();
  await checkReplacedFootage();
  await checkShaders();
  await checkPictureTargets();
  await checkNudges();
  await checkUnusualCharacters();
  await checkHiddenTrim();
  await checkDrafts();
  await checkExportDuringPlayback();
  await checkFractionalSpatialTarget();
} finally {
  rmSync(temp, {recursive: true, force: true});
}
