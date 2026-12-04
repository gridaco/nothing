# Releasing N4

Record the build date and time in ISO 8601 with its UTC offset. That timestamp
identifies the build. Record the hardware, build profile, SDKs, commands, and
results for the artifacts you qualify. Use an Apple Silicon Mac with Metal for
graphics and playback checks.

1. Review [Unreleased changes](CHANGELOG.md#unreleased), the [timeline specification](../timeline/spec/README.md), [N4 project conventions](format/spec/project-format.md), and [agent workflows](AGENT_READINESS.md).
2. Run the [contributor checks](CONTRIBUTING.md#check-your-work). Build the CLI with `just host-native` and validate the bundled NCF films with `just examples-check`. Use the [OpenUSD reader checks](adapters/openusd/PROFILE.md#local-sdk-and-tests) and the [N4 Cycles integration checks](adapters/cycles/README.md#qualify-the-integration) when those adapters change.
3. For a macOS viewer bundle, follow the [packaging check](hosts/electron/README.md#what-to-run-when-changing-the-host). Open an example in the bundle and exercise playback and export.

## Apple Silicon npm prereleases

The npm release builds the native runtime, selector, and editor SDK from one
revision and publishes a matching version of all three under `next`. The
selector installs the Apple Silicon payload as an exact optional dependency.

### Build a candidate

Use an Apple Silicon Mac with Metal, Xcode command-line tools, Python 3.12 or
newer, CMake, Ninja, pkg-config, Node 24, and the pinned pnpm and Rust toolchains.
From `n4/`, use a clean reviewed checkout and choose an unused npm prerelease
version.

```sh
pnpm install --frozen-lockfile
version=0.1.0-alpha.4
release_dir="$(mktemp -d)"
node tools/release/release.mjs build --version "$version" --output "$release_dir/npm"
```

The build checks the SDK and the installed packages, including the worker with
its bundled media tools. It writes the three tarballs and a release manifest
with their integrity hashes. The native package includes the runtime inventory,
build inputs, licenses, and corresponding third-party notices and source.

On GitHub Actions, run **Release N4 npm packages** with the same version input
to build and download a candidate. Manual dispatch only builds and verifies.
Use the files from a successful run as a set.

### Publish locally

For an early prerelease, sign in to npm as a maintainer and keep 2FA enabled.
Publish a verified candidate from the source revision that built it.

```sh
node tools/release/release.mjs publish --version "$version" --output "$release_dir/npm"
node tools/release/verify.mjs --version "$version" --artifacts "$release_dir/npm" --registry
```

With npm 11.15 or newer, stage the same three tarballs with
`npm stage publish <tarball> --tag next --access public`. Check the staged
integrity against the manifest before approving the native payload first,
the selector second, and the editor SDK last. Run the registry verification
command once all three are public.

### Publish with GitHub Actions

When ready for the first tag release, configure each existing npm package with
owner `gridaco`, repository `nothing`, workflow filename `release.yml`, and
environment `release`. Enable the direct `npm publish` action. Protect the
`n4-v*` tags. Set the `release` environment to accept only those tags and
require reviewer approval.
[npm trusted publishing](https://docs.npmjs.com/trusted-publishers/)

An authorized maintainer pushes `n4-v<version>` on the reviewed `main`
revision. The [release workflow](../.github/workflows/release.yml) builds and
verifies the candidate before approval. The approved job publishes the exact
tarballs in dependency order and a separate job checks a fresh registry
install of the same tarball contents. The publish job allows up to 30 minutes
per upload for npm to serve the expected integrity and `next` tag. Publish one
increasing version at a time. After a partial upload, rerun the failed jobs to
reuse the original candidate. The publisher skips an existing package when its
integrity matches and its `next` tag points to the release version.
