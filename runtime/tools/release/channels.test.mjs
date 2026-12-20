import assert from 'node:assert/strict';
import test from 'node:test';
import { confirmed, preflight, releaseChannel } from './channels.mjs';
import { sdk, selector, selectorDependencies, targets } from './targets.mjs';

const version = '1.2.3-alpha.10';
const latest = '1.2.2';
const next = '1.2.3';
const reservation = '0.0.0-stage';
const previousStable = '0.9.9';
const firstStable = '0.9.10';
const artifacts = [...Object.values(targets).map(target => target.name), sdk, selector]
  .map(name => ({ name, integrity: 'verified ' + name }));
const peers = artifacts.filter(({ name }) => name !== selector);

function snapshot() {
  const states = new Map(artifacts.map(({ name }) => [name, { exists: true, tags: { latest }, versions: [latest] }]));
  states.get(selector).latestDependencies = selectorDependencies(latest);
  return states;
}

function published(states, { name, integrity }, versions, candidate = next) {
  states.set(name, { exists: true, tags: { latest: candidate }, integrity, versions: [...versions, candidate] });
}

function firstStableSnapshot() {
  const states = new Map(peers.map(({ name }) => [name, {
    exists: true, tags: { latest: reservation }, versions: [reservation],
  }]));
  states.set(selector, {
    exists: true, tags: { latest: previousStable }, versions: [previousStable],
    latestDependencies: Object.fromEntries(Object.keys(targets).map(target => ['@nothing-sdk/n4-' + target, previousStable])),
  });
  return states;
}

function releaseEnvironment(candidate = firstStable) {
  const ref = 'refs/tags/v' + candidate;
  return {
    GITHUB_ACTIONS: 'true',
    GITHUB_REPOSITORY: 'gridaco/nothing',
    GITHUB_EVENT_NAME: 'push',
    GITHUB_REF_TYPE: 'tag',
    GITHUB_REF: ref,
    GITHUB_JOB: 'publish',
    GITHUB_WORKFLOW_REF: 'gridaco/nothing/.github/workflows/release.yml@' + ref,
    ACTIONS_ID_TOKEN_REQUEST_URL: 'https://example.invalid/oidc',
    ACTIONS_ID_TOKEN_REQUEST_TOKEN: 'test only',
  };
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
  for (const latestDependencies of [undefined, selectorDependencies('1.2.1'), firstStableSnapshot().get(selector).latestDependencies]) {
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

test('only a protected release workflow tag can advance the historical stable selector', () => {
  const states = firstStableSnapshot();
  states.get(peers[0].name).tags = {};
  preflight(artifacts, states, firstStable, releaseEnvironment());
  assert.throws(() => preflight(artifacts, states, firstStable), /protected release workflow/);
  for (const [key, value] of Object.entries({
    GITHUB_ACTIONS: undefined,
    GITHUB_REPOSITORY: 'fork/nothing',
    GITHUB_EVENT_NAME: 'workflow_dispatch',
    GITHUB_REF_TYPE: 'branch',
    GITHUB_REF: 'refs/tags/v0.9.11',
    GITHUB_JOB: 'candidate',
    GITHUB_WORKFLOW_REF: 'gridaco/nothing/.github/workflows/other.yml@refs/tags/v0.9.10',
    ACTIONS_ID_TOKEN_REQUEST_URL: undefined,
    ACTIONS_ID_TOKEN_REQUEST_TOKEN: undefined,
  })) {
    const env = { ...releaseEnvironment(), [key]: value };
    assert.throws(() => preflight(artifacts, states, firstStable, env), /protected release workflow/, key);
  }
  const prerelease = firstStable + '-rc.1';
  assert.throws(() => preflight(artifacts, states, prerelease, releaseEnvironment(prerelease)), /matching stable default/);
  assert.throws(() => preflight(artifacts, states, previousStable, releaseEnvironment(previousStable)), /must advance/);
  const older = '0.9.8';
  assert.throws(() => preflight(artifacts, states, older, releaseEnvironment(older)), /newer release/);
});

test('the first stable path requires the exact existing 0.9.9 selector and pins', () => {
  const env = releaseEnvironment();
  const patches = [
    { exists: false },
    { versions: [] },
    { tags: { latest: '0.9.8' } },
    { latestDependencies: selectorDependencies(previousStable) },
    { latestDependencies: { ...firstStableSnapshot().get(selector).latestDependencies, extra: previousStable } },
    { latestDependencies: { ...firstStableSnapshot().get(selector).latestDependencies,
      '@nothing-sdk/n4-darwin-arm64': '0.9.8' } },
  ];
  for (const patch of patches) {
    const states = firstStableSnapshot();
    Object.assign(states.get(selector), patch);
    assert.throws(() => preflight(artifacts, states, firstStable, env));
  }
});

test('the first stable release rejects absent reservations, conflicting bytes, unrelated versions and unexpected tags', () => {
  for (const { name, integrity } of peers) {
    for (const value of [
      { exists: false, tags: {}, versions: [] },
      { exists: true, tags: { latest: reservation }, versions: ['0.0.0'] },
      { exists: true, tags: { latest: reservation, other: reservation }, versions: [reservation] },
      { exists: true, tags: { latest: firstStable }, integrity: 'other bytes', versions: [reservation, firstStable] },
      { exists: true, tags: { latest: firstStable, alpha: version }, integrity, versions: [reservation, firstStable] },
      { exists: true, tags: { latest: firstStable }, integrity, versions: [reservation, latest, firstStable] },
      { exists: true, tags: { latest: reservation }, integrity, versions: [reservation, firstStable] },
      { exists: true, tags: { latest: firstStable }, versions: [reservation, firstStable] },
    ]) {
      const states = firstStableSnapshot();
      states.set(name, value);
      assert.throws(() => preflight(artifacts, states, firstStable, releaseEnvironment()), /staging reservation or the exact first stable release/);
    }
  }
  const states = firstStableSnapshot();
  states.get(selector).integrity = 'already published without latest';
  assert.throws(() => preflight(artifacts, states, firstStable, releaseEnvironment()), /already published/);
});

test('the first stable tag can retry exact peers, then returns to the ordinary stable policy', () => {
  const states = firstStableSnapshot();
  const env = releaseEnvironment();
  const shared = artifacts.find(({ name }) => name === selector);
  published(states, peers[0], [reservation], firstStable);
  preflight(artifacts, states, firstStable, env);
  const subsequent = '0.9.11';
  assert.throws(() => preflight(artifacts, states, subsequent, releaseEnvironment(subsequent)), /exact first stable release/);
  assert.equal(confirmed(peers[1], firstStable, states.get(peers[1].name), states.get(peers[1].name)), false);
  for (const peer of peers.slice(1)) published(states, peer, [reservation], firstStable);
  preflight(artifacts, states, firstStable, env);
  assert(peers.every(peer => confirmed(peer, firstStable, states.get(peer.name), states.get(peer.name))));
  published(states, shared, [previousStable], firstStable);
  states.get(selector).latestDependencies = selectorDependencies(firstStable);
  preflight(artifacts, states, firstStable, env);
  const laterStates = new Map([...states].map(([name, state]) => [name, { ...state, integrity: undefined }]));
  preflight(artifacts, laterStates, subsequent, releaseEnvironment(subsequent));
  preflight(artifacts, laterStates, subsequent + '-rc.1', releaseEnvironment(subsequent + '-rc.1'));
  states.get(selector).integrity = 'different bytes';
  assert.throws(() => preflight(artifacts, states, firstStable, env), /different bytes/);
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
