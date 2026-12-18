import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import test from 'node:test';
import { coverage, summary } from './coverage.mjs';
import { expand } from './reference.mjs';

const versions = { python: '1.0.dev1', js: '1.0-dev.1' };

test('the TypeScript reference shows instance calls and public factory types', () => {
  const { js } = JSON.parse(readFileSync(new URL('../../docs/generated/api.json', import.meta.url)));
  assert.equal(js.handles.Play, 'scene.action(…).play(…)');
  assert.equal(js.handles.Text, 'group.text(…)');
  assert.equal(js.handles.Sequence, 'scene.sequence(…)');
  for (const name of ['Sequence.slip', 'Sequence.replaceWindow', 'Sequence.sourceTime', 'Placement.sourceTime']) {
    const entry = js.entries.find(item => item.name === name);
    assert.match(entry.signature, /ReturnType<typeof seconds>/, name);
  }
});
const reference = {
  python: { entries: [{ name: 'Sequence.slip' }] },
  js: { entries: [{ name: 'Scene.freeze' }] },
};
const method = { kind: 'method', exported: false, help: 'Shift the source.', signature: '(seconds=0)' };
const surface = {
  python: [
    { ...method, id: 'link.slip', reference: 'Sequence.slip' },
    { ...method, id: 'inline.slip', reference: 'Sequence.slip' },
    { ...method, id: 'link.trim', reference: 'Sequence.trim', kind: 'retired' },
  ],
  js: [
    { ...method, id: 'Scene.freeze', reference: 'Scene.freeze', signature: '(): Drawing' },
    { id: 'Rate', kind: 'type', exported: true, help: '', signature: 'number' },
  ],
};

test('count each active receiver once and each manual entry once', () => {
  const report = coverage(surface, versions, reference);
  assert.deepEqual(report.python.counts, {
    active: 2, exports: 0, members: 2, withHelp: 2, missingHelp: 0,
    withOwnerNote: 0, unexplained: 0, referenced: 2, referenceEntries: 1, retired: 1,
  });
  assert.equal(report.python.rows.find(row => row.kind === 'retired').reference, undefined);
  assert.equal(report.typescript.counts.missingHelp, 1);
  assert.equal(report.typescript.counts.exports, 1);
  assert.equal(report.base, null);
  assert.equal(report.python.changes, null);
  assert.match(summary(report, true), /Unexplained exports: Rate/);
});

test('an inherited member has one explanation and all its receivers remain searchable', () => {
  const field = {
    kind: 'field', exported: false, signature: 'float', source: 'sdk/python/src/nothing/_transform.py',
    help: '', note: 'Opacity from zero to one.',
  };
  const rows = ['Circle', 'Group'].map(owner => ({ ...field, id: owner + '.opacity', owner }));
  const empty = { entries: [] };
  const python = expand('python', empty, rows);
  assert.equal(python.entries.length, 1);
  assert.equal(python.entries[0].name, 'Group.opacity');
  assert.deepEqual(python.entries[0].aliases, ['Circle.opacity']);
  const survey = { ...surface, python: rows };
  const selected = { ...reference, python };
  const actual = coverage(survey, versions, selected).python;
  assert.equal(actual.counts.referenced, 2);
  assert.equal(actual.counts.withHelp, 0);
  assert.equal(actual.counts.withOwnerNote, 2);
  assert.equal(actual.counts.unexplained, 0);
  rows[0].note = 'A different constraint.';
  assert.equal(expand('python', empty, rows).entries.length, 2);
  rows.shift();
  assert.deepEqual(coverage(survey, versions, selected).python.unresolved, ['Circle.opacity']);
  assert.throws(() => expand('python', empty, [{ ...rows[0], note: '' }]), /document the value shape/);
});

test('same totals can hide new types, lost operations, real defaults and help edits', () => {
  const [link, inline, trim] = surface.python;
  const [, rate] = surface.js;
  const current = {
    python: [{ ...link, help: 'Revised.' }, trim, { ...inline, signature: '(seconds=1)' }],
    js: [rate, { ...rate, id: 'Extra' }],
  };
  const report = coverage(current, versions, reference, { inventory: surface, commit: 'abc' });
  assert.deepEqual(report.python.changes.changed, [
    { id: inline.id, fields: { signature: { before: '(seconds=0)', after: '(seconds=1)' } } },
    { id: link.id, fields: { help: { before: link.help, after: 'Revised.' } } },
  ]);
  assert.deepEqual(report.typescript.changes, { added: ['Extra'], removed: ['Scene.freeze'], changed: [] });
  assert.deepEqual(report.typescript.unresolved, ['Scene.freeze']);
  assert.match(summary(report), /Extra \(review required\)/);
});

test('distinguish missing baselines from identical packages and reject ambiguous inventories', () => {
  const missing = coverage(surface, versions, reference, { commit: 'abc', unavailable: 'No packages' });
  assert.match(summary(missing), /unavailable. No packages/);
  assert.equal(missing.typescript.changes, null);
  const same = coverage(surface, versions, reference, { inventory: surface, commit: 'abc' });
  assert.deepEqual(same.python.changes, { added: [], removed: [], changed: [] });
  const invalid = js => coverage({ ...surface, js }, versions, reference);
  assert.throws(() => invalid([]), /Empty SDK inventory/);
  assert.throws(() => invalid([{}]), /Invalid inventory row/);
  assert.throws(() => invalid([...surface.js, ...surface.js]), /Duplicate SDK inventory ID/);
});
