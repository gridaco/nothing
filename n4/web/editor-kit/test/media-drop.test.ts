import assert from 'node:assert/strict';
import test from 'node:test';
import { TimelineController, bodyTop, magneticEditing, trackEditing, trackHeight } from '../src/timeline/index.ts';
import type { Inspection } from '../src/timeline/index.ts';
import type { MediaItem } from '../src/client/types.ts';
import { guessedLanding, landedGhosts, pictureBox, stillFrames, trackDrop } from '../src/view/media-drop.ts';

const movie: MediaItem = { source: 'assets/clip.mp4', name: 'clip.mp4', kind: 'movie', frames: 24, size: [320, 180], sound: true };
const sound: MediaItem = { source: 'assets/tone.wav', name: 'tone.wav', kind: 'sound', frames: 48, sound: false };
const image: MediaItem = { source: 'assets/dot.png', name: 'dot.png', kind: 'image', size: [40, 20], sound: false };
const artwork: MediaItem = { source: 'badge', name: 'badge', kind: 'artwork', sound: false };
const composition: MediaItem = { source: 'reprise', name: 'reprise', kind: 'composition', frames: 36, sound: false };

test('a drop names the track it is over, and how a shot would go in', () => {
  const spot = { scope: 'root', track: 'V1', frame: 17, film: 17 };
  assert.deepEqual(trackDrop(movie, spot, 'insert'),
    { source: 'assets/clip.mp4', scope: 'root', frame: 17, track: 'V1', edit: 'insert' });
  // A sound is never a shot.
  assert.deepEqual(trackDrop(sound, spot, 'insert'), { source: 'assets/tone.wav', scope: 'root', frame: 17, track: 'V1' });
  // The engine may send a picture to V1 from another track, so it always hears how.
  assert.deepEqual(trackDrop(composition, { ...spot, track: 'V3' }, 'overwrite'),
    { source: 'reprise', scope: 'root', frame: 17, track: 'V3', edit: 'overwrite' });
  // Below the last track there is no track to name.
  assert.deepEqual(trackDrop(image, { scope: 'V1:reprise@24', frame: 3, film: 27 }, 'insert'),
    { source: 'assets/dot.png', scope: 'V1:reprise@24', frame: 3, edit: 'insert' });
});

test('the first ghost follows the rule the engine has for each kind', () => {
  const fps: [number, number] = [24, 1];
  const over = (track: string | undefined) => ({ scope: 'root', track, frame: 17, film: 17 });
  const guess = (item: MediaItem, track: string | undefined, edit: 'insert' | 'overwrite' = 'insert') => {
    const spot = over(track);
    return guessedLanding(item, trackDrop(item, spot, edit), spot, 24, fps)[0];
  };
  // An insert is drawn at the cut. An overwrite is drawn where the pointer is.
  assert.deepEqual(guess(movie, 'V1'), { track: 'V1', start: 24, end: 48, label: 'clip.mp4' });
  assert.deepEqual(guess(movie, 'V1', 'overwrite'), { track: 'V1', start: 17, end: 41, label: 'clip.mp4' });
  // A sound goes to a sound track and a composition to V1, wherever they are held.
  assert.equal(guess(sound, 'V2').track, 'A1');
  assert.equal(guess(sound, 'A3').track, 'A3');
  assert.deepEqual(guess(composition, 'V3'), { track: 'V1', start: 24, end: 60, label: 'reprise' });
  // A picture over a sound track goes above the shots. What has no length lasts five seconds.
  assert.deepEqual(guess(image, 'A1'), { track: 'V2', start: 17, end: 137, label: 'dot.png' });
  assert.deepEqual(guess(artwork, undefined), { track: 'V2', start: 17, end: 137, label: 'badge' });
  assert.equal(stillFrames([24000, 1001]), 120);
  assert.equal(stillFrames([1, 2]), 3);
});

test('what the engine says a drop adds is drawn on film frames', () => {
  const landing = { rows: [
    { occurrence: 'V1:reprise@24/V1:clip.mp4@12', track: 'V1', start: 12, end: 36 },
    { occurrence: 'V1:reprise@24/A2:clip.mp4@12', track: 'A2', start: 12, end: 36 },
  ] };
  assert.deepEqual(landedGhosts(movie, landing, 24), [
    { track: 'V1', start: 36, end: 60, label: 'clip.mp4' },
    { track: 'A2', start: 36, end: 60, label: 'clip.mp4' },
  ]);
});

test('a picture over the preview is outlined at its own size about the pointer', () => {
  assert.deepEqual(pictureBox(image, [100, 90], [320, 180]), { left: 80, top: 80, width: 40, height: 20 });
  // What takes no place of its own shows as the frame it is added to.
  for (const item of [artwork, sound, composition])
    assert.deepEqual(pictureBox(item, [100, 90], [320, 180]), { left: 0, top: 0, width: 320, height: 180 });
});

const film: Inspection = {
  name: 'Edit', fps: [24, 1], duration: 96,
  fontReport: { missingFamilies: [] },
  placements: [
    { path: 'V1:card@0', name: 'card', track: 'V1', definition: 'card', local: [0, 24], project: [0, 24] },
    { path: 'V2:badge@4', name: 'badge', track: 'V2', definition: 'badge', local: [4, 20], project: [4, 20] },
    { path: 'V1:reprise@48', name: 'reprise', track: 'V1', definition: 'reprise', local: [48, 96], project: [48, 96], in: 12,
      children: [
        { path: 'V1:reprise@48/V1:card@0', name: 'card', track: 'V1', definition: 'card', local: [0, 36], project: [48, 72] },
        { path: 'V1:reprise@48/V1:card@36', name: 'card', track: 'V1', definition: 'card', local: [36, 60], project: [72, 96] },
      ] },
  ],
  definitions: { card: { layers: [] }, badge: { layers: [] }, reprise: { layers: [], duration: 60 } },
};

test('the timeline says which track and frame the pointer is over, on the clock of the scope shown', () => {
  const timeline = new TimelineController(structuredClone(film), () => {});
  timeline.resize(960 + 210, 400);
  const layout = timeline.layout();
  const perFrame = (layout.width - layout.gutter) / 96;
  const x = (frame: number) => layout.gutter + (frame + 0.5) * perFrame;
  // V2 lies above V1.
  assert.deepEqual(timeline.dropAt(x(30), bodyTop + 10), { scope: 'root', track: 'V2', frame: 30, film: 30 });
  assert.deepEqual(timeline.dropAt(x(30), bodyTop + trackHeight + 10), { scope: 'root', track: 'V1', frame: 30, film: 30 });
  // Below the tracks there is none to name, and beside the plot there is nothing to drop on.
  assert.deepEqual(timeline.dropAt(x(30), bodyTop + 2 * trackHeight + 10), { scope: 'root', frame: 30, film: 30 });
  assert.equal(timeline.dropAt(layout.gutter - 4, bodyTop + 10), null);
  assert.equal(timeline.dropAt(x(30), bodyTop - 4), null);
  // A new shot goes in at the nearer end of the shot under the pointer, or where it is between shots.
  assert.equal(timeline.insertCut(10), 0);
  assert.equal(timeline.insertCut(17), 24);
  assert.equal(timeline.insertCut(30), 30);
  assert.equal(timeline.insertCut(60), 48);

  // Inside a use that starts twelve frames into its composition, frame 60 of the film is frame 24 there.
  timeline.enter('V1:reprise@48');
  assert.equal(timeline.shownScope, 'V1:reprise@48');
  assert.equal(timeline.scopeZero, 36);
  const inner = timeline.layout();
  const innerX = inner.gutter + (60 - inner.visible[0] + 0.5) * inner.pixelsPerFrame;
  assert.deepEqual(timeline.dropAt(innerX, bodyTop + 10), { scope: 'V1:reprise@48', track: 'V1', frame: 24, film: 60 });
  assert.equal(timeline.insertCut(70), 72);
});

test('Delete follows the editing model, and Backspace no longer leaves a scope', () => {
  // Final Cut Pro closes up and takes connected clips. Shift-Delete leaves a gap and keeps them.
  assert.deepEqual(magneticEditing.remove, { close: true, attached: true });
  assert.deepEqual(magneticEditing.removeAlternate, { close: false, attached: false });
  // Premiere and Resolve leave a gap. Their ripple delete closes it and touches no other track.
  assert.deepEqual(trackEditing.remove, { close: false, attached: false });
  assert.deepEqual(trackEditing.removeAlternate, { close: true, attached: false });
  const timeline = new TimelineController(structuredClone(film), () => {});
  timeline.enter('V1:reprise@48');
  assert.equal(timeline.keyboard('Backspace'), false);
  assert.equal(timeline.shownScope, 'V1:reprise@48');
  assert.equal(timeline.keyboard('Escape'), true);
  assert.equal(timeline.shownScope, 'root');
});
