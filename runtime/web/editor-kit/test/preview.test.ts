import assert from 'node:assert/strict';
import test from 'node:test';
import { setImmediate } from 'node:timers/promises';
import { PreviewController } from '../src/view/preview.ts';
import type { AudioSkimRequest, MediaPicture, Picture, PictureTargetRequest, ViewerDocument, ViewerBridge, PlaybackSample } from '../src/client/types.ts';

function picture(frame: number, revision: number, generation = 1): Picture {
  return { frame, revision, generation, width: 1, height: 1, rgba: new Uint8Array(4) };
}
function document(revision: number, audio = false): ViewerDocument {
  return { sessionId: 'test', revision, size: [1, 1], waveforms: {}, ...(audio && { supportsAudioSkim: true }), snapshot: {
    name: 'test', fps: [30, 1], duration: 100, placements: [], definitions: {}, fontReport: { missingFamilies: [] },
  } };
}
function rig(sized = false, audio = false, source = false, editable = source) {
  const seeks: {
    frame: number; previewOnly?: boolean; target?: PictureTargetRequest; draft?: boolean;
    deliver: (p: Picture) => void; fail: (error: Error) => void;
  }[] = [];
  const targets: { target: PictureTargetRequest; deliver: (p: Picture | null) => void }[] = [];
  const starts: number[] = [];
  const playedDrafts: (boolean | undefined)[] = [];
  const playbackChanges: boolean[] = [];
  const playbackEnds: true[] = [];
  const clearedSkims: number[] = [];
  const auditions: { request: AudioSkimRequest; finish: () => void }[] = [];
  const seeking: boolean[] = [];
  const ranges: (readonly [number, number] | undefined)[] = [];
  const drawn: number[] = [], ack: number[] = [], errors: unknown[] = [], parkedErrors: unknown[] = [];
  const submissions: {picture: Picture; tentative?: number}[] = [];
  const published: number[] = [];
  const sourceRequests: { frame: number; deliver: (picture: MediaPicture) => void }[] = [];
  const shownSource: (number | undefined)[] = [];
  let sendSample: ((sample: PlaybackSample) => void) | undefined;
  const bridge: ViewerBridge = {
    async inspect() { return document(1); },
    async reopen() { return {
      ...document(2), parked: picture(0, 2), change: {fromRevision: 1, toRevision: 2, timeline: {kind: 'unknown'}, damage: {picture: {kind: 'all'}, audio: {kind: 'all'}}},
    }; },
    seek(frame, _generation, previewOnly, target, draft) {
      return new Promise((deliver, fail) => seeks.push({frame, previewOnly, target, draft, deliver, fail}));
    },
    async clearSkim(generation) { clearedSkims.push(generation); },
    ...(audio && { audition: (request: AudioSkimRequest) => new Promise<void>(finish => auditions.push({ request, finish })) }),
    ...(sized && { setPictureTarget: target => new Promise<Picture | null>(deliver => targets.push({ target, deliver })) }),
    ...(source && { mediaPicture: (_source: string, frame: number) => new Promise<MediaPicture>(deliver => sourceRequests.push({ frame, deliver })) }),
    async thumbnail() { throw Error('unexpected thumbnail'); },
    async play(frame, _generation, _target, range, draft) { starts.push(frame); ranges.push(range); playedDrafts.push(draft); },
    async pause() {},
    next() { return new Promise(done => { sendSample = done; }); },
    async presented(frame) { ack.push(frame); },
  };
  const player = new PreviewController(bridge, { ...document(1, audio), ...(editable && { editable: true }) },
    { picture(frame) { published.push(frame); },
      playback(active, _startFrame, ended) {
        playbackChanges.push(active);
        if (ended) playbackEnds.push(ended);
      },
      seeking(active) { seeking.push(active); }, error(e, origin) { (origin === 'parkedPicture' ? parkedErrors : errors).push(e); } },
    (p, tentative) => { drawn.push(p.frame); submissions.push({ picture: p, tentative: tentative?.sequence }); },
    () => setImmediate(), picture => shownSource.push(picture?.frame));
  return {player, seeks, targets, starts, playedDrafts, ranges, playbackChanges, playbackEnds, clearedSkims, auditions, seeking, drawn, submissions, published, ack, errors, parkedErrors, sourceRequests, shownSource,
    pendingSample: () => sendSample!,
    send: (p: Picture) => sendSample!({picture:p,playing:true})};
}

const fit = { kind: 'fit', width: 55, height: 33 } as const;
const native = { kind: 'native' } as const;
function sampled(frame: number, pictureTargetGeneration: number) {
  return { ...picture(frame, 1), pictureTargetGeneration };
}
const drafted = (frame: number): Picture => ({ ...picture(frame, 1), render: { painter: 'gpu', fidelity: 'draft' } });

test('unused source preview coalesces frames and restores the independently parked film', async () => {
  const r = rig(false, false, true);
  const displayed = () => r.player.displayedPicture;
  r.player.seek(25, 'exact');
  r.seeks[0].deliver(picture(25, 1));
  await setImmediate();
  for (const frame of [0, 1, 2]) r.player.showSource({ source: 'scene.nothing', frame });
  assert.deepEqual(r.sourceRequests.map(request => request.frame), [0]);
  r.sourceRequests[0].deliver({ ...picture(0, 1), frames: 10 });
  await setImmediate();
  assert.deepEqual(r.shownSource, [undefined]);
  assert.deepEqual(r.sourceRequests.map(request => request.frame), [0, 2]);
  r.sourceRequests[1].deliver({ ...picture(2, 1), frames: 10 });
  await setImmediate();
  assert.deepEqual(r.shownSource, [undefined, 2]);
  assert.equal(displayed(), undefined);
  r.player.showSource({ source: 'scene.nothing', frame: 4 });
  r.player.showSource();
  r.sourceRequests[2].deliver({ ...picture(4, 1), frames: 10 });
  await setImmediate();
  assert.deepEqual(r.shownSource, [undefined, 2]);
  assert.equal(displayed()?.frame, 25);
  assert.deepEqual(r.drawn, [25, 25]);
});

test('unused source time keeps the parked picture when source sampling is unavailable', async () => {
  for (const r of [rig(false, false, false, true), rig(false, false, true, false)]) {
    const parked = picture(25, 1);
    r.player.seek(25, 'exact');
    r.seeks[0].deliver(parked);
    await setImmediate();
    r.player.skim(35);
    r.seeks[1].deliver(picture(35, 1));
    await setImmediate();

    r.player.showSource({ source: 'scene.nothing', frame: 15 });
    assert.equal(r.player.displayedPicture, parked);
    assert.deepEqual(r.shownSource, []);
    assert.deepEqual(r.sourceRequests, []);
  }
});

test('the current parked seek reports its failure separately from skimming', async () => {
  const { player, seeks, errors, parkedErrors } = rig();
  player.seek(4, 'exact');
  player.seek(6, 'exact');
  seeks[0].fail(new Error('superseded seek'));
  await setImmediate();
  assert.deepEqual(parkedErrors, []);
  const first = new Error('first picture unavailable');
  seeks[1].fail(first);
  await setImmediate();
  assert.deepEqual(parkedErrors, [first]);
  assert.deepEqual(errors, []);

  player.seek(6, 'exact');
  seeks[2].deliver(picture(6, 1));
  await setImmediate();
  player.skim(7);
  const hover = new Error('skim picture unavailable');
  seeks[3].fail(hover);
  await setImmediate();
  assert.deepEqual(parkedErrors, [first]);
  assert.deepEqual(errors, [hover]);
});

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

test('a wrap presents frame zero in the original play run until the transport stops', async () => {
  const { player, starts, playbackChanges, playbackEnds, drawn, ack, send, pendingSample } = rig();
  let stopped = false;
  const playing = player.play(98).then(() => { stopped = true; });
  await setImmediate();
  for (const frame of [98, 99, 0, 1]) {
    send(picture(frame, 1));
    await setImmediate();
  }
  assert.deepEqual(drawn, [98, 99, 0, 1]);
  assert.deepEqual(ack, drawn);
  assert.deepEqual(starts, [98]);
  assert.deepEqual(playbackChanges, [true]);
  assert.equal(stopped, false);

  send(picture(99, 1));
  await setImmediate();
  // A runtime that only reports a stop parks on the last playable frame.
  pendingSample()({ picture: null, playing: false });
  await playing;
  assert.deepEqual(playbackChanges, [true, false]);
  assert.deepEqual(playbackEnds, []);
  assert.equal(player.displayedPicture?.frame, 99);
});

test('natural completion retains the final presented picture without seeking past it', async () => {
  const r = rig();
  const playing = r.player.play(98);
  await setImmediate();
  const last = picture(99, 1);
  r.send(last);
  await setImmediate();
  assert.deepEqual(r.ack, [99]);
  assert.deepEqual(r.playbackEnds, []);

  r.pendingSample()({ picture: null, playing: false, ended: true });
  await playing;
  assert.deepEqual(r.playbackChanges, [true, false]);
  assert.deepEqual(r.playbackEnds, [true]);
  assert.equal(r.player.displayedPicture, last);
  assert.deepEqual(r.seeks, []);
});

test('a bounded preview restarts at its in point and completes on its last picture', async () => {
  const { player, starts, ranges, ack, playbackEnds, seeks, send, pendingSample } = rig();
  const playing = player.play(29, undefined, [20, 30]);
  await setImmediate();
  assert.deepEqual(starts, [20]);
  assert.deepEqual(ranges, [[20, 30]]);
  send(picture(29, 1));
  await setImmediate();
  assert.deepEqual(ack, [29]);
  pendingSample()({ picture: null, playing: false, ended: true });
  await playing;
  assert.deepEqual(playbackEnds, [true]);
  assert.equal(player.displayedPicture?.frame, 29);
  assert.deepEqual(seeks, []);
});

test('completion from a paused run cannot move its parked position', async () => {
  const r = rig();
  const playing = r.player.play(98);
  await setImmediate();
  r.send(picture(99, 1));
  await setImmediate();

  r.player.pause();
  r.pendingSample()({ picture: null, playing: false, ended: true });
  await playing;
  assert.deepEqual(r.playbackChanges, [true, false]);
  assert.deepEqual(r.playbackEnds, []);
  assert.equal(r.player.displayedPicture?.frame, 99);
});

test('acknowledging obsolete final pixels cannot complete the displayed playhead', async () => {
  const r = rig(true);
  r.player.setPictureTarget(fit);
  const playing = r.player.play(98);
  await setImmediate();
  r.player.setPictureTarget(native);
  r.targets[0].deliver(null);
  r.send(sampled(99, 1));
  await setImmediate();
  assert.deepEqual(r.ack, [99]);
  assert.deepEqual(r.drawn, []);

  r.pendingSample()({ picture: null, playing: false, ended: true });
  await playing;
  assert.deepEqual(r.playbackChanges, [true, false]);
  assert.deepEqual(r.playbackEnds, []);
  assert.equal(r.player.displayedPicture, undefined);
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

test('the isolated clip drag stays visible across an accepted revision and restores the film on release', async () => {
  const { player, seeks, drawn, published } = rig();
  player.seek(24, 'exact');
  seeks[0].deliver(picture(24, 1));
  await setImmediate();
  player.showClipDrag(picture(18, 1, 0));
  const parked = picture(24, 2);
  player.replace(document(2), parked);
  assert.equal(player.displayedPicture, undefined);
  assert.deepEqual(drawn, [24, 18]);
  assert.deepEqual(published, [24, 24]);
  player.showClipDrag();
  assert.deepEqual(drawn, [24, 18, 24]);
  assert.equal(player.displayedPicture, parked);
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
test('a moving pointer takes drafts, and one that rests gets the finished picture', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { player, seeks, drawn } = rig();
  const asked = () => seeks.map(seek => [seek.frame, seek.previewOnly, seek.draft]);
  player.seek(3, 'scrub');
  seeks[0].deliver(drafted(3));
  await setImmediate();
  t.mock.timers.tick(100);
  player.seek(4, 'scrub');
  seeks[1].deliver(drafted(4));
  await setImmediate();
  t.mock.timers.tick(149);
  assert.deepEqual(asked(), [[3, false, true], [4, false, true]]);
  t.mock.timers.tick(1);
  assert.deepEqual(asked().at(-1), [4, false, false]);
  seeks[2].deliver(picture(4, 1));
  await setImmediate();
  player.skim(6);
  seeks[3].deliver(drafted(6));
  await setImmediate();
  t.mock.timers.tick(150);
  assert.deepEqual(asked().slice(3), [[6, true, true], [6, true, false]]);
  seeks[4].deliver(picture(6, 1));
  await setImmediate();
  // The parked frame is finished, and so was this one from the start.
  player.skim(7);
  seeks[5].deliver(picture(7, 1));
  await setImmediate();
  player.clearSkim();
  t.mock.timers.tick(1000);
  assert.equal(seeks.length, 6);
  assert.deepEqual(drawn, [3, 4, 4, 6, 6, 7, 4]);
});
test('a picture that cannot get better than a draft is not asked for again', async t => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const { player, seeks } = rig();
  player.seek(3, 'exact');
  seeks[0].deliver(drafted(3));
  await setImmediate();
  t.mock.timers.tick(1000);
  player.skim(5);
  seeks[1].deliver(picture(5, 1));
  await setImmediate();
  player.clearSkim();
  assert.deepEqual(seeks.map(seek => [seek.frame, seek.draft]), [[3, false], [5, true]]);
});
test('playback takes drafts, and the frame it stops at is finished', async () => {
  const r = rig();
  const playing = r.player.play(4);
  await setImmediate();
  assert.deepEqual(r.playedDrafts, [true]);
  r.send(drafted(4));
  await setImmediate();
  r.player.pause();
  r.pendingSample()({ picture: null, playing: false });
  await playing;
  assert.deepEqual(r.seeks.map(seek => [seek.frame, seek.previewOnly, seek.draft]), [[4, false, false]]);
  r.seeks[0].deliver(picture(4, 1));
  await setImmediate();
  assert.deepEqual(r.drawn, [4, 4]);
});
test('the frame that an export stops playback at is finished', async () => {
  const r = rig();
  const playing = r.player.play(4);
  await setImmediate();
  r.send(drafted(4));
  await setImmediate();
  await setImmediate();
  r.pendingSample()({ picture: null, playing: false });
  await playing;
  assert.deepEqual(r.ack, [4]);
  assert.deepEqual(r.playbackEnds, []);
  assert.deepEqual(r.seeks.map(seek => [seek.frame, seek.previewOnly, seek.draft]), [[4, false, false]]);
  r.seeks[0].deliver(picture(4, 1));
  await setImmediate();
  assert.deepEqual(r.drawn, [4, 4]);
  assert.deepEqual([...r.errors, ...r.parkedErrors], []);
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

test('jumping during playback abandons the old samples and keeps playback active', async () => {
  const r = rig();
  let stopped = false;
  const playing = r.player.play(4).then(() => { stopped = true; });
  await setImmediate();
  const oldSample = r.pendingSample();
  r.player.jump(44);
  await setImmediate();
  oldSample({ picture: picture(4, 1), playing: true });
  r.send(picture(44, 1));
  await setImmediate();
  r.send(picture(45, 1));
  await setImmediate();
  assert.deepEqual(r.starts, [4, 44]);
  assert.deepEqual(r.drawn, [44, 45]);
  assert.deepEqual(r.playbackChanges, [true]);
  assert.equal(stopped, false);
  r.player.pause();
  r.send(picture(46, 1));
  await playing;
  assert.deepEqual(r.playbackChanges, [true, false]);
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

test('audio skimming is on by default and sends only the newest cue while a picture is pending', async () => {
  const r = rig(true, true);
  r.player.setPictureTarget(fit);
  r.player.replace(document(1, true), sampled(12, 1));
  r.player.skim(23);
  r.player.skim(25);
  r.player.skim(26);
  assert.deepEqual(r.auditions.map(a => a.request), [{ frame: 23, sequence: 1, revision: 1 }]);
  r.auditions[0].finish();
  await setImmediate();
  assert.deepEqual(r.auditions[1].request, { frame: 26, sequence: 2, revision: 1 });
  assert.deepEqual(r.seeks.map(s => s.frame), [23]);
  r.player.setPictureTarget(native);
  assert.equal(r.auditions.length, 2);

  r.player.skim(27);
  r.player.clearSkim();
  assert.deepEqual(r.auditions[2].request, { frame: null, sequence: 3 });
  r.auditions[1].finish();
  r.auditions[2].finish();
  r.seeks[0].deliver(sampled(23, 1));
  await setImmediate();
  assert.equal(r.auditions.length, 3);
});

test('audio skims the parked frame, gives way to playback, and can be toggled by the host', async () => {
  const r = rig(false, true);
  r.player.replace(document(1, true), picture(12, 1));
  r.player.skim(12);
  r.player.skim(12);
  assert.equal(r.seeks.length, 0);
  assert.deepEqual(r.auditions[0].request, { frame: 12, sequence: 1, revision: 1 });
  const playing = r.player.play(12);
  r.player.skim(15);
  assert.deepEqual(r.starts, [12]);
  assert.deepEqual(r.auditions.map(a => a.request.frame), [12, null]);
  r.auditions[0].finish();
  r.auditions[1].finish();
  await setImmediate();

  r.player.replace(document(2, true), picture(12, 2));
  r.send(picture(12, 1));
  await playing;
  r.player.skim(12);
  assert.deepEqual(r.auditions[2].request, { frame: 12, sequence: 3, revision: 2 });
  r.player.setAudioSkimming(false);
  r.player.skim(23);
  r.auditions[2].finish();
  r.auditions[3].finish();
  await setImmediate();
  assert.deepEqual(r.auditions.map(a => a.request.frame), [12, null, 12, null]);
  assert.deepEqual(r.seeks.map(s => s.frame), [23]);
  r.player.setAudioSkimming(true);
  r.player.skim(24);
  assert.deepEqual(r.auditions[4].request, { frame: 24, sequence: 5, revision: 2 });
  r.auditions[4].finish();
});

test('skimming back to an uncached parked frame requests a hover picture without a committed seek', async () => {
  const r = rig(true, true);
  r.player.setPictureTarget(fit);
  r.player.replace(document(1, true), sampled(12, 1));
  r.player.skim(23);
  r.auditions[0].finish();
  await setImmediate();

  r.player.setPictureTarget(native);
  r.player.skim(12);
  assert.equal(r.auditions[1].request.frame, 12);
  r.seeks[0].deliver(sampled(23, 1));
  await setImmediate();
  assert.deepEqual(r.seeks.map(({frame, previewOnly}) => [frame, previewOnly]), [[23, true], [12, true]]);
  r.auditions[1].finish();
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
