import { isDeepStrictEqual } from 'node:util';
import { getPackageSet, selector, selectorDependencies } from './targets.mjs';

// Keep the shared release vocabulary in sync with check_libnothing.expected_version.
const pattern = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-(alpha|beta|rc)\.(0|[1-9]\d*))?$/;

function parse(version) {
  const match = pattern.exec(version);
  if (!match) throw new Error('Expected X.Y.Z or X.Y.Z-(alpha|beta|rc).N, got ' + version);
  const [, major, minor, patch, channel = 'latest', serial = '0'] = match;
  return { channel, numbers: [major, minor, patch, serial].map(BigInt) };
}

export function releaseChannel(version) {
  return parse(version).channel;
}

// Compare within one channel, or against the stable line. A final release
// supersedes every prerelease of the same patch.
function checkTag(name, tag, current, version) {
  const previous = parse(current);
  const next = parse(version);
  if (previous.channel !== tag) throw new Error(name + '@' + tag + ' points outside its channel: ' + current);
  for (const i of [0, 1, 2, 3]) {
    if (i === 3 && tag !== next.channel) break;
    if (previous.numbers[i] < next.numbers[i]) return;
    if (previous.numbers[i] > next.numbers[i]) break;
  }
  if (current !== version) throw new Error(name + '@' + tag + ' already points to newer release ' + current);
}

function checkPackageSet(artifacts, states, packageSet) {
  const { editor, targets } = getPackageSet(packageSet);
  const remaining = new Set([selector, editor, ...Object.values(targets).map(({ name }) => name)]);
  if (states.size !== remaining.size)
    throw new Error('Expected registry state for every package in the ' + packageSet + ' set');
  for (const { name } of artifacts) {
    if (!remaining.delete(name) || !states.has(name))
      throw new Error('Unexpected or duplicate package in the ' + packageSet + ' set: ' + name);
  }
  if (remaining.size)
    throw new Error('Missing packages in the ' + packageSet + ' set: ' + [...remaining].join(', '));
}

// Check the complete set before the first write, including retries after a partial upload.
export function preflight(artifacts, states, version, packageSet = 'legacy') {
  checkPackageSet(artifacts, states, packageSet);
  const channel = releaseChannel(version);
  const shared = states.get(selector);
  const stable = shared.tags.latest;
  for (const { name, integrity } of artifacts) {
    const remote = states.get(name);
    if (channel !== 'latest') {
      if (!stable || remote.tags.latest !== stable)
        throw new Error('Expected a matching stable default across all packages before a prerelease');
      checkTag(name, 'latest', remote.tags.latest, version);
    } else if (packageSet === 'branded') {
      const latest = remote.tags.latest;
      // A peer advanced on a previous attempt must have been part of the older stable cohort.
      const advanced = latest === version && remote.versions.includes(stable);
      if (!stable || (latest !== stable && !advanced))
        throw new Error('Expected an established matching branded stable baseline. Use --bootstrap for the first branded release');
    }
    const current = remote.tags[channel];
    if (current) checkTag(name, channel, current, version);
    if (remote.integrity && remote.integrity !== integrity)
      throw new Error('npm already has different bytes for ' + name + '@' + version);
    if (Boolean(remote.integrity) !== (current === version))
      throw new Error(name + '@' + channel + ' and the stored version disagree, check before retrying');
  }
  if (packageSet === 'branded' && !isDeepStrictEqual(shared.latestDependencies, selectorDependencies(stable, packageSet)))
    throw new Error(selector + '@latest must pin the matching branded runtime versions');
}

// Return whether all new coordinates are already verified at the bootstrap version.
export function preflightBootstrap(artifacts, states, version) {
  checkPackageSet(artifacts, states, 'branded');
  if (releaseChannel(version) !== 'latest')
    throw new Error('The first branded release must be stable');
  const shared = states.get(selector);
  const previous = shared.tags.latest;
  let peersReady = true;
  for (const { name, integrity } of artifacts.filter(({ name }) => name !== selector)) {
    const remote = states.get(name);
    if (remote.exists === false && !remote.integrity && !Object.keys(remote.tags).length) {
      peersReady = false;
      continue;
    }
    if (remote.integrity !== integrity || remote.tags.latest !== version ||
        Object.keys(remote.tags).length !== 1 || remote.versions.length !== 1)
      throw new Error(name + ' is already present without an exact bootstrap version, integrity and sole latest tag');
  }
  if (!shared.exists || !previous)
    throw new Error(selector + ' must have an existing stable latest before bootstrap');
  if (previous === version) {
    if (!peersReady || shared.integrity !== artifacts.find(({ name }) => name === selector).integrity)
      throw new Error(selector + ' can resume at ' + version + ' only after confirming the exact bytes and all branded packages');
  } else {
    if (shared.integrity) throw new Error(selector + '@' + version + ' is already published without the requested latest tag');
    checkTag(selector, 'latest', previous, version);
  }
  return peersReady;
}

export function confirmed({ name, integrity }, version, remote, previous) {
  const channel = releaseChannel(version);
  if (channel !== 'latest' && remote.tags.latest !== previous.tags.latest)
    throw new Error(name + '@latest changed during prerelease publication');
  if (remote.integrity && remote.integrity !== integrity)
    throw new Error('Registry integrity mismatch for ' + name + '@' + version);
  return remote.integrity === integrity && remote.tags[channel] === version;
}

if (import.meta.main) console.log(releaseChannel(process.argv[2]));
