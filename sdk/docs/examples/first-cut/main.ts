import { writeFileSync } from 'node:fs';
import { Scene, type Track } from 'libnothing';

const scene = new Scene(160, 90, { fps: 24 });
const light = scene.group({ at: [24, 45] });
light.circle({ at: [0, 0], r: 6, fill: '#FF8054FF' });
const travel: Track<number> = light.x.linear(
  [[0, 24], [12, 136]], { fill: 'freeze' },
);
const first = scene.freeze();
travel.setKey({ frame: 12, value: 96 });
const revised = scene.freeze();

writeFileSync('first.nothing', first.ncf());
writeFileSync('revised.nothing', revised.ncf());
