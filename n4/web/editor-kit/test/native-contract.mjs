// Run explicitly on a machine with the native engine, Metal and FFmpeg installed.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { NativeSession } from '@n4/host-kit/client';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const bin = process.env.N4_HOST_BIN || join(root, 'target/debug/n4-host');
const cli = process.env.N4_CLI || join(root, 'target/debug/n4');
const temp = mkdtempSync(join(tmpdir(), 'n4-host-contract-'));
const digest = (bytes) => createHash('sha256').update(bytes).digest('hex');

async function compare(project, frame) {
  const session = await NativeSession.open(bin, project);
  try {
    assert.deepEqual(session.document.snapshot.fontReport, {missingFamilies: []});
    const reference = join(temp, 'ref-' + frame);
    execFileSync(cli, ['render', project, '--frames', String(frame), '--out', reference]);
    const png = readdirSync(reference).find(name => name.endsWith('.png'));
    const expected = execFileSync('ffmpeg', [
      '-v', 'error', '-i', join(reference, png), '-pix_fmt', 'rgba', '-f', 'rawvideo', 'pipe:1'
    ], { maxBuffer: 40 * 1024 * 1024 });
    const picture = await session.seek(frame, 1);
    assert.equal(picture.frame, frame);
    assert.equal(picture.rgba.byteLength, picture.width * picture.height * 4);
    assert.equal(digest(picture.rgba), digest(expected));
    {
      const burst = await Promise.allSettled(
        [frame - 2, frame + 2, frame].map((target, i) => session.seek(target, i + 2))
      );
      assert.equal(burst.at(-1).status, 'fulfilled');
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
      assert.equal(digest((await session.seek(frame, 5)).rgba), digest(expected));
      const changed = original.replace('background="#eeebdeff"', 'background="#126547ff"')
        .replace('</scene>', '<shape><text font-family="N4 Host Contract Missing Caption" font-size="12">1</text></shape></scene>');
      assert.notEqual(changed, original);
      writeFileSync(file, changed);
      const {parked} = await session.reopen(frame);
      assert.ok(session.document.revision > revision);
      const report = JSON.parse(execFileSync(cli, ['fonts', project], {encoding: 'utf8'}));
      assert.equal(report.missingFamilies[0]?.family, 'N4 Host Contract Missing Caption');
      assert.deepEqual(session.document.snapshot.fontReport, report);
      assert.equal(parked.frame, frame);
      assert.equal(parked.revision, session.document.revision);
      const updated = await session.seek(frame, 6);
      assert.equal(updated.revision, session.document.revision);
      assert.notEqual(digest(updated.rgba), digest(expected));
      assert.equal(digest(parked.rgba), digest(updated.rgba));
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
    const report = session.document.snapshot.fontReport;
    assert.equal(report.missingFamilies[0]?.family, 'N4 Host Contract Missing Caption');
    const inspect = await session.editor({op: 'inspect'});
    assert.deepEqual(inspect.result?.fontReport, report);

    const marker = await session.editor({
      op: 'addMarker', revision: session.document.revision, scope: 'root',
      span: {kind: 'point', at: {kind: 'frames', frame: 42}}, label: 'Caption',
    });
    assert.ok(marker.metadata, JSON.stringify(marker.error));
    assert.deepEqual(marker.metadata.snapshot.fontReport, report);
    assert.deepEqual(session.document.snapshot.fontReport, report);

    const occurrence = session.document.snapshot.placements.find(place => place.track === 'V1').path;
    const removal = await session.editor({
      op: 'remove', revision: session.document.revision,
      targets: [{kind: 'layer', occurrence, layers: [1]}],
    });
    assert.ok(removal.transition, JSON.stringify(removal.error));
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

try {
  writeFileSync(join(temp, 'composition.timeline'),
    'composition fps 24/1 size 640x360\n[0,96) V1 survey.nothing\n[0,96) A1 bed.wav\n');
  writeFileSync(join(temp, 'survey.nothing'), '<scene background="#eeebdeff">' +
    '<shape><rect anchor-u="0" anchor-v="0" offset-x="24" offset-y="24" width="96" height="72"/>' +
    '<fill><paint><solid color="#426ab8ff"/></paint></fill></shape></scene>');
  execFileSync('ffmpeg', ['-v', 'error', '-f', 'lavfi', '-i',
    'sine=frequency=440:sample_rate=48000:duration=4', '-ac', '2', join(temp, 'bed.wav')]);
  await compare(temp, 42);
  await checkEditableReport(temp);
} finally {
  rmSync(temp, {recursive: true, force: true});
}
