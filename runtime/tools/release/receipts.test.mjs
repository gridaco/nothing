import assert from 'node:assert/strict';
import { hash } from 'node:crypto';
import test from 'node:test';
import { checkReceipts } from './receipts.mjs';
import { sdk, selector, tarballName, targets } from './targets.mjs';

const release = { version: '1.2.3-alpha.1', channel: 'alpha', commit: 'a'.repeat(40) };

function receipts() {
  return Object.entries(targets).map(([target, native]) => ({
    ...release, target, dirty: false,
    artifacts: [native.name, selector, sdk].map(name => ({
      name, filename: tarballName(name, release.version),
      sha256: hash('sha256', name), integrity: 'sha512-' + hash('sha512', name, 'base64'),
    })),
  }));
}

test('one matching receipt per target in any arrival order', () => {
  const manifests = receipts().reverse();
  checkReceipts(manifests, release);
  assert.throws(() => checkReceipts(manifests.slice(1), release), /Missing candidates/);
  manifests[0] = manifests[1];
  assert.throws(() => checkReceipts(manifests, release), /duplicate candidate/);
});

test('receipts reject the previous editor and runtime coordinates', () => {
  for (const [index, name] of [[0, '@nothing-sdk/n4-darwin-arm64'], [2, '@nothing-sdk/n4-editor']]) {
    const manifests = receipts();
    Object.assign(manifests[0].artifacts[index], { name, filename: tarballName(name, release.version) });
    assert.throws(() => checkReceipts(manifests, release), /Unexpected or duplicate package/);
  }
});

test('every candidate must match the requested release and clean revision', () => {
  for (const mismatch of [{ version: '1.2.3' }, { channel: 'latest' }, { commit: 'b'.repeat(40) },
    { dirty: true }, { dirty: undefined }, { target: 'other' }]) {
    const manifests = receipts();
    Object.assign(manifests[1], mismatch);
    assert.throws(() => checkReceipts(manifests, release), assert.AssertionError);
  }
});

test('requires exactly the two shared packages and the correct platform tarball', () => {
  const manifests = receipts();
  const { artifacts } = manifests[0];
  const native = artifacts.shift();
  assert.throws(() => checkReceipts(manifests, release), /Missing packages/);
  artifacts.push(manifests[1].artifacts[0]);
  assert.throws(() => checkReceipts(manifests, release), /Unexpected or duplicate package/);
  artifacts.pop();
  artifacts.push(native, native);
  assert.throws(() => checkReceipts(manifests, release), /duplicate package/);
});

test('checks filenames and both digest formats even for unique native packages', () => {
  for (const mismatch of [{ filename: '../other.tgz' }, { sha256: 'x'.repeat(64) },
    { integrity: undefined }, { integrity: 'sha512-YQ==' }, { integrity: 'sha512-' + 'a'.repeat(86) + '==' }]) {
    const manifests = receipts();
    Object.assign(manifests[0].artifacts[0], mismatch);
    assert.throws(() => checkReceipts(manifests, release), assert.AssertionError);
  }
});

test('both hashes must agree across platforms for each shared package', () => {
  for (const name of [selector, sdk]) {
    for (const key of ['sha256', 'integrity']) {
      const manifests = receipts();
      const { artifacts } = manifests[2];
      artifacts.find(pkg => pkg.name === name)[key] = artifacts[0][key];
      assert.throws(() => checkReceipts(manifests, release), /differs between platform builds/);
    }
  }
});
