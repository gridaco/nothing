import assert from 'node:assert/strict';
import { mkdtemp, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as wait } from 'node:timers/promises';
import test, { type TestContext } from 'node:test';
import type { NativeSession } from '../src/client/index.ts';
import type { ExportStatus } from '../src/client/types.ts';
import { ViewerExport, type ChooseExportDestination, type ChooseExportPath } from '../src/electron/export.ts';

async function fixture(t: TestContext, name: string, choose: ChooseExportDestination | ChooseExportPath) {
  const directory = await mkdtemp(join(tmpdir(), 'nothing-export-test-'));
  t.after(() => rm(directory, { recursive: true, force: true }));
  const destination = join(directory, 'Film.mp4');
  const exporter = new ViewerExport(async suggestedName => {
    assert.equal(suggestedName, 'Film.mp4');
    return choose(join(directory, name));
  });
  const finished = Promise.withResolvers<ExportStatus>();
  let staged = '';
  const session = {
    document: { revision: 7, snapshot: { name: 'Film' } },
    async startExport(file: string) {
      staged = file;
      await writeFile(file, 'new video');
      return { state: 'running', rendered: 1, frames: 2 };
    },
    exportStatus: () => finished.promise,
    async cancelExport() {
      const status = { state: 'cancelled' } as const;
      finished.resolve(status);
      return status;
    },
  } as unknown as NativeSession;
  return {
    destination,
    directory,
    exporter,
    start: () => exporter.start(session, 7),
    complete: () => finished.resolve({
      state: 'completed',
      path: staged,
      report: { frames: 2, audio_sample_frames: 0, audio_sample_rate: 48000, rgba_sha256: '' },
    }),
    fail: () => finished.resolve({ state: 'failed', error: 'encode failed' }),
  };
}

async function terminal(exporter: ViewerExport) {
  for (let attempt = 0; attempt < 200; attempt++) {
    const status = exporter.status;
    if (status.state !== 'running' && status.state !== 'cancelling') return status;
    await wait(10);
  }
  throw new Error('Export did not settle');
}

test('a confirmed replacement leaves the previous movie intact until the newly staged movie completes', async t => {
  const f = await fixture(t, 'Film.mp4', async path => ({ path, replaceExisting: true }));
  await writeFile(f.destination, 'previous video');
  assert.equal((await f.start())?.state, 'running');
  assert.equal(await readFile(f.destination, 'utf8'), 'previous video');
  f.complete();
  const result = await terminal(f.exporter);
  assert.equal(result.state, 'completed');
  assert.equal(result.path, f.destination);
  assert.equal(await readFile(f.destination, 'utf8'), 'new video');
  assert.deepEqual(await readdir(f.directory), ['Film.mp4']);
});

test('legacy path callbacks and an appended extension do not authorize replacement', async t => {
  const f = await fixture(t, 'Film.mp4', async path => path);
  await writeFile(f.destination, 'previous video');
  assert.equal((await f.start())?.state, 'failed');
  assert.equal(await readFile(f.destination, 'utf8'), 'previous video');

  const appended = await fixture(t, 'Film', async path => ({ path, replaceExisting: true }));
  await writeFile(appended.destination, 'same basename');
  assert.equal((await appended.start())?.state, 'failed');
  assert.equal(await readFile(appended.destination, 'utf8'), 'same basename');
});

test('cancelled and failed replacements preserve the previous file and clean staging', async t => {
  const cancelled = await fixture(t, 'Film.mp4', async path => ({ path, replaceExisting: true }));
  await writeFile(cancelled.destination, 'previous video');
  assert.equal((await cancelled.start())?.state, 'running');
  assert.equal((await cancelled.exporter.cancel()).state, 'cancelled');
  assert.equal(await readFile(cancelled.destination, 'utf8'), 'previous video');
  assert.deepEqual(await readdir(cancelled.directory), ['Film.mp4']);

  const failed = await fixture(t, 'Film.mp4', async path => ({ path, replaceExisting: true }));
  await writeFile(failed.destination, 'previous video');
  assert.equal((await failed.start())?.state, 'running');
  failed.fail();
  assert.deepEqual(await terminal(failed.exporter), { state: 'failed', error: 'encode failed' });
  assert.equal(await readFile(failed.destination, 'utf8'), 'previous video');
  assert.deepEqual(await readdir(failed.directory), ['Film.mp4']);
});

test('publication refuses a destination that appeared or changed while rendering', async t => {
  for (const existed of [false, true]) {
    const f = await fixture(t, 'Film.mp4', async path => ({ path, replaceExisting: true }));
    if (existed) await writeFile(f.destination, 'previous video');
    assert.equal((await f.start())?.state, 'running');
    await writeFile(f.destination, 'concurrent write');
    f.complete();
    const result = await terminal(f.exporter);
    assert.equal(result.state, 'failed');
    assert.match(result.error, existed ? /destination changed/ : /file already exists/);
    assert.equal(await readFile(f.destination, 'utf8'), 'concurrent write');
    assert.deepEqual(await readdir(f.directory), ['Film.mp4']);
  }
});
