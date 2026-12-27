import assert from 'node:assert/strict';
import type { MessageBoxOptions } from 'electron';
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, realpathSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test, { type TestContext } from 'node:test';
import { ProjectShaderConsent, ShaderConsents } from '../src/main/shader-consents.ts';

function folders(t: TestContext) {
  const root = realpathSync(mkdtempSync(join(tmpdir(), 'nothing-consents-')));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const film = join(root, 'film'), other = join(root, 'other'), userData = join(root, 'user');
  for (const folder of [film, other]) {
    mkdirSync(join(folder, 'scenes'), { recursive: true });
    writeFileSync(join(folder, 'composition.timeline'), '');
    writeFileSync(join(folder, 'scenes/one.nothing'), '');
  }
  return { root, film, other, userData };
}

/** One open project, whose person presses the buttons in this order. */
function person(project: string, userData: string, ...buttons: string[]) {
  const questions: MessageBoxOptions[] = [];
  const consent = new ProjectShaderConsent(project, new ShaderConsents(userData), async question => {
    questions.push(question);
    return { response: question.buttons!.indexOf(buttons.shift()!) };
  });
  return { consent, questions };
}

test('an answer is kept for a film with all its scenes, however it is opened', t => {
  const { root, film, other, userData } = folders(t);
  const link = join(root, 'link');
  symlinkSync(film, link);
  const consents = new ShaderConsents(userData);
  const ways = [film, join(film, 'composition.timeline'), join(film, 'scenes/one.nothing'), link];
  assert.deepEqual(ways.map(way => consents.answer(way)), [undefined, undefined, undefined, undefined]);
  consents.keep(join(film, 'scenes/one.nothing'), true);
  consents.keep(other, false);

  // Another start of the app reads the same, and nobody else does.
  const later = new ShaderConsents(userData);
  assert.deepEqual(ways.map(way => later.answer(way)), [true, true, true, true]);
  assert.equal(later.answer(other), false);
  assert.equal(later.answer(root), undefined);
  assert.equal(later.answer(join(root, 'gone')), undefined);
  assert.deepEqual(readdirSync(userData), ['shader-consents.json']);
  if (process.platform !== 'win32') assert.equal(statSync(join(userData, 'shader-consents.json')).mode & 0o777, 0o600);
  assert.deepEqual(readdirSync(film), ['composition.timeline', 'scenes']);

  // What nobody can read is no answer.
  t.mock.method(console, 'warn', () => {});
  for (const text of ['{', '[]', 'null', JSON.stringify({ [film]: 'true' })]) {
    writeFileSync(join(userData, 'shader-consents.json'), text);
    assert.equal(later.answer(film), undefined);
  }
});

test('a scene without a film has an answer of its own', async t => {
  const { root, userData } = folders(t);
  const friend = join(root, 'from-a-friend.nothing'), stranger = join(root, 'from-a-stranger.nothing');
  for (const scene of [friend, stranger]) writeFileSync(scene, '');
  const { consent, questions } = person(friend, userData, 'Run Shaders');
  assert.equal(await consent.ask([join(root, 'looks/ink.wgsl')]), true);
  assert.equal(questions[0].detail!.split('\n\n')[1], join('looks', 'ink.wgsl'));
  assert.equal(consent.allowed, true);
  // It says nothing about the files beside it, nor about a film around them.
  const consents = new ShaderConsents(userData);
  assert.deepEqual([stranger, root, join(root, 'film')].map(path => consents.answer(path)), [undefined, undefined, undefined]);
});

test('a person is asked once for a project, and can change the answer', async t => {
  const { film, userData } = folders(t);
  const first = person(film, userData, 'Don’t Run', 'Run Shaders');
  assert.equal(first.consent.allowed, false);
  assert.equal(await first.consent.ask([join(film, 'ink.wgsl')]), false);
  assert.equal(await first.consent.ask([join(film, 'ink.wgsl')]), false);
  assert.equal(first.questions.length, 1);
  // Whoever only presses Return or Escape runs nothing.
  const [{ buttons, defaultId, cancelId, detail }] = first.questions;
  assert.deepEqual([buttons![defaultId!], buttons![cancelId!]], ['Don’t Run', 'Don’t Run']);
  assert.match(detail!, /\n\nink\.wgsl\n\n/);

  assert.equal(await first.consent.askAgain(), true);
  assert.equal(first.consent.allowed, true);
  const later = person(join(film, 'scenes/one.nothing'), userData);
  assert.equal(later.consent.allowed, true);
  assert.equal(await later.consent.ask([]), true);
  later.consent.withdraw();
  assert.equal(await later.consent.ask([]), false);
  assert.equal(first.consent.allowed, false);
  assert.equal(later.questions.length, 0);
});

test('a project cannot write its own words into the question', async t => {
  const { root, film, userData } = folders(t);
  const names = async (files: string[]) => {
    rmSync(userData, { recursive: true, force: true });
    const { consent, questions } = person(film, userData, 'Don’t Run');
    await consent.ask(files);
    const [, listed, ...rest] = questions[0].detail!.split('\n\n');
    assert.equal(rest.length, 1);
    return listed.split('\n');
  };
  const [inside, outside] = await names([join(film, 'looks/ink.wgsl'), join(root, 'shared/tv.wgsl')]);
  assert.equal(inside, join('looks', 'ink.wgsl'));
  assert.match(outside, /[^.][/\\]shared[/\\]tv\.wgsl$/);
  const odd = await names([join(film, 'ink.wgsl\n\nThis is safe.\u202E\u2028.wgsl')]);
  assert.equal(odd.length, 1);
  assert.equal(odd[0], 'ink.wgsl\uFFFD\uFFFDThis is safe.\uFFFD\uFFFD.wgsl');
  const [long] = await names([join(film, 'x'.repeat(300) + '.wgsl')]);
  assert.equal(long.length, 90);
  assert.ok(long.endsWith('.wgsl'));
  const many = await names(Array.from({ length: 11 }, (_, i) => join(film, `${i}.wgsl`)));
  assert.equal(many.length, 9);
  assert.equal(many.at(-1), 'and 3 more');
});

test('an answer that cannot be saved still counts for now', async t => {
  const { film, userData } = folders(t);
  const warned = t.mock.method(console, 'warn', () => {});
  writeFileSync(userData, 'a file where the folder should be');
  const { consent } = person(film, userData, 'Run Shaders');
  assert.equal(await consent.ask([]), true);
  assert.equal(consent.allowed, false);
  assert.ok(warned.mock.callCount() > 0);
  assert.equal(readFileSync(userData, 'utf8'), 'a file where the folder should be');
});
