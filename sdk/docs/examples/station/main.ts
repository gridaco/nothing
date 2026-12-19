import assert from 'node:assert/strict';
import { writeFileSync } from 'node:fs';
import { Composition, Scene, Shot, seconds } from 'libnothing';

const scene = new Scene(240, 120, { fps: 24 });
const station = scene.group();
station.rect({ at: [120, 60], width: 240, height: 120, radius: 0, fill: '#1C244BFF' });
station.circle({ at: [184, 32], r: 16, fill: '#FFDEA5FF' });
station.rect({ at: [120, 84], width: 240, height: 2, radius: 0, fill: '#818AB3FF' });
const car = scene.group({ at: [26, 68] });
car.rect({ at: [0, 0], width: 48, height: 22, radius: 8, fill: '#FF684DFF' });
for (const x of [-14, 14]) {
  car.circle({ at: [x, 11], r: 4, fill: '#ADB7DAFF' });
  car.rect({ at: [x, -3], width: 10, height: 8, radius: 2, fill: '#FFF5D8FF' });
}
car.x.linear([[0, 26], [47, 214]], { fill: 'freeze' });

const train = new Shot('train', scene.freeze(), { frames: 48 });
const film = new Composition(240, 120, { fps: 24 });
const arrival = film.place(train, { start: 0, duration: 24, sourceStart: 12 });
const returning = film.place(train, { start: 32, duration: 8 });

arrival.crop({ start: 6 });
assert.deepEqual(arrival.sourceTime(6), seconds(3, 4));
assert.deepEqual(arrival.sourceTime(seconds(13, 48)), seconds(37, 48));
arrival.move({ start: 9 });
arrival.slip({ sourceStart: 24 });
const short = film.files();

assert.throws(() => {
  arrival.replaceWindow({ start: 2, duration: 26, sourceStart: 24 });
}, RangeError);
assert.deepEqual(film.files(), short);

arrival.replaceWindow({ start: 2, duration: 26, sourceStart: 6 });
assert.deepEqual(returning.sourceTime(32), seconds(0));
writeFileSync('first.nothing', short.get('main.nothing')!);
for (const [name, data] of film.files()) writeFileSync(name, data);
