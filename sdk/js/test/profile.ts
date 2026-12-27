// A departure board and one camera move. The shared audit reads only the delivered files.
import { Composition, Scene, Shot, ratio, seconds } from 'libnothing';

const ink = '#132846FF';
const paper = '#FFF4D9FF';
const signal = '#FF703CFF';
const page = new Scene(320, 180, { fps: 24, background: ink });
const board = page.group({ at: [160, 90], opacity: 0.9 });
board.rect({ at: [0, 0], width: 260, height: 72, radius: 12, fill: paper });
const lamp = board.group({ at: [-104, 0] });
lamp.circle({ at: [0, 0], r: 8, fill: signal });
const line = board.text('Last train ', {
  at: [12, 8], font: 'Helvetica', weight: 700, size: 24, anchor: 'middle', fill: ink,
});
line.span('07', { fill: signal }).fill.hold([[0, signal], [6, ink], [12, signal]], { repeat: 2 });

board.x.linear([[0, 136], [12, 160]], { fill: 'freeze' });
board.y.hold([[0, 92], [seconds(1, 2), 90]]);
board.scaleX.linear([[0, 0.8], [12, 1]]);
board.scaleY.linear([[0, 0.8], [12, 1]]);
board.opacity.linear([[0, 0], [6, 1]], { fill: 'freeze' });
const flash = page.action('flash', { duration: 12 });
flash.linear(lamp.opacity, [[0, 1], [6, 0.2], [12, 1]]);
flash.play({ start: 0, rate: ratio(3, 2), repeat: 2, fadeIn: 2, fadeOut: 2 });
flash.play({ start: 24, fill: 'freeze' });

// Lay a grain of the author's own over the board, over one use of the shot and over the whole picture.
const grain = `fn effect(p: vec2f, color: vec4f, size: f32, ink: vec4f) -> vec4f {
    let dot = step(0.5, fract(p.x / size)) * step(0.5, fract(p.y / size));
    return mix(color, ink * color.a, 0.2 * dot);
}
`;
board.shader('grain.wgsl', { size: 2, ink }).size.linear([[0, 2], [12, 4]]);
page.camera('front', { center: [160, 90], zoom: 1, roll: 0 }).shader('grain.wgsl', { size: 3, ink });

const film = new Composition(320, 180, { fps: 24 });
const shot = new Shot('board', page.freeze(), { frames: 60 });
const sign = film.place(shot, { start: 0, duration: 48, sourceStart: 6 });
sign.delay('flash', { frames: 3 });
sign.x.linear([[0, 0], [47, -16]], { fill: 'freeze' });
sign.y.linear([[0, 0], [47, -9]], { fill: 'freeze' });
sign.scaleX.linear([[0, 1], [47, 1.1]], { fill: 'freeze' });
sign.scaleY.linear([[0, 1], [47, 1.1]], { fill: 'freeze' });

sign.shader('grain.wgsl', { size: 2, ink });

const files = [...film.files()].map(([name, bytes]) => [name, new TextDecoder().decode(bytes)]);
console.log(JSON.stringify({ ...Object.fromEntries(files), 'grain.wgsl': grain }));
