// Exercise the supported board edits using the same handles after every refusal.
import { Scene, seconds } from 'libnothing';

const page = new Scene(320, 180, { fps: 24 });
const save = () => new TextDecoder().decode(page.freeze().ncf());
function refused(edit: () => void, reason: RegExp, capture = save) {
  const before = capture();
  try {
    edit();
  } catch (error) {
    if (!(error instanceof Error && reason.test(error.message))) throw error;
    if (capture() !== before) throw new Error('Rejected edit changed the board');
    return;
  }
  throw new Error('Unexpected success for ' + reason);
}

const ink = '#132846FF';
const paper = '#FFF4D9FF';
const red = '#FF703CFF';
const board = page.group({ at: [160, 90] });
refused(() => board.group({ opacity: 2 }), /Opacity/);
const sign = board.group({ opacity: 0.9 });
const card = { at: [0, 0] as const, width: 260, height: 72, radius: 12, fill: paper };
refused(() => sign.rect({ ...card, radius: -1 }), /radius/);
refused(() => sign.rect({ ...card, fill: '#FFF4D9' }), /RRGGBBAA/);
sign.rect(card);
const style = { at: [0, 8], font: 'Arial', size: 24, weight: 400, anchor: 'middle', fill: ink } as const;
refused(() => sign.text('A & B\n', style), /single-line/);
const line = sign.text('A & B\t', style);
refused(() => line.span('07\n', { fill: red }), /single-line/);
const number = line.span('07\t', { fill: red });
const flash = number.fill.hold([[0, red], [6, ink], [12, red]]);
refused(() => flash.setKey({ frame: 6, value: '#FFCC44' }), /RRGGBBAA/);
flash.setKey({ frame: 6, value: '#FFCC44FF' });

board.x.linear([[0, 120], [6, 160]], { repeat: 1 });
const correction = board.x.hold([[0, 120], [seconds(1, 4), 160]], { overlap: true, fill: 'freeze' });
refused(() => board.x.setKey({ frame: 6, value: 156 }), /multiple/);
refused(() => correction.setKey({ frame: 6, value: 156 }), /seconds/);
correction.setKey({ at: seconds(1, 4), value: 156 });
const pulse = page.action('pulse', { duration: 12 });
pulse.linear(sign.opacity, [[0, 1], [6, 0.7], [12, 1]]);
pulse.play({ start: 0 });
const last = pulse.play({ start: 24, fadeOut: 6 });
refused(() => last.retime({ start: seconds(5, 4), fill: 'freeze' }), /fade/);
last.retime({ start: seconds(5, 4), fill: 'freeze', fadeOut: 0 });

const film = new Scene(320, 180, { fps: 24 });
const take = film.sequence('board.nothing', { start: 3, duration: 15, sourceStart: seconds(1, 24) });
film.sequence('board.nothing', { start: 24, duration: 12 });
const capture = () => new TextDecoder().decode(film.freeze().ncf());
refused(() => take.crop({ start: 18 }), /crop/, capture);
take.crop({ start: 6 });
console.log(JSON.stringify({ board: save(), main: capture() }));
