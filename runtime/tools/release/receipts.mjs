import assert from 'node:assert/strict';
import { getPackageSet, selector, tarballName } from './targets.mjs';

// Older manifests describe the legacy coordinates. Callers also check every package name.
export function checkReceiptPackageSet(manifest, packageSet) {
  const recorded = Object.hasOwn(manifest, 'packageSet') ? manifest.packageSet : 'legacy';
  assert.equal(recorded, packageSet, `Expected ${packageSet} package set, got ${recorded}`);
}

// Verification-only runs compare recorded digests. Assembly also rehashes the tarballs.
export function checkReceipts(manifests, { version, channel, commit, packageSet = 'legacy' }) {
  const { editor, targets } = getPackageSet(packageSet);
  const missing = new Set(Object.keys(targets));
  const seen = new Map();
  for (const manifest of manifests) {
    const { target, artifacts } = manifest;
    assert(missing.delete(target), `Unknown or duplicate candidate: ${target}`);
    checkReceiptPackageSet(manifest, packageSet);
    assert.equal(manifest.version, version, `Wrong candidate version: ${target}`);
    assert.equal(manifest.channel, channel, `Wrong candidate channel: ${target}`);
    assert.equal(manifest.commit, commit, `Wrong candidate revision: ${target}`);
    assert.equal(manifest.dirty, false, `Expected a clean checkout: ${target}`);

    const expected = new Set([targets[target].name, selector, editor]);
    for (const { name, filename, sha256, integrity } of artifacts) {
      assert(expected.delete(name), `Unexpected or duplicate package for ${target}: ${name}`);
      assert.equal(filename, tarballName(name, version), `Wrong filename for ${name}`);
      assert.match(sha256, /^[a-f0-9]{64}$/, `Invalid SHA-256 for ${name}`);
      // A 64-byte SHA-512 has 85 full base64 digits and two bits before padding.
      assert.match(integrity, /^sha512-[A-Za-z0-9+/]{85}[AQgw]==$/, `Invalid SHA-512 integrity for ${name}`);
      if (seen.has(name)) {
        assert.deepEqual({ sha256, integrity }, seen.get(name), `${name} differs between platform builds`);
      }
      seen.set(name, { sha256, integrity });
    }
    assert(!expected.size, `Missing packages for ${target}: ${[...expected].join(', ')}`);
  }
  assert(!missing.size, 'Missing candidates: ' + [...missing].join(', '));
}
