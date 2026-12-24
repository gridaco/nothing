// Type-check the emitted declarations as a consumer. Do not execute this file.
import {
  Composition, controls, type Drawing, type Filtered, type Keys, ratio, Scene, seconds, type Shader, Shot,
} from 'libnothing';
import { type NativeRuntime, resolveRuntime } from 'libnothing/runtime';

const runtime: NativeRuntime = resolveRuntime();
const path: string = runtime.executable;

const page = new Scene(416, 216, { fps: 24 });
const bird = page.sequence('bird-hop.nothing', { start: 0, duration: 48, at: [208, 0] });
page.sequence('bird-hop.nothing', { start: 0, duration: 48, sourceStart: seconds(1) });
// @ts-expect-error A linked source has its own frame rate.
page.sequence('bird-hop.nothing', { start: 0, duration: 48, sourceStart: 12 });
bird.crop({ start: seconds(1, 2) });
bird.crop({ end: 24 });
bird.move({ start: 6 });
const head: ReturnType<typeof seconds> = bird.sourceTime(6);
bird.slip({ sourceStart: head });
bird.replaceWindow({ start: seconds(1), duration: 24, sourceStart: head });
// @ts-expect-error A crop needs at least one edge.
bird.crop({});
// @ts-expect-error Supply an absolute in-point in seconds.
bird.slip({ sourceStart: 6 });
// @ts-expect-error Replacement must specify the complete selection.
bird.replaceWindow({ start: 8, duration: 16 });
bird.parameter('blink', [[0, 0], [seconds(1, 3), 1]]);
bird.parameter('blink', null);
bird.delay('hop', { frames: 6 });
bird.parameter('hop', 0);
bird.parameter('hop', null);
bird.delay('hop', { frames: 0 });
// @ts-expect-error The delay needs an explicit frame count, even when clearing.
bird.delay('hop', null);
// @ts-expect-error Omission cannot release a saved parameter.
bird.parameter('hop');
const frozen: Drawing = page.freeze();
const bytes: Uint8Array = frozen.ncf();
const info = controls(bytes);
const keyed: boolean | undefined = info.parameters.get('blink')?.keyed;
// @ts-expect-error Missing values must never clear the prior input.
bird.parameter('blink', undefined);
// @ts-expect-error A lookup is read-only.
info.parameters.clear();
// @ts-expect-error Frame counts are numbers.
bird.delay('hop', { frames: '6' });

const pencil = bird.shader('looks/pencil.wgsl', { amount: 0, paper: '#F6EFE0FF' });
pencil.amount.linear([[46, 0], [64, 1]], { fill: 'freeze' }).setKey({ frame: 64, value: 0.5 });
pencil.paper.hold([[0, '#F6EFE0FF'], [seconds(1, 2), '#102030FF']]);
// @ts-expect-error This control was not given.
pencil.amout.linear([[46, 0], [64, 1]]);
// @ts-expect-error A control that starts as a number takes numbers.
pencil.amount.linear([[46, 0], [64, '#102030FF']]);
// @ts-expect-error A control that starts as a color takes colors.
pencil.paper.setKey({ frame: 0, value: 1 });
// @ts-expect-error Key a control through its channel.
pencil.amount = 1;
// @ts-expect-error A control is a number or a color.
bird.shader('looks/pencil.wgsl', { on: true });
// @ts-expect-error A shader without controls has none to key.
bird.shader('looks/plain.wgsl').amount;
const front: Filtered = page.camera('front', { center: [null, 108], zoom: 1.25, roll: 3 });
const dusk: Shader<{ amount: number }> = front.shader('looks/dusk.wgsl', { amount: 0.5 });
// @ts-expect-error Give both coordinates, or null to follow the canvas.
page.camera('side', { center: [208] });
// @ts-expect-error A camera here holds still.
front.zoom.linear([[0, 1], [12, 2]]);

const slide = page.action('slide', { duration: 12 });
const keys: Keys = [[0, 5], [12, 45]];
const group = page.group();
const numerator: bigint = group.fps.numerator;
// @ts-expect-error The group inherits a read-only rate.
group.fps = ratio(24, 1);
const bound = slide.linear(group.x, keys);
bound.setKey({ frame: 12, value: 40 });
const stops = [[0, 5], [seconds(1, 2), 45]] as const;
group.y.hold(stops);
bird.parameter('blink', stops);
// @ts-expect-error Materialize keys as an array before passing them.
group.y.hold(stops.values());
// @ts-expect-error A key needs a time and value pair.
bird.parameter('blink', [[0, 1], [12]]);
// @ts-expect-error A returned track cannot create another track.
bound.hold(keys);
// @ts-expect-error Bind a property to an action, never a track.
slide.linear(bound, keys);
group.shader('looks/dusk.wgsl', { amount: 0 }).amount.linear(keys);
// @ts-expect-error Action tracks take exactly the target and keys.
slide.linear(page.group().x, keys, { repeat: 2 });
const play = slide.play({ start: seconds(1, 2), rate: ratio(3n, 2n), repeat: 2 });
play.retime({ fadeIn: 6, fadeOut: 0, fill: 'freeze' });
// @ts-expect-error Omit unchanged fields instead of passing undefined.
play.retime({ fadeOut: undefined });
// @ts-expect-error Only the supported fill modes may be used.
play.retime({ fill: 'hold' });
// @ts-expect-error A repeat count is an integer, never a flag.
play.retime({ repeat: false });
// @ts-expect-error Rates and times are different units.
play.retime({ rate: seconds(3, 2) });
// @ts-expect-error Keep times exact.
play.retime({ start: '1/2s' });

const film = new Composition(416, 216, { fps: 24 });
const shot = new Shot('bird', bytes, { frames: 48 });
const cat = film.place(shot, { start: 0, duration: 24, sourceStart: 12 });
cat.crop({ start: 6, end: 21 });
cat.move({ start: 9 });
cat.slip({ sourceStart: 24 });
cat.replaceWindow({ start: 2, duration: 26, sourceStart: 6 });
const sample: ReturnType<typeof seconds> = cat.sourceTime(seconds(1, 2));
// @ts-expect-error A checked placement accepts frame edges only.
cat.crop({ end: seconds(1) });
// @ts-expect-error A move takes a named start.
cat.move(9);
// @ts-expect-error Checked in-points are frame counts, even after sourceTime.
cat.slip({ sourceStart: sample });
// @ts-expect-error Replacement requires an integer frame duration.
cat.replaceWindow({ start: 2, duration: seconds(1), sourceStart: 6 });
const pan = cat.x.linear([[0, 0], [6, 2]]);
pan.setKey({ frame: 6, value: 4 });
cat.shader('looks/dusk.wgsl', { amount: 0 }).amount.linear([[0, 0], [6, 1]]);
// @ts-expect-error A single key edit must have exactly one address.
pan.setKey({ at: 6, frame: 6, value: 3 });
// @ts-expect-error A motion key needs a number.
pan.setKey({ at: 6, value: '4' });
// @ts-expect-error Only a known shot can provide a composition layer.
film.place(bytes, { start: 0, duration: 24 });
// @ts-expect-error Composition in-points use source frames.
film.place(shot, { start: 0, duration: 24, sourceStart: seconds(1) });
