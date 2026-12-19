/// <reference types="node" />
// Paired with sdk/parity/test_films.py. Build each take from public calls.
import assert from 'node:assert/strict';
import { Composition, type Placement, Scene, seconds, Shot } from 'libnothing';

const text = (bytes: Uint8Array) => new TextDecoder().decode(bytes);
const gold = '#FFC308FF';

function station(pinned: boolean) {
  const page = new Scene(1280, 720, { fps: 24 });
  const route = page.group({ at: [640, 400] });
  for (const scale of [route.scaleX, route.scaleY]) {
    scale.linear([[24, 1], [96, 1.1]], { fill: 'freeze' });
  }
  const train = route.group({ at: [-400, 0] });
  train.circle({ at: [0, 0], r: 18, fill: gold });
  const owner = pinned ? route : train;
  const x = pinned ? 200 : 0;
  owner.rect({ at: [x, -62], width: 78, height: 50, radius: 10, fill: gold });
  owner.text('07', { at: [x, -51], size: 32, anchor: 'middle', font: 'Arial', weight: 700, fill: '#211B44FF' });
  const trip = train.x.linear([[24, -400], [96, 400]], { fill: 'freeze' });
  const approved = page.freeze();
  const before = text(approved.ncf());
  assert.throws(() => trip.setKey({ frame: 95, value: 300 }), /95/);
  assert.equal(text(page.freeze().ncf()), before);
  assert.throws(() => trip.setKey({ at: seconds(4), value: 300 }), /frame: 96/);
  assert.equal(text(page.freeze().ncf()), before);
  trip.setKey({ frame: 96, value: 300 });
  const shorter = page.freeze();
  trip.setKey({ frame: 96, value: 400 });
  assert.equal(text(page.freeze().ncf()), before);
  assert.equal(text(approved.ncf()), before);
  return { before, shorter: text(shorter.ncf()) };
}

function luckyCats() {
  const page = new Scene(40, 40, { fps: 24 });
  const paw = page.group();
  paw.circle({ at: [20, 20], r: 8, fill: gold });
  const wave = page.action('wave', { duration: 12 });
  wave.linear(paw.y, [[0, 0], [6, -8], [12, 0]]);
  for (const start of [0, 48, 104]) wave.play({ start });
  const blink = page.action('blink', { duration: 4 });
  blink.linear(paw.opacity, [[0, 1], [2, 0], [4, 1]]);
  blink.play({ start: 16 });

  const shot = new Shot('paw', page.freeze(), { frames: 168 });
  const film = new Composition(600, 40, { fps: 24 });
  const middle: Placement[] = [];
  for (let seat = 0; seat < 15; seat++) {
    for (const [start, duration] of [[0, 40], [40, 56], [96, 72]]) {
      const copy = film.place(shot, { start, duration, sourceStart: start });
      const x = seat * 40;
      copy.x.linear([[0, x], [39, x]], { fill: 'freeze' });
      copy.delay('blink', { frames: (7 * seat) % 17 });
      if (start === 40) {
        copy.delay('wave', { frames: 2 * seat });
        middle.push(copy);
      } else if (start === 0 && seat === 0) copy.delay('wave', { frames: 1 });
      else if (start === 96 && seat === 14) copy.delay('wave', { frames: 3 });
    }
  }
  const before = film.files();
  const rolling = text(before.get('main.nothing')!);
  for (const copy of middle) copy.delay('wave', { frames: 0 });
  const after = film.files();
  assert.equal(text(before.get('main.nothing')!), rolling);
  assert.deepEqual(after.get('paw.nothing'), before.get('paw.nothing'));
  return { shot: text(before.get('paw.nothing')!), rolling, together: text(after.get('main.nothing')!) };
}

console.log(JSON.stringify({ train: station(false), route: station(true), cats: luckyCats() }));
