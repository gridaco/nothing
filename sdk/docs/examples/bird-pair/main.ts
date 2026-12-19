import { readFileSync, writeFileSync } from 'node:fs';
import { controls, ratio, Scene } from 'libnothing';

const source = 'bird-hop.nothing';
const info = controls(readFileSync(source));
const eye = info.parameters.get('blink');
if (!eye || info.fps?.compare(ratio(24, 1)) !== 0n || !info.actions.includes('hop')) {
  throw new Error('This cut needs a bird with blink and hop at 24 fps');
}

const scene = new Scene(416, 216, { fps: 24 });
scene.sequence(source, { start: 0, duration: 48 });
const right = scene.sequence(source, { start: 0, duration: 48, at: [208, 0] });
const first = scene.freeze();

right.delay('hop', { frames: 6 });
right.parameter('blink', [[10, eye.base], [14, eye.max], [18, eye.base]]);
writeFileSync('first.nothing', first.ncf());
writeFileSync('revised.nothing', scene.freeze().ncf());
