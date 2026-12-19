import assert from 'node:assert/strict';
import test from 'node:test';
import { confirmed, preflight, releaseChannel } from './channels.mjs';
import { sdk, selector, targets } from './targets.mjs';

const version = '1.2.3-alpha.10';
const latest = '1.2.2';
const artifacts = [...Object.values(targets).map(target => target.name), selector, sdk]
  .map(name => ({ name, integrity: 'verified ' + name }));
const snapshot = () => new Map(artifacts.map(({ name }) => [name, { tags: { latest } }]));

test('release tags are exactly the numbered prereleases and final versions shared with Python', () => {
  assert.equal(releaseChannel('1.0.0'), 'latest');
  for (const phase of ['alpha', 'beta', 'rc'])
    assert.equal(releaseChannel('0.1.10-' + phase + '.0'), phase);
  for (const invalid of ['0.1', 'v0.1.0', '01.2.3', '1.0.00', '1.2.3-alpha', '1.2.3-rc.01',
    '1.2.3-dev.34', '1.2.3-preview.1', '1.2.3+build', '1.2.3-rc.1.extra', '1.2.3\n'])
    assert.throws(() => releaseChannel(invalid), /Expected/);
});

test('all five packages keep one stable default while an opt-in tag advances numerically', () => {
  const states = snapshot();
  for (const { tags } of states.values()) tags.alpha = '1.2.3-alpha.9';
  preflight(artifacts, states, version);
  for (const latest of [undefined, '1.2.3', '1.3.0', '1.2.3-beta.1']) {
    const changed = snapshot();
    for (const state of changed.values()) state.tags.latest = latest;
    assert.throws(() => preflight(artifacts, changed, version));
  }
  states.get(sdk).tags.latest = '1.2.1';
  assert.throws(() => preflight(artifacts, states, version), /matching stable/);
});

test('a conflict in the last package stops preflight before any uploads', () => {
  for (const [state, reason] of [
    [{ tags: { latest, alpha: '1.2.3-alpha.11' } }, /newer release/],
    [{ tags: { latest, alpha: version } }, /disagree/],
    [{ tags: { latest }, integrity: 'verified ' + sdk }, /disagree/],
    [{ tags: { latest, alpha: version }, integrity: 'other bytes' }, /different bytes/],
    [{ tags: { latest, alpha: '1.2.3-beta.1' } }, /outside its channel/],
  ]) {
    const states = snapshot();
    states.set(sdk, state);
    assert.throws(() => preflight(artifacts, states, version), reason);
  }
});

test('a partial release can resume only with matching bytes and channel', () => {
  const states = snapshot();
  const artifact = artifacts[0];
  const before = states.get(artifact.name);
  const visible = { integrity: artifact.integrity, tags: { latest, alpha: version } };
  states.set(artifact.name, visible);
  preflight(artifacts, states, version);
  assert(!confirmed(artifact, version, before, before));
  assert(!confirmed(artifact, version, { ...visible, tags: { latest } }, before));
  assert(confirmed(artifact, version, visible, before));
  assert.throws(() => confirmed(artifact, version, { ...visible, integrity: 'other' }, before), /mismatch/);
  assert.throws(() => confirmed(artifact, version, { ...visible, tags: { latest: version } }, before), /latest changed/);
});

test('stable releases can advance latest and retry without changing earlier prerelease tags', () => {
  const states = snapshot();
  const previous = states.get(selector);
  const visible = { integrity: 'verified ' + selector, tags: { latest: '1.2.3', alpha: version } };
  states.set(selector, visible);
  preflight(artifacts, states, '1.2.3');
  assert(confirmed(artifacts.find(a => a.name === selector), '1.2.3', visible, previous));
  assert.throws(() => preflight(artifacts, states, '1.2.1'), /newer release/);
});
