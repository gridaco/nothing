import assert from 'node:assert/strict';
import test from 'node:test';
import { confirmed, preflight, preflightBootstrap, releaseChannel } from './channels.mjs';
import { getPackageSet, sdk, selector, selectorDependencies } from './targets.mjs';

const version = '1.2.3-alpha.10';
const latest = '1.2.2';
function candidate(packageSet) {
  const { editor, targets } = getPackageSet(packageSet);
  return [...Object.values(targets).map(target => target.name), selector, editor]
    .map(name => ({ name, integrity: 'verified ' + name }));
}
const artifacts = candidate('legacy');
const branded = candidate('branded');
const snapshot = (packages = artifacts) => new Map(packages.map(({ name }) => [name, { tags: { latest }, versions: [latest] }]));
function brandedSnapshot() {
  const states = snapshot(branded);
  states.get(selector).latestDependencies = selectorDependencies(latest, 'branded');
  return states;
}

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

test('branded prereleases require exactly the five selected names and one earlier stable default', () => {
  const states = brandedSnapshot();
  preflight(branded, states, version, 'branded');
  assert.throws(() => preflight(branded, states, version), /Unexpected or duplicate package/);
  assert.throws(() => preflight(artifacts, snapshot(), version, 'branded'), /Unexpected or duplicate package/);
  assert.throws(() => preflight(branded.slice(1), states, version, 'branded'), /Missing packages/);
  assert.throws(() => preflight(branded, snapshot([...branded, { name: sdk }]), version, 'branded'), /registry state/);
  for (const stable of [undefined, '1.2.1', '1.2.3', '1.2.3-beta.1']) {
    for (const { name } of branded) {
      const changed = brandedSnapshot();
      changed.get(name).tags.latest = stable;
      assert.throws(() => preflight(branded, changed, version, 'branded'), /matching stable/);
    }
  }
});

test('matching version tags alone cannot establish the branded stable baseline', () => {
  for (const latestDependencies of [undefined, selectorDependencies(latest), selectorDependencies('1.2.1', 'branded')]) {
    const states = brandedSnapshot();
    states.get(selector).latestDependencies = latestDependencies;
    for (const release of [version, '1.2.3'])
      assert.throws(() => preflight(branded, states, release, 'branded'), /must pin the matching branded runtime versions/);
  }
});

function firstBrandedSnapshot() {
  const states = new Map(branded.map(({ name }) => [name, { exists: false, tags: {}, versions: [] }]));
  states.set(selector, { exists: true, tags: { latest }, versions: [latest] });
  return states;
}

test('the first branded latest requires the separate bootstrap check', () => {
  assert.equal(preflightBootstrap(branded, firstBrandedSnapshot(), '1.2.3'), false);
  assert.throws(() => preflight(branded, firstBrandedSnapshot(), '1.2.3', 'branded'), /Use --bootstrap/);
  assert.throws(() => preflightBootstrap(branded, firstBrandedSnapshot(), version), /must be stable/);
  for (const shared of [
    { exists: false, tags: {} },
    { exists: true, tags: {} },
    { exists: true, tags: { latest: '1.2.3' } },
    { exists: true, tags: { latest: '1.2.4' } },
    { exists: true, tags: { latest: '1.2.2-beta.1' } },
    { exists: true, tags: { latest }, integrity: 'other bytes' },
    { exists: true, tags: { latest }, integrity: 'verified ' + selector },
  ]) {
    const states = firstBrandedSnapshot();
    states.set(selector, shared);
    assert.throws(() => preflightBootstrap(branded, states, '1.2.3'));
  }
});

test('an existing coordinate with conflicting bytes, versions or tags stops the bootstrap', () => {
  for (const { name, integrity } of branded.filter(({ name }) => name !== selector)) {
    for (const existing of [
      { exists: true, tags: {}, versions: [] },
      { exists: true, tags: { latest: '1.2.3' }, integrity: 'other bytes', versions: ['1.2.3'] },
      { exists: true, tags: { latest: '1.2.3', alpha: version }, integrity, versions: ['1.2.3'] },
      { exists: true, tags: { latest: '1.2.3' }, integrity, versions: ['0.0.0-stage', '1.2.3'] },
      { exists: true, tags: { latest: '1.2.3' }, integrity, versions: [] },
    ]) {
      const states = firstBrandedSnapshot();
      states.set(name, existing);
      assert.throws(() => preflightBootstrap(branded, states, '1.2.3'), /already present/);
    }
  }
});

test('a branded bootstrap can resume exact peers and must advance libnothing last', () => {
  const target = '1.2.3';
  const states = firstBrandedSnapshot();
  const peers = branded.filter(({ name }) => name !== selector);
  const advance = ({ name, integrity }) => states.set(name, {
    exists: true, tags: { latest: target }, integrity, versions: [target],
  });
  advance(peers[0]);
  assert.equal(preflightBootstrap(branded, states, target), false);
  assert.throws(() => preflight(branded, states, target, 'branded'), /Use --bootstrap/);
  advance(branded.find(({ name }) => name === selector));
  assert.throws(() => preflightBootstrap(branded, states, target), /only after confirming/);
  for (const peer of peers.slice(1)) advance(peer);
  assert.equal(preflightBootstrap(branded, states, target), true);
  states.get(selector).integrity = 'different bytes';
  assert.throws(() => preflightBootstrap(branded, states, target), /only after confirming/);
});

test('a normal branded stable release requires the matched baseline and allows exact retries', () => {
  const target = '1.2.3';
  const states = brandedSnapshot();
  preflight(branded, states, target, 'branded');
  const [first] = branded;
  states.set(first.name, { tags: { latest: target }, integrity: first.integrity, versions: [latest, target] });
  preflight(branded, states, target, 'branded');
  states.get(first.name).versions = [target];
  assert.throws(() => preflight(branded, states, target, 'branded'), /established matching/);
  states.get(first.name).versions = [latest, target];
  states.get(first.name).integrity = 'different bytes';
  assert.throws(() => preflight(branded, states, target, 'branded'), /different bytes/);
  for (const { name, integrity } of branded) states.set(name, { tags: { latest: target }, integrity, versions: [latest, target] });
  states.get(selector).latestDependencies = selectorDependencies(target, 'branded');
  preflight(branded, states, target, 'branded');
  states.set(first.name, { tags: { latest }, versions: [latest] });
  assert.throws(() => preflight(branded, states, target, 'branded'), /established matching/);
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
