# Releasing N4

Record the build date and time in ISO 8601 with its UTC offset. That timestamp
identifies the build. Record the hardware, build profile, SDKs, commands, and
results for the artifacts you qualify. Use an Apple Silicon Mac with Metal for
graphics and playback checks.

1. Review [Unreleased changes](CHANGELOG.md#unreleased), the [timeline specification](../timeline/spec/README.md), [N4 project conventions](format/spec/project-format.md), and [agent workflows](AGENT_READINESS.md).
2. Run the [contributor checks](CONTRIBUTING.md#check-your-work). Build the CLI with `just host-native` and validate the bundled NCF films with `just examples-check`. Use the [OpenUSD reader checks](adapters/openusd/PROFILE.md#local-sdk-and-tests) and the [N4 Cycles integration checks](adapters/cycles/README.md#qualify-the-integration) when those adapters change.
3. For a macOS viewer bundle, follow the [packaging check](hosts/electron/README.md#what-to-run-when-changing-the-host). Open an example in the bundle and exercise playback and export.

## N4 npm packages

The npm release builds the macOS arm64 and Linux x64 GNU runtimes, selector,
and editor SDK from one revision and publishes matching versions under
`next`. The selector pins each native runtime as an exact optional dependency.
The npm version follows the NCF major and minor format version. The patch
version advances as needed for N4 package releases on the same format line.

### Build a candidate

Use a clean reviewed checkout, Python 3.12 or newer, CMake, Ninja, pkg-config,
Node 24, and the pinned pnpm and Rust toolchains. The macOS builder uses an
Apple Silicon Mac with Metal and Xcode command-line tools. The Linux builder
uses Ubuntu 22.04 x64 for its glibc 2.35 baseline and LLVM 22 for Skia and
its bindings. See
[Release N4 npm packages](../.github/workflows/release.yml) for the Linux
graphics, audio, and compiler prerequisites. Run from a desktop session or
use Xvfb and SDL’s dummy audio driver on the Linux CI runner.

```sh
pnpm install --frozen-lockfile
version=0.9.0
release_dir="$(mktemp -d)"
node tools/release/release.mjs build --version "$version" --output "$release_dir/npm"
```

Each build checks the SDK, the installed worker with its packaged media tools,
and playback in the N4 Electron harness. It writes the host’s native tarball,
the shared selector and SDK, and a candidate manifest with their integrity
hashes. The native package includes the runtime inventory, build inputs,
licenses, and corresponding third-party notices and source.

On GitHub Actions, use manual dispatch to build and verify both candidates.
The `n4-npm` artifact contains the assembled release. To assemble two local
candidates from the same clean revision, run:

```sh
node tools/release/release.mjs assemble --version "$version" --output "$release_dir/npm" \
  /path/to/macos-candidate /path/to/linux-candidate
```

### Publish locally

Sign in to npm as a maintainer and keep 2FA enabled. Publish an assembled
release from the source revision that built it.

```sh
node tools/release/release.mjs publish --version "$version" --output "$release_dir/npm"
node tools/release/verify.mjs --version "$version" --artifacts "$release_dir/npm" --registry
```

With npm 11.15 or newer, stage the same tarballs with
`npm stage publish <tarball> --tag next --access public`. Check the staged
integrity against the manifest before approving both native payloads first,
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
