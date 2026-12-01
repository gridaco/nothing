// A film of composition folders through the sidecar: a selective reload after a
// change to a nested index, and an edit inside one use of a composition.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { cp, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { NativeSession } from '@n4/host-kit/client';

const root = fileURLToPath(new URL('../../../', import.meta.url));
const bin = process.env.N4_HOST_BIN || join(root, 'target/debug/n4-host');
const digest = picture => createHash('sha256').update(picture.rgba).digest('hex');

test('Signal Atlas reloads a rewritten nested index selectively', {timeout: 180_000}, async t => {
  const temp = await mkdtemp(join(tmpdir(), 'n4-compositions-'));
  t.after(() => rm(temp, {recursive: true, force: true}));
  const project = join(temp, 'film');
  await cp(join(root, 'examples/signal-atlas'), project, {recursive: true});
  const frames = [42, 64, 100, 140];
  async function film(session) {
    const pictures = [];
    for (const frame of frames) pictures.push(digest(await session.seek(frame)));
    return pictures;
  }
  const session = await NativeSession.open(bin, project);
  try {
    const expected = await film(session);
    const inside = digest(await session.thumbnail(100, 1, 'V1:analysis@64/V1:sounding@0'));
    assert.equal(digest(await session.thumbnail(100, 1, 'V1:analysis@64')), inside);

    // An agent rewrites the nested edit. Only the frames the analysis fills are drawn again.
    const index = join(project, 'analysis/composition.timeline');
    const rows = await readFile(index, 'utf8');
    await writeFile(index, rows.replace('V1 ../sounding', 'V1 ../survey'));
    const reloaded = await session.reopen(100);
    assert.deepEqual(reloaded.change.damage,
      {picture: {kind: 'ranges', ranges: [[64, 128]]}, audio: {kind: 'none'}});
    const after = await film(session);
    assert.equal(after[0], expected[0]);
    assert.equal(after[3], expected[3]);
    assert.notEqual(after[2], expected[2]);
    // The use lists the survey now, and its own thumbnail is drawn from it.
    assert.notEqual(digest(await session.thumbnail(100, 1, 'V1:analysis@64/V1:survey@0')), inside);
    const fresh = await NativeSession.open(bin, project);
    try { assert.deepEqual(await film(fresh), after); } finally { await fresh.close(); }
  } finally {
    await session.close();
  }
});

test('an edit inside one use of a composition is written to its index and shows in the other use', {timeout: 60_000}, async t => {
  const film = await mkdtemp(join(tmpdir(), 'n4-compositions-'));
  t.after(() => rm(film, {recursive: true, force: true}));
  const header = 'composition fps 24/1 size 64x36\n';
  const root = header + '[0,30) V1 act\n[30,45) V1 act in 10\n[45,50) V1 plate\n';
  const act = header + '[0,10) V1 opening\n[5,15) V2 badge\n[10,30) V1 moving\n';
  await mkdir(join(film, 'act'));
  await writeFile(join(film, 'composition.timeline'), root);
  await writeFile(join(film, 'plate.xml'), '<sequence background="#000000"/>');
  await writeFile(join(film, 'act/composition.timeline'), act);
  await writeFile(join(film, 'act/opening.xml'), '<sequence background="#301010"/>');
  await writeFile(join(film, 'act/moving.xml'), '<sequence background="#102030"/>');
  await writeFile(join(film, 'act/badge.xml'),
    '<sequence><rect x="12" y="8" width="22" height="12" fill="#00ff00"/></sequence>');
  const pixel = picture => {
    const offset = (10 * picture.width + 16) * 4;
    return [...picture.rgba.subarray(offset, offset + 4)];
  };
  const green = [0, 255, 0, 255];
  const session = await NativeSession.open(bin, film, undefined, {editor: true});
  async function editor(command) {
    const response = await session.editor(command);
    assert.ok(!response.error, JSON.stringify(response));
    return response;
  }
  try {
    assert.equal(session.document.editable, true);
    const inspection = (await editor({op: 'inspect'})).result;
    assert.equal(inspection.definitions.act.duration, 30);
    assert.deepEqual(inspection.definitions.act.rows.map(row => row.path),
      ['V1:opening@0', 'V2:badge@5', 'V1:moving@10']);
    // The badge shows on act frames 5 to 14: film frames 5 to 14, and 30 to 34 in the window.
    assert.deepEqual(pixel(await session.seek(6, 1)), green);
    assert.deepEqual(pixel(await session.seek(32, 2)), green);
    assert.notDeepEqual(pixel(await session.seek(36, 3)), green);
    // Both uses show act frame 12 here, so their own thumbnails are one picture.
    assert.equal(digest(await session.thumbnail(32, 1, 'V1:act@30')), digest(await session.thumbnail(12, 1, 'V1:act@0')));

    const entered = await editor({op: 'enterScope', revision: 0, scope: 'V1:act@30'});
    assert.deepEqual(entered.result.tracks.find(track => track.track === 'V2'),
      {scope: 'V1:act@30', track: 'V2', enabled: true, editable: true});
    const moved = await editor({op: 'movePlacement', revision: 0, occurrence: 'V1:act@30/V2:badge@5', start: 12});
    assert.equal(moved.result.state.dirty, false);
    assert.deepEqual(moved.result.change.timeline.occurrences.map(entry => entry.path),
      ['V1:act@0/V2:badge@12', 'V1:act@30/V2:badge@12']);
    assert.notDeepEqual(pixel(await session.seek(6, 4)), green);
    assert.deepEqual(pixel(await session.seek(14, 5)), green);
    assert.deepEqual(pixel(await session.seek(36, 6)), green);
    // The move is in the act's index as soon as it is made.
    assert.notEqual(await readFile(join(film, 'act/composition.timeline'), 'utf8'), act);

    assert.equal((await editor({op: 'save', revision: 1})).result.dirty, false);
    assert.equal(await readFile(join(film, 'act/composition.timeline'), 'utf8'),
      header + '[0,10) V1 opening\n[10,30) V1 moving\n[12,22) V2 badge\n');
    assert.equal(await readFile(join(film, 'composition.timeline'), 'utf8'), root);
  } finally {
    await session.close();
  }
});
