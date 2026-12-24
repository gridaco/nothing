// Repaint a sign, a linked lamp, a shot and the whole picture. Python writes the same files.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { Composition, Scene, seconds, Shot } from 'libnothing';

const text = (bytes: Uint8Array) => new TextDecoder().decode(bytes);
const page = new Scene(320, 180, { fps: 24 });
const save = () => text(page.freeze().ncf());
const refused = (reason: RegExp, edit: () => void) => {
  const before = save();
  assert.throws(edit, reason);
  assert.equal(save(), before);
};

const sign = page.group({ at: [160, 90] });
sign.circle({ at: [0, 0], r: 40, fill: '#FF703CFF' });
const pencil = sign.shader('looks/pencil.wgsl', { amount: 0, paper: '#F6EFE0FF' });
sign.shader('looks/plain.wgsl');
const drawn = pencil.amount.linear([[0, 0], [18, 1]], { fill: 'freeze' });
pencil.paper.hold([[0, '#F6EFE0FF'], [seconds(1, 2), '#102030FF']]);
// @ts-expect-error A number has no key in another kind.
refused(/amount holds a number/, () => drawn.setKey({ frame: 18, value: '#FFFFFFFF' }));
// @ts-expect-error A color has no key in another kind.
refused(/paper holds a color/, () => pencil.paper.setKey({ at: seconds(1, 2), value: 1 }));
refused(/amount already has a track/, () => pencil.amount.hold([[0, 0], [18, 1]]));
refused(/reserves/, () => sign.shader('looks/pencil.wgsl', { paper: '#FFFFFFFF', loop: 1 }));
drawn.setKey({ frame: 18, value: 0.75 });
page.sequence('lamp.nothing', { start: 0, duration: 24 }).shader('looks/dusk.wgsl', { amount: 0.25 });

const front = page.camera('front', { center: [150, null], zoom: 1.25, roll: 3 });
front.shader('looks/dusk.wgsl', { amount: 0.5 }).amount.linear([[0, 0], [24, 0.5]]);
front.shader('looks/plain.wgsl');

const film = new Composition(320, 180, { fps: 24 });
const shot = new Shot('sign', page.freeze(), { frames: 24 });
film.place(shot, { start: 0, duration: 24 });
const again = film.place(shot, { start: 24, duration: 24 });
again.shader('looks/dusk.wgsl', { amount: 0 }).amount.linear([[24, 0], [48, 1]]);

// Try each file and its controls on a group of its own. Report the words of a refusal or the file.
const cases: [string, Record<string, number | string>][] = JSON.parse(readFileSync(0, 'utf8'));
const tried = cases.map(([href, controls]) => {
  const scene = new Scene(8, 8, { fps: 24 });
  const group = scene.group();
  const blank = text(scene.freeze().ncf());
  try {
    group.shader(href, controls);
    return { file: text(scene.freeze().ncf()) };
  } catch (error) {
    assert.equal(text(scene.freeze().ncf()), blank);
    return { refusal: (error as Error).message };
  }
});
const files = Object.fromEntries([...film.files()].map(([name, bytes]) => [name, text(bytes)]));
console.log(JSON.stringify({ files, tried }));
