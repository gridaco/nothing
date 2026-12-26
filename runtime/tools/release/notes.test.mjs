import assert from 'node:assert/strict';
import test from 'node:test';
import { releaseNotes } from './notes.mjs';

const changelog = `# Changelog

## Unreleased

- Later work.

## 1.2.3

- Fix [a scene](../ncf/spec/README.md#scene) and read [the guide](https://example.com/a#b).

### Upgrading

See [examples](examples/).

## 1.2.3-rc.1

- Candidate.

## 1.2.2

## 1.2.1

- Older.
`;

test('Release notes carry one section and link to the tagged files', () => {
  const notes = releaseNotes(changelog, '1.2.3');
  assert.match(notes, /^- Fix \[a scene\]\(https:\/\/github\.com\/gridaco\/nothing\/blob\/v1\.2\.3\/ncf\/spec\/README\.md#scene\)/);
  assert.match(notes, /\(https:\/\/example\.com\/a#b\)/);
  assert.match(notes, /### Upgrading\n\nSee \[examples\]\(https:\/\/github\.com\/gridaco\/nothing\/tree\/v1\.2\.3\/runtime\/examples\/\)/);
  assert.match(notes, /libnothing@1\.2\.3`/);
  assert.doesNotMatch(notes, /Later work|Candidate|Older/);
});

test('Wrapped prose joins while lists, tables and code keep their lines', () => {
  const body = 'Two\nlines.\n\n- One\n  item\n- Two\n\n| A |\n| --- |\n| b |\n\n```sh\none\ntwo\n```\nAfter\ncode.';
  const notes = releaseNotes('## 1.0.0\n\n' + body + '\n', '1.0.0');
  assert.ok(notes.startsWith(
    'Two lines.\n\n- One item\n- Two\n\n| A |\n| --- |\n| b |\n\n```sh\none\ntwo\n```\nAfter code.\n'), notes);
});

test('Prerelease notes use the PyPI spelling of the version', () => {
  const notes = releaseNotes(changelog, '1.2.3-rc.1');
  assert.match(notes, /^- Candidate\./);
  assert.match(notes, /npm install libnothing@1\.2\.3-rc\.1`/);
  assert.match(notes, /libnothing==1\.2\.3rc1`/);
});

test('A missing, empty or repeated section stops the release', () => {
  for (const version of ['1.2.4', '1.2.2'])
    assert.throws(() => releaseNotes(changelog, version), /before tagging/);
  assert.throws(() => releaseNotes(changelog + '\n## 1.2.1\n\n- Again.\n', '1.2.1'), /before tagging/);
  assert.throws(() => releaseNotes(changelog, 'Unreleased'), /Expected X\.Y\.Z/);
});
