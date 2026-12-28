import assert from 'node:assert/strict';
import test from 'node:test';
import { confirmed, preflight, releaseChannel } from './channels.mjs';
import { sdk, selector, selectorDependencies, targets } from './targets.mjs';

const version = '1.2.3-alpha.10';
const latest = '1.2.2';
const next = '1.2.3';
const artifacts = [...Object.values(targets).map(target => target.name), sdk, selector]
  .map(name => ({ name, integrity: 'verified ' + name }));

function snapshot() {
  const states = new Map(artifacts.map(({ name }) => [name, { exists: true, tags: { latest }, versions: [latest] }]));
  states.get(selector).latestDependencies = selectorDependencies(latest);
  return states;
}

function published(states, { name, integrity }, versions, candidate = next) {
  states.set(name, { exists: true, tags: { latest: candidate }, integrity, versions: [...versions, candidate] });
}

test('release tags are exactly the numbered prereleases and final versions shared with Python', () => {
  assert.equal(releaseChannel('1.0.0'), 'latest');
  for (const phase of ['alpha', 'beta', 'rc'])
    assert.equal(releaseChannel('0.1.10-' + phase + '.0'), phase);
  for (const invalid of ['0.1', 'v0.1.0', '01.2.3', '1.0.00', '1.2.3-alpha', '1.2.3-rc.01',
    '1.2.3-dev.34', '1.2.3-preview.1', '1.2.3+build', '1.2.3-rc.1.extra', '1.2.3\n'])
    assert.throws(() => releaseChannel(invalid), /Expected/);
});

test('requires the current five package names and one earlier stable default before prereleases', () => {
  const states = snapshot();
  for (const { tags } of states.values()) tags.alpha = '1.2.3-alpha.9';
  preflight(artifacts, states, version);
  assert.throws(() => preflight(artifacts.slice(1), states, version), /Missing Nothing npm packages/);
  assert.throws(() => preflight([{ name: '@nothing-sdk/other-editor' }, ...artifacts.slice(1)], states, version),
    /Unexpected or duplicate Nothing npm package/);
  assert.throws(() => preflight(artifacts, new Map([...states, ['extra', {}]]), version), /registry state/);
  for (const value of [undefined, '1.2.3', '1.3.0', '1.2.3-beta.1']) {
    const changed = snapshot();
    for (const state of changed.values()) state.tags.latest = value;
    assert.throws(() => preflight(artifacts, changed, version));
  }
  states.get(sdk).tags.latest = '1.2.1';
  assert.throws(() => preflight(artifacts, states, version), /matching stable/);
});

test('matching tags cannot replace the stable selector’s exact dependency pins', () => {
  for (const latestDependencies of [undefined, selectorDependencies('1.2.1'), { ...selectorDependencies(latest), extra: latest }]) {
    const states = snapshot();
    states.get(selector).latestDependencies = latestDependencies;
    for (const release of [version, next])
      assert.throws(() => preflight(artifacts, states, release), /must pin the matching Nothing runtime versions/);
  }
});

test('ordinary stable publication requires the established cohort and allows exact retries', () => {
  const states = snapshot();
  preflight(artifacts, states, next);
  const [first] = artifacts;
  published(states, first, [latest]);
  preflight(artifacts, states, next);
  states.get(first.name).versions = [next];
  assert.throws(() => preflight(artifacts, states, next), /established matching Nothing stable baseline/);
  published(states, first, [latest]);
  states.get(first.name).integrity = 'different bytes';
  assert.throws(() => preflight(artifacts, states, next), /different bytes/);
  for (const artifact of artifacts) published(states, artifact, [latest]);
  states.get(selector).latestDependencies = selectorDependencies(next);
  preflight(artifacts, states, next);
  states.set(first.name, { tags: { latest }, versions: [latest] });
  assert.throws(() => preflight(artifacts, states, next), /established matching Nothing stable baseline/);
});

test('a reserved or absent package cannot bootstrap a second stable set', () => {
  for (const { name } of artifacts) {
    for (const tags of [{}, { latest: '0.0.0-stage' }]) {
      const states = snapshot();
      states.set(name, { tags, versions: Object.values(tags) });
      assert.throws(() => preflight(artifacts, states, next), /established matching Nothing stable baseline/);
      assert.throws(() => preflight(artifacts, states, version), /matching stable default|outside its channel/);
    }
  }
});

test('a conflict in the last package stops preflight before any uploads', () => {
  for (const [tags, integrity, reason] of [
    [{ latest, alpha: '1.2.3-alpha.11' }, undefined, /newer release/],
    [{ latest, alpha: version }, undefined, /disagree/],
    [{ latest }, 'verified ' + sdk, /disagree/],
    [{ latest, alpha: version }, 'other bytes', /different bytes/],
    [{ latest, alpha: '1.2.3-beta.1' }, undefined, /outside its channel/],
  ]) {
    const states = snapshot();
    Object.assign(states.get(sdk), { tags, integrity });
    assert.throws(() => preflight(artifacts, states, version), reason);
  }
});

test('a partial prerelease can resume only with matching bytes and channel', () => {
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
