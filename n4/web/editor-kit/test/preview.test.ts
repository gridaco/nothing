import assert from 'node:assert/strict';
import test from 'node:test';
import { setImmediate } from 'node:timers/promises';
import { PreviewController } from '../src/view/preview.ts';
import type { Picture, PictureTargetRequest, ViewerDocument, ViewerBridge, PlaybackSample } from '../src/client/types.ts';

function picture(frame: number, revision: number, generation = 1): Picture {
  return { frame, revision, generation, width: 1, height: 1, rgba: new Uint8Array(4) };
}
function document(revision: number): ViewerDocument {
  return { sessionId: 'test', revision, size: [1, 1], waveforms: {}, snapshot: {
    name: 'test', fps: [30, 1], duration: 100, placements: [], definitions: {}, fontReport: { missingFamilies: [] },
  } };
}
function rig(sized = false) {
  const seeks: { frame: number; target?: PictureTargetRequest; deliver: (p: Picture) => void }[] = [];
  const targets: { target: PictureTargetRequest; deliver: (p: Picture | null) => void }[] = [];
  const starts: number[] = [];
  const clearedSkims: number[] = [];
  const seeking: boolean[] = [];
  const drawn: number[] = [], ack: number[] = [], errors: unknown[] = [];
  const submissions: {picture: Picture; tentative?: number}[] = [];
  const published: number[] = [];
  let sendSample: ((sample: PlaybackSample) => void) | undefined;
  const bridge: ViewerBridge = {
    async inspect() { return document(1); },
    async reopen() { return {
      ...document(2), parked: picture(0, 2), change: {fromRevision: 1, toRevision: 2, timeline: {kind: 'unknown'}, damage: {picture: {kind: 'all'}, audio: {kind: 'all'}}},
    }; },
    seek(frame, _generation, _previewOnly, target) { return new Promise(deliver => seeks.push({frame, target, deliver})); },
    async clearSkim(generation) { clearedSkims.push(generation); },
    ...(sized && { setPictureTarget: target => new Promise<Picture | null>(deliver => targets.push({ target, deliver })) }),
    async thumbnail() { throw Error('unexpected thumbnail'); },
    async play(frame) { starts.push(frame); }, async pause() {},
    next() { return new Promise(done => { sendSample = done; }); },
    async presented(frame) { ack.push(frame); },
  };
  const player = new PreviewController(bridge, document(1),
    { picture(frame) { published.push(frame); }, playback() {},
      seeking(active) { seeking.push(active); }, error(e) { errors.push(e); } },
    (p, tentative) => { drawn.push(p.frame); submissions.push({ picture: p, tentative: tentative?.sequence }); },
    () => setImmediate());
  return {player, seeks, targets, starts, clearedSkims, seeking, drawn, submissions, published, ack, errors,
    send: (p: Picture) => sendSample!({picture:p,playing:true})};
}

const fit = { kind: 'fit', width: 55, height: 33 } as const;
const native = { kind: 'native' } as const;
function sampled(frame: number, pictureTargetGeneration: number) {
  return { ...picture(frame, 1), pictureTargetGeneration };
}

test('the first seek waits for a visible target and an A/B/A change rejects older samples', async () => {
  const { player, seeks, targets, submissions } = rig(true);
  player.setPictureTarget(undefined);
  player.seek(4, 'exact');
  assert.equal(seeks.length, 0);
  player.setPictureTarget(fit);
  assert.deepEqual(seeks[0].target, { pictureTarget: fit, pictureTargetGeneration: 1 });
  assert.equal(targets.length, 0);
  player.setPictureTarget(native);
  player.setPictureTarget(fit);
  player.setPictureTarget({ ...fit });
  assert.deepEqual(targets.map(({target}) => target.pictureTargetGeneration), [2, 3]);
  seeks[0].deliver(sampled(4, 1));
  targets[0].deliver(sampled(4, 2));
  targets[1].deliver(sampled(4, 3));
  await setImmediate();
  assert.deepEqual(submissions.map(({picture}) => picture.pictureTargetGeneration), [3]);
});

test('playback drains a stale target picture and continues from its next sample', async () => {
  const { player, seeks, targets, submissions, ack, send } = rig(true);
  player.setPictureTarget(fit);
  player.seek(4, 'exact');
  seeks[0].deliver(sampled(4, 1));
  await setImmediate();
  const playing = player.play(4);
  await setImmediate();
  player.setPictureTarget(native);
  targets[0].deliver(null);
  send(sampled(5, 1));
  await setImmediate();
  assert.deepEqual(ack, [5]);
  assert.deepEqual(submissions.map(({picture}) => picture.frame), [4]);
  send(sampled(6, 2));
  await setImmediate();
  assert.deepEqual(ack, [5, 6]);
  assert.deepEqual(submissions.map(({picture}) => picture.frame), [4, 6]);
  player.pause();
  send(sampled(7, 2));
  await playing;
});

test('a resize keeps tentative pixels until new tentative sampling and restores newly sized accepted pixels', async () => {
  const { player, seeks, targets, submissions } = rig(true);
  player.setPictureTarget(fit);
  player.seek(4, 'exact');
  seeks[0].deliver(sampled(4, 1));
  await setImmediate();
  const pose = { ...sampled(4, 1), sessionId: 'test', gesture: 3, sequence: 2 };
  assert.equal(player.drawTentative(pose), true);
  player.setPictureTarget(native);
  targets[0].deliver(sampled(4, 2));
  await setImmediate();
  assert.equal(player.drawTentative(pose), false);
  assert.equal(player.drawTentative({ ...pose, pictureTargetGeneration: 2 }), true);
  player.clearTentative();
  assert.deepEqual(submissions.map(({picture, tentative}) => [picture.pictureTargetGeneration, tentative]),
    [[1, undefined], [1, 2], [2, 2], [2, undefined]]);
});

test('a tentative picture draws independently and cancellation restores the same accepted picture', () => {
  const { player, submissions, published, seeks } = rig();
  const parked = picture(5, 1);
  player.replace(document(1), parked);
  const posed = { ...picture(5, 1), sessionId: 'test', gesture: 8, sequence: 2 };
  player.drawTentative({ ...posed, frame: 4 });
  player.drawTentative({ ...posed, revision: 0 });
  player.drawTentative(posed);
  player.clearTentative();
  assert.deepEqual(submissions.map(s => s.tentative), [undefined, 2, undefined]);
  assert.equal(submissions[2].picture, parked);
  assert.deepEqual(published, [5]);
  assert.equal(seeks.length, 0);
});
test('scrub queues one latest target and discards a late result across exact landing', async () => {
  const r = rig();
  r.player.seek(1,'scrub'); r.player.seek(5,'scrub'); r.player.seek(7,'exact');
  assert.deepEqual(r.seeks.map(s=>s.frame), [1]);
  r.seeks[0].deliver(picture(1,1)); await setImmediate();
  assert.deepEqual(r.seeks.map(s=>s.frame), [1,7]);
  r.seeks[1].deliver(picture(7,1)); await setImmediate();
  assert.deepEqual(r.drawn,[7]);
});
test('replacing a document discards in-flight seeks',async () => {
  const r = rig();
  r.player.seek(2,'exact'); r.player.replace(document(2), picture(2,2)); r.player.seek(3,'exact');
  r.seeks[0].deliver(picture(2,1)); await setImmediate();
  r.seeks[1].deliver(picture(3,2)); await setImmediate();
  assert.deepEqual(r.drawn,[2,3]);
});
test('a metadata revision keeps the parked pixels and accepts an in-flight seek', async () => {
  const r = rig();
  r.player.replace(document(1), picture(4, 1));
  r.player.seek(8, 'exact');
  r.player.advanceMetadata(2);
  assert.deepEqual(r.drawn, [4]);
  assert.equal(r.player.displayedPicture?.revision, 2);
  r.seeks[0].deliver(picture(8, 1));
  await setImmediate();
  assert.deepEqual(r.drawn, [4, 8]);
  assert.equal(r.player.displayedPicture?.revision, 2);
});
test('a paused generation cannot present a late playback picture or resume audio',async () => {
  const r = rig();
  const playing = r.player.play(0); await setImmediate();
  r.send(picture(0,1)); await setImmediate();
  assert.deepEqual(r.drawn,[0]); assert.deepEqual(r.ack,[0]);
  r.player.pause();
  r.send(picture(1,1)); await playing;
  assert.deepEqual(r.drawn,[0]); assert.deepEqual(r.ack,[0]); assert.deepEqual(r.errors,[]);
});

test('skim coalesces requests and leaving instantly restores the cached picture', async () => {
  const r = rig();
  r.player.seek(12, 'exact');
  r.seeks[0].deliver(picture(12, 1));
  await setImmediate();
  r.player.skim(23);
  r.player.skim(24);
  r.player.skim(25);
  assert.deepEqual(r.seeks.map(s => s.frame), [12, 23]);
  r.seeks[1].deliver(picture(23, 1));
  await setImmediate();
  assert.deepEqual(r.drawn, [12, 23]);
  assert.deepEqual(r.seeks.map(s => s.frame), [12, 23, 25]);
  assert.deepEqual(r.seeking, [true, false, true]);
  r.player.clearSkim();
  assert.deepEqual(r.drawn, [12, 23, 12]);
  assert.deepEqual(r.clearedSkims, [3]);
  r.seeks[2].deliver(picture(25, 1));
  await setImmediate();
  assert.deepEqual(r.drawn, [12, 23, 12]);
  assert.equal(r.seeks.length, 3);
});

test('leaving restores the exact parked target if its picture was still pending', async () => {
  const r = rig();
  r.player.seek(12, 'exact');
  r.player.skim(23);
  r.seeks[0].deliver(picture(12, 1));
  await setImmediate();
  r.player.pause();
  r.seeks[1].deliver(picture(23, 1));
  await setImmediate();
  assert.deepEqual(r.seeks.map(s => s.frame), [12, 23, 12]);
  r.seeks[2].deliver(picture(12, 1));
  await setImmediate();
  assert.deepEqual(r.drawn, [12]);
});

test('a committed scrub and a reopened revision both supersede a pending skim', async () => {
  const r = rig();
  r.player.skim(23);
  r.player.seek(12, 'scrub');
  r.seeks[0].deliver(picture(23, 1));
  await setImmediate();
  r.seeks[1].deliver(picture(12, 1));
  await setImmediate();
  r.player.skim(24);
  r.player.replace(document(2), picture(15, 2));
  r.seeks[2].deliver(picture(24, 1));
  await setImmediate();
  assert.deepEqual(r.drawn, [12, 15]);
  r.player.skim(25);
  r.player.dispose();
  r.seeks[3].deliver(picture(25, 2));
  await setImmediate();
  assert.deepEqual(r.drawn, [12, 15]);
});

test('playback starts at the skim frame and ignores hover while running', async () => {
  const r = rig();
  r.player.seek(12, 'exact');
  r.seeks[0].deliver(picture(12, 1));
  await setImmediate();
  r.player.skim(23);
  r.seeks[1].deliver(picture(23, 1));
  await setImmediate();
  // The thumbnail queue can resume while frame 23 is still held for playback.
  assert.deepEqual(r.seeking, [true, false, true, false]);
  const playing = r.player.play(12);
  r.player.skim(25);
  assert.deepEqual(r.starts, [23]);
  assert.deepEqual(r.drawn, [12, 23]);
  assert.equal(r.seeks.length, 2);
  await setImmediate();
  r.send(picture(24, 1));
  await setImmediate();
  r.player.pause();
  r.send(picture(25, 1));
  await playing;
  assert.deepEqual(r.drawn, [12, 23, 24]);
  r.player.skim(25);
  r.seeks[2].deliver(picture(25, 1));
  await setImmediate();
  r.player.clearSkim();
  assert.deepEqual(r.drawn, [12, 23, 24, 25, 24]);
  const resumed = r.player.play(24);
  assert.deepEqual(r.starts, [23, 24]);
  await setImmediate();
  r.player.pause();
  r.send(picture(25, 1));
  await resumed;
});

test('a quick pause lands on the latest skim target even with a seek still pending', async () => {
  const r = rig();
  r.player.replace(document(2), picture(12, 2));
  r.player.skim(23);
  r.player.skim(25);
  const playing = r.player.play(12);
  assert.deepEqual(r.starts, [25]);
  await setImmediate();
  r.player.pause();
  r.seeks[0].deliver(picture(23, 2));
  r.send(picture(25, 2));
  await playing;
  assert.deepEqual(r.drawn, [12]);
  assert.deepEqual(r.seeks.map(({ frame }) => frame), [23, 25]);
  r.seeks[1].deliver(picture(25, 2));
  await setImmediate();
  assert.deepEqual(r.drawn, [12, 25]);
});
