import { writeFileSync } from 'node:fs';
import { Scene, ratio, seconds } from 'libnothing';

const scene = new Scene(160, 90, { fps: 24, background: '#191636FF' });
const ground = scene.group();
ground.rect({ at: [80, 78], width: 36, height: 4, radius: 2, fill: '#564F7EFF' });
const ball = scene.group({ at: [80, 68] });
ball.circle({ at: [0, 0], r: 8, fill: '#FF8054FF' });
ball.circle({ at: [-3, -3], r: 2, fill: '#FFF1BDFF' });

const hop = scene.action('hop', { duration: 12 });
hop.linear(ball.y, [[0, 68], [6, 20], [12, 68]]);
hop.play({ start: 0 });
const again = hop.play({ start: seconds(1, 2) });
const first = scene.freeze();

again.retime({ start: 16, rate: ratio(3, 2) });
writeFileSync('first.nothing', first.ncf());
writeFileSync('revised.nothing', scene.freeze().ncf());
