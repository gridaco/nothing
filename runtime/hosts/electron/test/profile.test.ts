import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test, { type TestContext } from 'node:test';
import { importProfile } from '../import-profile.mjs';
import { SessionReplay } from '../src/assistant/session.ts';
import { storedPanelSize } from '../src/renderer/panel-divider.ts';

function profiles(t: TestContext) {
  const root = mkdtempSync(join(tmpdir(), 'nothing-profiles-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const source = join(root, 'Previous');
  mkdirSync(source);
  return { source, target: join(root, 'Nothing') };
}

test('profile import copies editor data once, leaving the source and unrelated state alone', t => {
  const { source, target } = profiles(t);
  const chat = 'a'.repeat(64) + '.json';
  mkdirSync(join(source, 'assistant-chats'));
  mkdirSync(join(source, 'Local Storage/leveldb'), { recursive: true });
  const files = ['recent-projects.json', 'shader-consents.json', 'assistant-agent',
    'assistant-chats/' + chat, 'Local Storage/leveldb/000003.log', 'Local Storage/leveldb/CURRENT'];
  for (const name of [...files, 'Cookies', 'assistant-chats/pending.tmp', 'Local Storage/leveldb/LOCK'])
    writeFileSync(join(source, name), name);
  assert.equal(importProfile(source), target);
  for (const name of files) assert.equal(readFileSync(join(target, name), 'utf8'), name);
  assert.deepEqual(readdirSync(join(target, 'assistant-chats')), [chat]);
  assert.equal(existsSync(join(target, 'Cookies')), false);
  assert.equal(existsSync(join(target, 'Local Storage/leveldb/LOCK')), false);
  writeFileSync(join(target, 'assistant-agent'), 'claude');
  assert.throws(() => importProfile(source), /already exists/);
  assert.equal(readFileSync(join(target, 'assistant-agent'), 'utf8'), 'claude');
  assert.equal(readFileSync(join(source, 'assistant-agent'), 'utf8'), 'assistant-agent');
});

test('profile import refuses empty and running profiles or links through the saved state', t => {
  const { source, target } = profiles(t);
  assert.throws(() => importProfile(source), /No saved/);
  writeFileSync(join(source, 'SingletonLock'), '');
  assert.throws(() => importProfile(source), /Quit/);
  rmSync(join(source, 'SingletonLock'));
  symlinkSync(source, join(source, 'Local Storage'), 'junction');
  assert.throws(() => importProfile(source), /Local Storage/);
  assert.equal(existsSync(target), false);
});

test('only one valid prior pane preference can fill a missing size', () => {
  const property = '--timeline-height';
  const key = 'nothing.layout' + property;
  const previous = 'prior.layout' + property;
  class Preferences {
    [name: string]: any;
    getItem(name: string) { return this[name] ?? null; }
    setItem(name: string, value: string) { this[name] = value; }
    removeItem(name: string) { delete this[name]; }
  }
  const storage = new Preferences() as Storage;
  storage[previous] = '-3';
  assert.equal(storedPanelSize(storage, property), undefined);
  storage[previous] = '328';
  storage['other.layout' + property] = '200';
  assert.equal(storedPanelSize(storage, property), undefined);
  storage.removeItem('other.layout' + property);
  assert.equal(storedPanelSize(storage, property), 328);
  assert.equal(storage.getItem(previous), null);
  assert.equal(storage.getItem(key), '328');
  storage[previous] = '200';
  assert.equal(storedPanelSize(storage, property), 328);
});

test('ACP history validates versioned editor comments and pairs only matching user resources', () => {
  const uri = 'prior-context://editor/comment';
  const context = { version: 1, sessionId: 'saved', revision: 3, scope: 'root', projectFrame: 0,
    fps: [24, 1], timelineFrame: 0, targets: [] };
  const json = JSON.stringify(context);
  const header = 'Prior editor context captured with this comment\n';
  const wrapper = `<context ref="${uri}">${json}</context>`;
  for (const content of [
    { type: 'text', text: header + json },
    { type: 'text', text: wrapper },
    { type: 'text', text: uri + '\n' + wrapper },
    { type: 'resource', resource: { uri, text: json } },
  ] as const) {
    const replay = new SessionReplay();
    replay.update({ sessionUpdate: 'user_message_chunk', content });
    const [part] = replay.finish()[0].content;
    assert.equal(part.type, 'data');
    assert.equal(part.name, 'nothing-editor-context');
    assert.deepEqual(part.data, context);
  }
  for (const text of [header + '{}', 'other-context://editor/comment\n' + wrapper, 'ordinary text']) {
    const replay = new SessionReplay();
    replay.update({ sessionUpdate: 'user_message_chunk', content: { type: 'text', text } });
    assert.deepEqual(replay.finish()[0].content, [{ type: 'text', text }]);
  }
  const replay = new SessionReplay();
  replay.update({ sessionUpdate: 'user_message_chunk', content: { type: 'text', text: 'Please check\n' + uri } });
  replay.update({ sessionUpdate: 'user_message_chunk', content: { type: 'resource', resource: { uri, text: json } } });
  replay.update({ sessionUpdate: 'agent_message_chunk', content: { type: 'text', text: wrapper } });
  const [user, agent] = replay.finish();
  assert.deepEqual(user.content[0], { type: 'text', text: 'Please check' });
  assert.deepEqual(agent.content, [{ type: 'text', text: wrapper }]);
});
