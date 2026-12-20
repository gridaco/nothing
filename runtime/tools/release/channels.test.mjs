import assert from 'node:assert/strict';
import test from 'node:test';
import { confirmed, preflight, preflightBootstrap, releaseChannel } from './channels.mjs';
import { sdk, selector, selectorDependencies, targets } from './targets.mjs';

const version = '1.2.3-alpha.10';
const latest = '1.2.2';
const next = '1.2.3';
const reservation = '0.0.0-stage';
const artifacts = [...Object.values(targets).map(target => target.name), sdk, selector]
  .map(name => ({ name, integrity: 'verified ' + name }));
const peers = artifacts.filter(({ name }) => name !== selector);

function snapshot() {
  const states = new Map(artifacts.map(({ name }) => [name, { exists: true, tags: { latest }, versions: [latest] }]));
  states.get(selector).latestDependencies = selectorDependencies(latest);
  return states;
}

function published(states, { name, integrity }, versions) {
  states.set(name, { exists: true, tags: { latest: next }, integrity, versions: [...versions, next] });
}

function bootstrapSnapshot() {
  const states = new Map(peers.map(({ name }) => [name, {
    exists: true, tags: { latest: reservation }, versions: [reservation],
  }]));
  states.set(selector, {
    exists: true, tags: { latest }, versions: [latest],
    latestDependencies: Object.fromEntries(Object.keys(targets).map(target => ['@nothing-sdk/n4-' + target, latest])),
  });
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

test('requires the current five package names and one earlier stable default before prereleases', () => {
  const states = snapshot();
  for (const { tags } of states.values()) tags.alpha = '1.2.3-alpha.9';
  preflight(artifacts, states, version);
  assert.throws(() => preflight(artifacts.slice(1), states, version), /Missing Nothing npm packages/);
  assert.throws(() => preflight([{ name: '@nothing-sdk/n4-editor' }, ...artifacts.slice(1)], states, version),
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
  for (const latestDependencies of [undefined, selectorDependencies('1.2.1'), bootstrapSnapshot().get(selector).latestDependencies]) {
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

test('the read-only bootstrap recognizes public reservations but ordinary publish still stops', () => {
  const states = bootstrapSnapshot();
  states.get(peers[0].name).tags = {};
  assert.equal(preflightBootstrap(artifacts, states, next), false);
  assert.throws(() => preflight(artifacts, states, next), /through staged approval/);
  assert.throws(() => preflightBootstrap(artifacts, states, version), /must be stable/);
  states.get(selector).latestDependencies = selectorDependencies(latest);
  assert.throws(() => preflightBootstrap(artifacts, states, next), /historical runtime versions/);
});

test('bootstrap rejects absent reservations, conflicting bytes, unrelated versions and unexpected tags', () => {
  for (const { name, integrity } of peers) {
    for (const value of [
      { exists: false, tags: {}, versions: [] },
      { exists: true, tags: { latest: reservation }, versions: ['0.0.0'] },
      { exists: true, tags: { latest: reservation, other: reservation }, versions: [reservation] },
      { exists: true, tags: { latest: next }, integrity: 'other bytes', versions: [reservation, next] },
      { exists: true, tags: { latest: next, alpha: version }, integrity, versions: [reservation, next] },
      { exists: true, tags: { latest: next }, integrity, versions: [reservation, latest, next] },
    ]) {
      const states = bootstrapSnapshot();
      states.set(name, value);
      assert.throws(() => preflightBootstrap(artifacts, states, next), /staging reservation or the verified bootstrap version/);
    }
  }
  const states = bootstrapSnapshot();
  states.get(selector).integrity = 'already published without latest';
  assert.throws(() => preflightBootstrap(artifacts, states, next), /already published/);
});

test('bootstrap permits exact partial approvals and confirms the selector only after all peers', () => {
  const states = bootstrapSnapshot();
  const shared = artifacts.find(({ name }) => name === selector);
  published(states, peers[0], [reservation]);
  assert.equal(preflightBootstrap(artifacts, states, next), false);
  published(states, shared, [latest]);
  states.get(selector).latestDependencies = selectorDependencies(next);
  assert.throws(() => preflightBootstrap(artifacts, states, next), /only after confirming/);
  for (const peer of peers.slice(1)) published(states, peer, [reservation]);
  assert.equal(preflightBootstrap(artifacts, states, next), true);
  preflight(artifacts, states, next);
  states.get(selector).integrity = 'different bytes';
  assert.throws(() => preflightBootstrap(artifacts, states, next), /only after confirming/);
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
