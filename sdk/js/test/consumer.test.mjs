import assert from 'node:assert/strict';
import { copyFileSync, mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import { pathToFileURL } from 'node:url';
import * as authoring from 'libnothing';
import { Composition, controls, ratio, Scene, seconds, Shot } from 'libnothing';
import { resolveRuntime } from 'libnothing/runtime';
import { executableName, hostTarget, selectorDependencies, targets } from '../native-targets.js';

const page = () => new Scene(120, 40, { fps: 24 });
const source = (drawing) => new TextDecoder().decode(drawing.ncf());

test('The optional native runtime has a separate entry point', () => {
  assert.equal(typeof resolveRuntime, 'function');
  assert.equal('resolveRuntime' in authoring, false);
});

const runtimeVersion = '0.1.0';

async function runtimeFixture(context, optionalDependencies) {
  const staging = realpathSync(mkdtempSync(join(tmpdir(), 'nothing-runtime-')));
  context.after(() => rmSync(staging, { recursive: true, force: true }));
  writeFileSync(join(staging, 'package.json'), JSON.stringify({
    name: 'libnothing', version: runtimeVersion, type: 'module', optionalDependencies,
  }));
  for (const file of ['runtime.js', 'native-targets.js', 'native-packages.json']) {
    copyFileSync(new URL('../' + file, import.meta.url), join(staging, file));
  }
  const { resolveRuntime } = await import(pathToFileURL(join(staging, 'runtime.js')));
  const install = ({ name = targets[hostTarget()].name, version = runtimeVersion } = {}) => {
    const packagePath = join(staging, 'node_modules', name);
    const directory = join(packagePath, 'native');
    mkdirSync(directory, { recursive: true });
    writeFileSync(join(packagePath, 'package.json'), JSON.stringify({ name, version }));
    return directory;
  };
  return { resolveRuntime, install };
}

test('The selector requires the exact runtime package and all canonical entry files', async (context) => {
  if (!targets[hostTarget()]) return context.skip('unsupported native target');
  const { resolveRuntime, install } = await runtimeFixture(context, selectorDependencies(runtimeVersion));
  install({ name: '@nothing-sdk/other-' + hostTarget() });
  assert.throws(resolveRuntime, /runtime is missing/);
  const directory = install();
  const put = (name) => writeFileSync(join(directory, name), '', { mode: 0o755 });
  put('other-runtime.json');
  put(executableName('other-host'));
  put(executableName('other'));
  assert.throws(resolveRuntime, { code: 'ENOENT', path: join(directory, 'nothing-runtime.json') });
  put('nothing-runtime.json');
  assert.throws(resolveRuntime, { code: 'ENOENT', path: join(directory, executableName('nothing')) });
  put(executableName('nothing'));
  const executable = join(directory, executableName('nothing-host'));
  assert.throws(resolveRuntime, { code: 'ENOENT', path: executable });
  put(executableName('nothing-host'));
  assert.deepEqual(resolveRuntime(), { directory, executable, version: runtimeVersion });
});

test('The selector rejects foreign, mixed or mismatched dependency pins', async (context) => {
  if (!targets[hostTarget()]) return context.skip('unsupported native target');
  const canonical = selectorDependencies(runtimeVersion);
  const absentTarget = '@nothing-sdk/runtime-darwin-arm64';
  const mixed = { ...canonical, '@nothing-sdk/other-darwin-arm64': runtimeVersion };
  delete mixed[absentTarget];
  const foreign = Object.fromEntries(Object.keys(canonical).map(name => [name.replace('/runtime-', '/other-'), runtimeVersion]));
  for (const deps of [mixed, foreign, { ...canonical, [absentTarget]: '0.0.9' },
    { ...canonical, [absentTarget]: '^' + runtimeVersion }]) {
    const { resolveRuntime, install } = await runtimeFixture(context, deps);
    install();
    assert.throws(resolveRuntime, /invalid native dependencies or version pins/);
  }
  const { resolveRuntime, install } = await runtimeFixture(context, canonical);
  install({ version: '0.0.9' });
  assert.throws(resolveRuntime, /does not match the selector version/);
});

test('An action can be retimed without changing a previous snapshot', () => {
  const scene = page();
  const dot = scene.group();
  dot.circle({ at: [10, 20], r: 5, fill: '#FF8054FF' });
  const slide = scene.action('slide', { duration: 12 });
  const keys = [[0, 5], [12, 45]];
  assert.throws(() => slide.linear(dot.x, keys, { repeat: 2 }), /target and keys/);
  slide.linear(dot.x, keys);
  slide.play({ start: 0 });
  const again = slide.play({ start: seconds(1, 2), rate: ratio(3, 2), repeat: 2 });
  const approved = scene.freeze();
  const initial = source(approved);
  again.retime({ start: seconds(1), rate: ratio(2n ** 53n + 1n, 2n ** 53n) });
  assert.equal(source(approved), initial);
  assert.equal(
    source(scene.freeze()),
    initial
      .replace('begin="1/2s"', 'begin="1s"')
      .replace('rate="3/2"', 'rate="9007199254740993/9007199254740992"'),
  );
});

test('Reject dimensions rounded to zero and preserve literal text inside span markup', () => {
  assert.throws(() => new Scene(2 ** -150, 40, { fps: 24 }), /positive/);
  const scene = page();
  const label = scene.group();
  const ink = { fill: '#FFFFFFFF' };
  const style = { at: [60, 20], font: 'A & B', size: 16, weight: 700, anchor: 'middle', ...ink };
  const blank = scene.freeze().ncf();
  assert.throws(() => label.text('A\u2028B', style), /single-line/);
  assert.throws(() => label.text('Hello', { ...style, size: 2 ** -150 }), /positive/);
  assert.deepEqual(scene.freeze().ncf(), blank);
  const text = label.text('A & B ', style);
  const accent = text.span('<3', ink);
  accent.fill.hold([[0, '#FF8054FF'], [12, '#FFFFFFFF']]);
  const xml = source(scene.freeze());
  assert.match(xml, /font-family="A &amp; B"/);
  assert.match(xml, />A &amp; B <span>&lt;3<fill>/);
  assert.deepEqual(controls(scene.freeze()).actions, []);
});

test('Literal tabs survive in text and span copy without admitting line breaks', () => {
  const scene = page();
  const label = scene.group();
  const ink = { fill: '#FFFFFFFF' };
  const style = { at: [60, 20], font: 'Arial', size: 16, weight: 400, anchor: 'middle', ...ink };
  const blank = scene.freeze().ncf();
  assert.throws(() => label.text('Title', { ...style, font: 'A\tB' }), TypeError);
  assert.throws(() => label.text('Title\n', style), /single-line/);
  assert.deepEqual(scene.freeze().ncf(), blank);
  const text = label.text('\tA & B\t', style);
  const before = scene.freeze().ncf();
  for (const invalid of ['\x08', '\x0a', '\r', '\u0085', '\u2028', '\u2029']) {
    assert.throws(() => text.span('07' + invalid, ink), /single-line/);
    assert.deepEqual(scene.freeze().ncf(), before);
  }
  text.span('07\t', ink);
  assert.match(source(scene.freeze()), />\tA &amp; B\t<span>07\t<fill>/);
});

test('A shader keeps the order of its steps and one track for each control', () => {
  const scene = page();
  const sign = scene.group();
  const pencil = sign.shader('../looks/pencil.wgsl', { amount: 0, paper: '#F6EFE0FF' });
  assert.deepEqual(Object.keys(pencil), ['amount', 'paper']);
  assert.throws(() => { pencil.amount = 1; }, TypeError);
  assert.deepEqual(sign.shader('./GRAIN.WGSL'), {});
  pencil.amount.linear([[46, 0], [64, 1]], { fill: 'freeze' });
  const paper = pencil.paper.hold([[0, '#F6EFE0FF'], [seconds(1, 2), '#102030FF']], { repeat: 2 });
  const before = source(scene.freeze());
  assert.equal(before.match(/<filter>/g).length, 1);
  assert.match(before, /<shader href="\.\.\/looks\/pencil\.wgsl">[^]*<\/shader>\s*<shader href="\.\/GRAIN\.WGSL" \/>/);
  assert.match(before, /<param name="amount" value="0">\s*<animate attributeName="value" fill="freeze">/);
  pencil.amount.setKey({ frame: 64, value: 0.75 });
  paper.setKey({ at: seconds(1, 2), value: '#FF0000FF' });
  assert.equal(source(scene.freeze()), before
    .replace('frame="64" value="1"', 'frame="64" value="0.75"')
    .replace('#102030FF', '#FF0000FF'));
});

test('A refused shader names the control and leaves the drawing alone', () => {
  const scene = page();
  const sign = scene.group();
  const lift = scene.action('lift', { duration: 8 });
  lift.play({ start: 0 });
  const blank = source(scene.freeze());
  for (const [reason, href, controls] of [
    [/relative \.wgsl/, 'pencil.glsl'],
    [/relative \.wgsl/, '/looks/pencil.wgsl'],
    [/relative \.wgsl/, 7],
    [/value for each control/, 'a.wgsl', null],
    [/value for each control/, 'a.wgsl', [1]],
    [/^amount: /, 'a.wgsl', { size: 1, amount: undefined }],
    [/^amount: /, 'a.wgsl', { amount: true }],
    [/^amount: /, 'a.wgsl', { amount: 2n }],
    [/^amount: .*finite/, 'a.wgsl', { amount: NaN }],
    [/^paper: .*RRGGBBAA/, 'a.wgsl', { paper: 'red' }],
    [/^"loop" .*reserves/, 'a.wgsl', { loop: 1 }],
    [/^"bounds" .*its box/, 'a.wgsl', { bounds: 1 }],
    [/^"nothing_ink" .*begin with nothing_/, 'a.wgsl', { nothing_ink: '#FFFFFFFF' }],
  ]) {
    assert.throws(() => sign.shader(href, controls), { name: 'TypeError', message: reason });
    assert.equal(source(scene.freeze()), blank);
  }
  // Names that a plain object already has are ordinary controls.
  const odd = sign.shader('a.wgsl', { constructor: 1, name: 2, toString: 3, length: 4 });
  for (const control of Object.values(odd)) control.linear([[0, 1], [6, 2]]);
  const { amount, paper } = sign.shader('a.wgsl', { amount: 0, paper: '#FFFFFFFF' });
  const track = amount.linear([[0, 0], [8, 1]]);
  const before = source(scene.freeze());
  assert.equal(before.match(/<param [^>]*>\s*<animate/g).length, 5);
  for (const [reason, change] of [
    [/^amount keys\[1\]\.value: amount holds a number/, () => amount.hold([[0, 0], [8, '#FFFFFFFF']], { overlap: true })],
    [/^paper keys\[0\]\.value: paper holds a color/, () => paper.hold([[0, 1], [8, '#FFFFFFFF']])],
    [/amount already has a track/, () => amount.hold([[0, 0], [8, 1]])],
    [/No amount key at 4f/, () => amount.setKey({ frame: 4, value: 1 })],
    [/paper has no track/, () => paper.setKey({ frame: 4, value: '#FFFFFFFF' })],
    [/finite/, () => track.setKey({ frame: 8, value: Infinity })],
    [/group property/, () => lift.linear(amount, [[0, 0], [8, 1]])],
  ]) {
    assert.throws(change, { message: reason });
    assert.equal(source(scene.freeze()), before);
  }
});

test('One still camera frames the scene and takes a shader', () => {
  const scene = page();
  const blank = source(scene.freeze());
  for (const [reason, name, options] of [
    [/camera name/, 'front view'],
    [/^zoom: .*positive/, 'front', { zoom: 0 }],
    [/^roll: .*finite/, 'front', { roll: Infinity }],
    [/^center\[1\]: .*finite/, 'front', { center: [60, '20'] }],
    [/center/, 'front', { center: 60 }],
    [/centre/, 'front', { centre: [60, 20] }],
  ]) {
    assert.throws(() => scene.camera(name, options), { message: reason });
    assert.equal(source(scene.freeze()), blank);
  }
  const front = scene.camera('front', { center: [null, 12], zoom: 1.5 });
  assert.match(source(scene.freeze()), /<scene [^>]*camera="front">\s*<camera id="front" center-y="12" zoom="1.5" roll="0" \/>/);
  assert.throws(() => scene.camera('side'), /already has camera front/);
  front.shader('dusk.wgsl', { amount: 0.5 }).amount.linear([[0, 0], [24, 1]]);
  assert.match(source(scene.freeze()), /<camera [^>]*>\s*<filter>\s*<shader href="dusk.wgsl">/);
  assert.equal(source(new Scene(120, 40, { fps: 24 }).freeze()), blank);
});

test('A shot captures supplied bytes and isolates the controls of each placement', () => {
  const original = Buffer.from(
    '<scene frame-rate="24"><action id="hop"/><group>' +
      '<morph id="blink" min="0" max="1"><animate/></morph>' +
      '<morph id="tail" min="-1" max="1"/><spring morphs="tail"/></group></scene>',
  );
  const expected = Uint8Array.from(original);
  const shot = new Shot('bird', original, { frames: 48 });
  original.fill(0);
  assert.deepEqual(shot.info.actions, ['hop']);
  assert.deepEqual([...shot.info.parameters.keys()], ['blink']);
  assert.equal(shot.info.parameters.get('blink').keyed, true);
  const film = new Composition(416, 216, { fps: 24 });
  const first = film.place(shot, { start: 0, duration: 24 });
  const second = film.place(shot, { start: 24, duration: 24 });
  const bare = film.files();
  second.delay('hop', { frames: 6 });
  second.parameter('blink', [[0, 0], [8, 1], [12, 0]]);
  const saved = film.files();
  assert.deepEqual(saved.get('bird.nothing'), expected);
  const main = new TextDecoder().decode(saved.get('main.nothing'));
  assert.equal(main.match(/<performance/g).length, 1);
  assert.match(main, /inputs="blink=0@0f,1@8f,0@12f hop.delay=6f"/);
  saved.get('bird.nothing').fill(0);
  assert.throws(() => first.delay('skip', { frames: 2 }), /skip/);
  assert.throws(() => first.parameter('tail', 1), /tail/);
  second.delay('hop', { frames: 0 });
  second.parameter('blink', null);
  assert.deepEqual(film.files(), bare);
});

test('Control discovery rejects invalid bytes, declarations and duplicate inputs', () => {
  assert.throws(() => controls(new Uint8Array([0xff])));
  for (
    const xml of [
      '<!DOCTYPE scene><scene/>',
      '<?test noop?><scene/>',
      '<scene frame-rate="0"/>',
      '<scene frame-rate="24"><action id="hop"/><action id="hop"/></scene>',
      '<scene><group><morph id="wink" min="0" max="1"><drive/></morph></group></scene>',
      '<scene><group><morph id="wink" min="0" max="1" weight="2"/></group></scene>',
    ]
  ) assert.throws(() => controls(Buffer.from(xml)));
});

test('keep different instants even when floating seconds coincide', () => {
  const scene = new Scene(120, 40, { fps: ratio(30000, 1001) });
  const x = scene.group().x;
  const before = scene.freeze().ncf();
  assert.throws(() => x.linear([[1, 0], [seconds(1001, 30000), 1]]));
  assert.deepEqual(scene.freeze().ncf(), before);

  // 1001/30000 + 10^-30, in lowest terms.
  const n = 1001n * 10n ** 26n + 3n;
  const d = 3n * 10n ** 30n;
  x.linear([[1, 0], [seconds(n, d), 1]]);
  assert.ok(source(scene.freeze()).includes(`time="${n}/${d}s"`));
});

test('refuse lossy conversions before writing', () => {
  const scene = page();
  const marker = scene.group();
  const slide = scene.action('slide', { duration: 12 });
  const play = slide.play({ start: 0 });
  const before = scene.freeze().ncf();
  for (const bad of [true, 0.5, -1, '1', 2 ** 32]) {
    assert.throws(() => play.retime({ start: bad }));
  }
  for (const make of [seconds, ratio]) {
    for (const bad of [0, -1, 2 ** 53]) assert.throws(() => make(1, bad));
    assert.throws(() => make(2 ** 53, 1));
  }
  assert.throws(() => marker.circle({ at: [0, Infinity], r: 5, fill: '#FF8054FF' }));
  assert.deepEqual(scene.freeze().ncf(), before);
});

test('omitted fields survive retiming, explicit zero is saved', () => {
  const scene = page();
  const slide = scene.action('slide', { duration: 12 });
  const play = slide.play({ start: 0, rate: ratio(3, 2), repeat: 2, fadeOut: seconds(2, 4) });
  const first = source(scene.freeze());
  assert.ok(first.includes('begin="0f"') && first.includes('fade-out="1/2s"'));
  play.retime({ start: 3 });
  assert.equal(source(scene.freeze()), first.replace('begin="0f"', 'begin="3f"'));
  play.retime({ fadeOut: 0 });
  assert.ok(source(scene.freeze()).includes('fade-out="0f"'));
});

test('an explicit undefined cannot silently reset an existing field', () => {
  const scene = page();
  const slide = scene.action('slide', { duration: 12 });
  const play = slide.play({ start: 0, rate: ratio(3, 2), repeat: 2, fadeOut: seconds(1, 4) });
  const approved = scene.freeze().ncf();
  for (const field of ['repeat', 'rate', 'fadeOut']) {
    assert.throws(() => play.retime({ start: 8, [field]: undefined }), /undefined/i);
    assert.deepEqual(scene.freeze().ncf(), approved);
  }
});

test('A link accepts sourceStart only in seconds and defaults to zero', () => {
  const scene = page();
  const before = scene.freeze().ncf();
  const link = (options) => scene.sequence('bird-hop.nothing', { start: 0, duration: 48, ...options });
  for (const sourceStart of [0, true, null, undefined, ratio(1, 2), '1s']) {
    assert.throws(() => link({ sourceStart }), { name: 'TypeError', message: /sourceStart/ });
  }
  assert.deepEqual(scene.freeze().ncf(), before);
  assert.deepEqual(link().sourceTime(0), seconds(0));
  assert.deepEqual(link({ sourceStart: seconds(1) }).sourceTime(0), seconds(1));
  assert.match(source(scene.freeze()), /source-start="1s"/);
});

test('A linked crop preserves exact bounds and the authored unit whenever possible', () => {
  const scene = page();
  const lamp = scene.sequence('lamp.nothing', { start: seconds(1, 48), duration: 24 });
  const original = scene.freeze();
  const before = source(original);
  lamp.crop({ end: seconds(49, 48) });
  assert.equal(source(scene.freeze()), before);
  lamp.crop({ start: 6 });
  assert.match(source(scene.freeze()), /begin="6f" dur="37\/48s" source-start="11\/48s"/);
  assert.deepEqual(lamp.sourceTime(6), seconds(11, 48));
  assert.deepEqual(lamp.sourceTime(seconds(1)), seconds(47, 48));
  assert.throws(() => lamp.sourceTime(seconds(49, 48)), RangeError);
  lamp.crop({ start: seconds(1, 4), end: 24 });
  assert.match(source(scene.freeze()), /begin="6f" dur="3\/4s" source-start="11\/48s"/);
  lamp.replaceWindow({ start: 6, duration: 18, sourceStart: seconds(11, 48) });
  lamp.crop({ start: seconds(1, 2), end: 21 });
  assert.match(source(scene.freeze()), /begin="1\/2s" dur="9f" source-start="23\/48s"/);
  assert.equal(source(original), before);
});

test('A linked crop keeps the first excluded instant exact at a fractional frame rate', () => {
  const scene = new Scene(120, 40, { fps: ratio(24000, 1001) });
  const lamp = scene.sequence('lamp.nothing', { start: seconds(1, 10), duration: 21 });
  lamp.crop({ start: 6 });
  assert.match(source(scene.freeze()), /begin="6f" dur="1161\/1600s" source-start="601\/4000s"/);
  const d = 10n ** 30n;
  const last = seconds(7807n * d - 1n, 8000n * d);
  assert.deepEqual(lamp.sourceTime(last), seconds(7007n * d - 1n, 8000n * d));
  assert.throws(() => lamp.sourceTime(seconds(7807, 8000)), RangeError);
});

test('A link retains its position, order and controls through edits and failed retries', () => {
  const scene = page();
  const link = scene.sequence('bird.nothing', { start: 0, duration: 24, at: [2, 3] });
  link.delay('hop', { frames: 7 });
  const other = scene.sequence('bird.nothing', { start: 32, duration: 8 });
  const original = source(scene.freeze());
  link.crop({ end: 18 });
  link.move({ start: seconds(1) });
  link.slip({ sourceStart: seconds(1, 2) });
  assert.deepEqual(link.sourceTime(25), seconds(13, 24));
  const edited = source(scene.freeze());
  assert.equal(edited, original.replace('begin="0f" dur="24f" source-start="0s"',
    'begin="1s" dur="18f" source-start="1/2s"'));
  for (const fail of [
    () => link.crop({}), () => link.crop({ start: undefined, end: 36 }),
    () => link.move({ start: true }), () => link.slip({ sourceStart: 0 }),
    () => link.replaceWindow({ start: 2, duration: 26 }),
    () => link.replaceWindow({ start: 2, duration: 26, sourceStart: 24 }),
  ]) assert.throws(fail, TypeError);
  assert.throws(() => link.crop({ start: 23 }), RangeError);
  assert.throws(() => link.crop({ end: 24 }), RangeError);
  assert.throws(() => link.replaceWindow({ start: 2, duration: seconds(0), sourceStart: seconds(1) }), RangeError);
  assert.equal(source(scene.freeze()), edited);
  // A path has no declared source length. Only each authored frame field must fit.
  link.replaceWindow({ start: 2, duration: 26, sourceStart: seconds(1) });
  assert.deepEqual(link.sourceTime(27), seconds(49, 24));
  link.move({ start: 0xffff_ffff });
  link.delay('hop', { frames: 0 });
  assert.doesNotMatch(source(scene.freeze()), /performance/);
  assert.deepEqual(other.sourceTime(32), seconds(0));
});

test('a fade overrun of 10^-30 seconds must still fail', () => {
  const scene = page();
  const slide = scene.action('slide', { duration: 12 });
  const play = slide.play({ start: 0, fadeIn: 6, fadeOut: seconds(1, 4) });
  const before = scene.freeze().ncf();
  const scale = 10n ** 30n;
  assert.throws(() => play.retime({ start: 8, fadeOut: seconds(scale / 4n + 1n, scale) }));
  assert.deepEqual(scene.freeze().ncf(), before);
  play.retime({ fadeOut: seconds(scale / 4n - 1n, scale) });
  assert.notDeepEqual(scene.freeze().ncf(), before);
});

test('a parameter and delay may share a name and clear independently', () => {
  const scene = page();
  const copy = scene.sequence('actor.nothing', { start: 0, duration: 48 });
  const bare = scene.freeze().ncf();
  copy.delay('turn', { frames: 6 });
  const delayed = scene.freeze().ncf();
  copy.parameter('turn', 0);
  const pinned = scene.freeze().ncf();
  assert.notDeepEqual(pinned, delayed);
  assert.ok(source(scene.freeze()).includes('turn.delay=6f'));
  assert.throws(() => copy.parameter('turn'));
  assert.throws(() => copy.parameter('turn', undefined));
  assert.deepEqual(scene.freeze().ncf(), pinned);
  copy.delay('turn', { frames: 0 });
  assert.ok(source(scene.freeze()).includes('turn=0'));
  copy.delay('turn', { frames: 6 });
  copy.parameter('turn', null);
  assert.deepEqual(scene.freeze().ncf(), delayed);
  copy.delay('turn', { frames: 0 });
  assert.deepEqual(scene.freeze().ncf(), bare);
});

test('caller arrays and returned bytes cannot edit a take', () => {
  const scene = page();
  const copy = scene.sequence('bird-hop.nothing', { start: 0, duration: 48 });
  const keys = [[0, 0], [8, 1]];
  copy.parameter('blink', keys);
  const approved = scene.freeze();
  const expected = approved.ncf().slice();
  keys[1][1] = 0;
  keys.length = 0;
  approved.ncf().fill(0);
  assert.deepEqual(scene.freeze().ncf(), expected);
  copy.parameter('blink', null);
  assert.notDeepEqual(scene.freeze().ncf(), expected);
  assert.deepEqual(approved.ncf(), expected);
});

test('Partial key arrays and pairs leave the draft available for another take', () => {
  class Cursor extends Array {
    position = 0;
    [Symbol.iterator]() { return this; }
    next() {
      return this.position < this.length ? { value: this[this.position++] } : { done: true };
    }
  }
  class Short extends Array {
    *[Symbol.iterator]() { yield this[0]; }
  }
  class Replay extends Array {
    [Symbol.iterator]() {
      assert.equal(this.read, undefined);
      this.read = true;
      return super[Symbol.iterator]();
    }
  }
  const scene = page();
  const dot = scene.group();
  const hop = scene.action('hop', { duration: 12 });
  hop.play({ start: 0 });
  const bird = scene.sequence('bird.nothing', { start: 0, duration: 24 });
  bird.parameter('blink', 0);
  const before = scene.freeze().ncf();
  const keys = [[0, 0], [12, 1]];
  for (const [use, data, field] of [
    [(rows) => dot.x.linear(rows), keys, /keys/],
    [(row) => hop.linear(dot.y, [keys[0], row]), keys[1], /keys\[1\]/],
    [(rows) => bird.parameter('blink', rows), keys, /keys/],
    [(at) => scene.group({ at }), [2, 4], /at/],
  ]) {
    const pending = new Cursor(...data);
    pending.next();
    assert.throws(() => use(pending), { name: 'TypeError', message: field });
    assert.equal(pending.position, 1);
    assert.throws(() => use(new Short(...data)), { name: 'RangeError', message: field });
    assert.deepEqual(scene.freeze().ncf(), before);
  }
  dot.x.linear(new Replay(...keys));
  hop.linear(dot.y, [keys[0], new Replay(...keys[1])]);
  bird.parameter('blink', [keys[1]]);
  const xml = source(scene.freeze());
  assert.equal(xml.match(/<key /g).length, 4);
  assert.match(xml, /blink=1@12f/);
});

test('Show the faulty key before suggesting overlap on a valid second track', () => {
  const scene = page();
  const x = scene.group().x;
  const keys = [[0, 1], [6, 2]];
  const track = x.linear(keys);
  const before = scene.freeze().ncf();
  assert.throws(() => x.hold(keys.values()), { name: 'TypeError', message: /array/ });
  assert.throws(() => x.hold([[0, 1]]), { name: 'RangeError', message: /at least 2/ });
  assert.throws(() => x.hold([[0, 1], [6]]), { name: 'TypeError', message: /keys\[1\].*value/ });
  assert.throws(() => x.hold([[0, 1], [true, 2]]), { name: 'TypeError', message: /keys\[1\].*frame/ });
  assert.throws(() => x.hold([[0, 1], [1.5, 2]]), { name: 'TypeError', message: /keys\[1\].*frame/ });
  assert.throws(() => x.hold([[0, 1], [-1, 2]]), { name: 'RangeError', message: /keys\[1\].*frame/ });
  assert.throws(() => x.hold([[0, 1], [6, 'two']]), { name: 'TypeError', message: /keys\[1\].value/ });
  assert.throws(() => x.hold([[6, 1], [seconds(1, 4), 2]]),
    { name: 'RangeError', message: /keys\[1\].*increase.*keys\[0\].*24 fps/ });
  assert.throws(() => x.hold(keys), /overlap/);
  assert.deepEqual(scene.freeze().ncf(), before);
  track.setKey({ frame: 6, value: 3 });
  assert.match(source(scene.freeze()), /frame="6" value="3"/);
});

test('repair an incomplete action while keeping ownership local', () => {
  const scene = page();
  const other = page();
  const local = scene.group();
  const foreign = other.group();
  const original = scene.freeze();
  const previous = original.ncf();
  const otherBytes = other.freeze().ncf();
  const hop = scene.action('hop', { duration: 12 });
  assert.throws(() => scene.freeze(), /hop/);
  hop.play({ start: 0 });
  const repaired = scene.freeze();
  assert.match(source(repaired), /<play [^>]*begin="0f"/);
  assert.deepEqual(original.ncf(), previous);
  const keys = [[0, 0], [12, 5]];
  assert.throws(() => hop.linear(foreign.x, keys));
  assert.deepEqual(scene.freeze().ncf(), repaired.ncf());
  assert.deepEqual(other.freeze().ncf(), otherBytes);
  hop.linear(local.x, keys);
  assert.deepEqual(controls(original).actions, []);
  assert.deepEqual(controls(repaired).actions, ['hop']);
  assert.deepEqual(original.ncf(), previous);
  assert.notDeepEqual(scene.freeze().ncf(), repaired.ncf());
});

test('An action track edits the gesture, a play edits just its own occurrence', () => {
  function signal(peak = 120, start = 48) {
    const scene = new Scene(160, 90, { fps: 24 });
    const lamp = scene.group({ at: [24, 45] });
    lamp.circle({ at: [0, 0], r: 6, fill: '#FF0000FF' });
    const hop = scene.action('hop', { duration: 12 });
    const bounce = hop.linear(lamp.x, [[0, 24], [6, peak], [12, 24]]);
    hop.play({ start: 24 });
    const again = hop.play({ start });
    return { scene, lamp, hop, bounce, again };
  }

  const { scene, lamp, hop, bounce, again } = signal();
  const original = scene.freeze();
  const before = original.ncf();
  assert.throws(() => lamp.x.setKey({ frame: 6, value: 72 }), /hop.*returned track.*setKey/i);
  assert.throws(() => bounce.hold([[0, 60], [8, 50]], { overlap: true }), TypeError);
  assert.throws(() => hop.linear(bounce, [[0, 60], [8, 50]]), { name: 'TypeError', message: /property/i });
  assert.deepEqual(scene.freeze().ncf(), before);

  bounce.setKey({ frame: 6, value: 72 });
  assert.deepEqual(scene.freeze().ncf(), signal(72).scene.freeze().ncf());
  again.retime({ start: 54 });
  assert.deepEqual(scene.freeze().ncf(), signal(72, 54).scene.freeze().ncf());
  assert.deepEqual(original.ncf(), before);
});

test('Only a sole ordinary track allows a property edit, even at a unique key', () => {
  const scene = page();
  const x = scene.group().x;
  assert.throws(() => x.setKey({ frame: 6, value: 20 }), /no track/);
  const base = x.linear([[0, 2], [6, 8]]);
  x.setKey({ frame: 6, value: 10 });
  const accent = x.hold([[2, 3], [4, 5]], { overlap: true });
  const both = source(scene.freeze());
  assert.match(both, /frame="6" value="10"/);
  assert.throws(() => x.setKey({ frame: 6, value: 20 }), /multiple tracks/i);
  assert.equal(source(scene.freeze()), both);
  base.setKey({ frame: 6, value: 20 });
  accent.setKey({ frame: 4, value: 12 });
  assert.equal(
    source(scene.freeze()),
    both.replace('value="10"', 'value="20"').replace('value="5"', 'value="12"'),
  );
});

test('A borrowed group can preflight an exact fade while an unfinished action blocks freezing', () => {
  function indicator(parent, end) {
    const { numerator, denominator } = parent.fps;
    const start = seconds(6n * denominator, numerator);
    if (start.value.compare(end.value) >= 0n) throw new RangeError('Choose a later end');
    const lamps = parent.group();
    const fade = lamps.opacity.linear([[6, 0.25], [end, 1]], { fill: 'freeze' });
    for (const [x, when] of [[8, 6], [24, end]]) {
      const dot = lamps.group({ at: [x, 8] });
      dot.circle({ at: [0, 0], r: 6, fill: '#FF3459FF' });
      dot.opacity.hold([[0, 0], [when, 1]], { fill: 'freeze' });
    }
    return fade;
  }

  for (const [fps, retry] of [[24, false], [ratio(48000, 2002), false], [12, true], [10, true]]) {
    const scene = new Scene(32, 16, { fps });
    const pending = scene.action('later', { duration: 2 });
    const parent = scene.group().group();
    assert.throws(() => scene.freeze(), /later/);
    assert.deepEqual(parent.fps, typeof fps === 'number' ? ratio(fps, 1) : ratio(24000, 1001));
    assert.throws(() => {
      parent.fps = ratio(60, 1);
    }, TypeError);
    assert.throws(() => {
      parent.fps.numerator = 60n;
    }, TypeError);
    if (retry) assert.throws(() => indicator(parent, seconds(1, 2)), /later end/);
    const end = retry ? seconds(3, 4) : seconds(1, 2);
    const fade = indicator(parent, end);
    pending.play({ start: 0 });
    const before = source(scene.freeze());
    assert.equal(before.match(/<group /g).length, 5);
    assert.ok(before.includes(`time="${end}" value="1"`));
    fade.setKey({ at: end, value: 0.8 });
    assert.equal(
      source(scene.freeze()),
      before.replace(`time="${end}" value="1"`, `time="${end}" value="0.8"`),
    );
  }
});

test('a retained track checks units and values before editing a saved key', () => {
  const scene = page();
  const opacity = scene.group().opacity;
  const input = [[0, 0], [seconds(1, 2), 1]];
  const track = opacity.linear(input);
  const before = source(scene.freeze());
  input[1][1] = 0;
  input.reverse();
  const scale = 10n ** 30n;
  assert.throws(() => track.setKey({ frame: 12, value: 0 }), /seconds\(1, 2\)/);
  assert.throws(() => track.setKey({ at: seconds(scale / 2n + 1n, scale), value: 0 }), /No .* key/);
  assert.throws(() => track.setKey({ frame: 0, at: 0, value: 0 }));
  assert.throws(() => track.setKey({ frame: 0, value: undefined }));
  assert.throws(() => track.setKey({ frame: 0, value: 2 }));
  assert.equal(source(scene.freeze()), before);
  track.setKey({ at: seconds(2, 4), value: 0.5 });
  assert.equal(source(scene.freeze()), before.replace('time="1/2s" value="1"', 'time="1/2s" value="0.5"'));
  opacity.setKey({ at: seconds(1, 2), value: 1 });
  assert.equal(source(scene.freeze()), before);
});

function tiny(fps) {
  const xml = '<scene width="208" height="216" frame-rate="' + fps +
    '"><group><morph id="blink" min="0" max="1"/></group></scene>';
  return new Shot('tiny', new TextEncoder().encode(xml), { frames: 48 });
}

test('Timing edits reject a second options object before applying the first', () => {
  const scene = page();
  const film = new Composition(208, 216, { fps: 24 });
  const initial = { start: 0, duration: 24 };
  for (const [use, sourceStart, capture] of [
    [scene.sequence('tiny.nothing', initial), seconds(1, 2), () => scene.freeze().ncf()],
    [film.place(tiny(24), initial), 12, () => film.files()],
  ]) {
    const before = capture();
    for (const edit of [
      () => use.crop({ start: 6 }, { end: 18 }),
      () => use.move({ start: 6 }, {}),
      () => use.slip({ sourceStart }, {}),
      () => use.replaceWindow({ start: 6, duration: 12, sourceStart }, {}),
    ]) {
      assert.throws(edit, { name: 'TypeError', message: /one options object/ });
      assert.deepEqual(capture(), before);
    }
    use.crop({ start: 6, end: 18 });
    assert.deepEqual(use.sourceTime(6), seconds(1, 4));
    assert.throws(() => use.sourceTime(18), RangeError);
  }
});

test('A checked shot keeps its track and return through a crop, move, slip and replacement', () => {
  const shot = tiny(24);
  function cut(start, duration, sourceStart, x = 5) {
    const film = new Composition(208, 216, { fps: 24 });
    const use = film.place(shot, { start, duration, sourceStart });
    const track = use.x.linear([[0, 2], [14, x]]);
    use.parameter('blink', 1);
    const other = film.place(shot, { start: 32, duration: 8 });
    return { film, use, track, other };
  }
  const { film, use, track, other } = cut(0, 24, 12);
  const original = film.files();
  assert.equal(use.crop({ start: 6 }), undefined);
  assert.deepEqual(film.files(), cut(6, 18, 18).film.files());
  assert.deepEqual(use.sourceTime(seconds(13, 48)), seconds(37, 48));
  assert.throws(() => use.sourceTime(24), RangeError);
  assert.equal(use.move({ start: 9 }), undefined);
  assert.equal(use.slip({ sourceStart: 24 }), undefined);
  const edited = cut(9, 18, 24).film.files();
  assert.deepEqual(film.files(), edited);
  for (const fail of [
    () => use.crop({}), () => use.crop({ end: seconds(1) }),
    () => use.move({ start: false }), () => use.move({ start: 1.5 }), () => use.slip(6),
    () => use.slip({ sourceStart: seconds(1) }), () => use.replaceWindow({ start: 2, duration: 26 }),
    () => use.replaceWindow({ start: 2, duration: 26, sourceStart: 1, speed: 2 }),
  ]) assert.throws(fail, TypeError);
  for (const fail of [
    () => use.crop({ start: 24, end: 23 }), () => use.crop({ end: 28 }),
    () => use.move({ start: 0xffff_ffff }), () => use.slip({ sourceStart: 31 }),
    () => use.replaceWindow({ start: 2, duration: 26, sourceStart: 24 }),
  ]) assert.throws(fail, RangeError);
  assert.deepEqual(film.files(), edited);
  assert.deepEqual(use.sourceTime(26), seconds(41, 24));
  assert.equal(use.replaceWindow({ start: 2, duration: 26, sourceStart: 6 }), undefined);
  use.move({ start: 16 });
  track.setKey({ frame: 14, value: 8 });
  assert.deepEqual(film.files(), cut(16, 26, 6, 8).film.files());
  assert.deepEqual(other.sourceTime(32), seconds(0));
  use.replaceWindow({ start: 0xffff_fffe, duration: 1, sourceStart: 47 });
  assert.deepEqual(use.sourceTime(0xffff_fffe), seconds(47, 24));
  assert.deepEqual(original, cut(0, 24, 12).film.files());
});

test('known shots reject typos and resolve mixed units on the source clock', () => {
  for (const fps of [24, 40, 48]) {
    const film = new Composition(208, 216, { fps });
    const shot = tiny(fps);
    const copy = film.place(shot, { start: 0, duration: 48 });
    const before = film.files();
    shot.info.parameters.clear();
    assert.throws(() => copy.parameter('wink', 1), /wink/);
    assert.deepEqual(film.files(), before);
    const blink = () => copy.parameter('blink', [[20, 0], [seconds(1, 2), 1]]);
    if (fps === 48) {
      blink();
      assert.match(new TextDecoder().decode(film.files().get('main.nothing')), /blink=0@20f,1@1\/2s/);
      copy.parameter('blink', null);
    } else assert.throws(blink, /increase/);
    assert.deepEqual(film.files(), before);
  }
});

test('failed placements cannot reserve names, add layers or overwrite another shot', () => {
  const film = new Composition(208, 216, { fps: 24 });
  const bare = film.files();
  const cut = { start: 12, duration: 12, sourceStart: 36 };
  assert.throws(() => film.place(tiny(48), cut), /fps/);
  assert.throws(() => film.place(tiny(24), { ...cut, duration: 13 }), /length/);
  assert.deepEqual(film.files(), bare);
  const shot = tiny(24);
  film.place(shot, cut);
  const one = film.files();
  assert.throws(() => film.place(tiny(24), cut), /tiny/);
  assert.deepEqual(film.files(), one);
  film.place(shot, { ...cut, start: 24 });
  assert.equal(film.files().size, 2);
});
