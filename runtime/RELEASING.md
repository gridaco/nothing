# Releasing Nothing

Record the build date and time in ISO 8601 with its UTC offset. That timestamp
identifies the build. Record the hardware, build profile, SDKs, commands, and
results for the artifacts you qualify. Use an Apple Silicon Mac with Metal for
graphics and playback checks.

1. Move the [Unreleased changes](CHANGELOG.md#unreleased) into a `## X.Y.Z` section named for the version you will tag, and preview the [GitHub release notes](#github-release-notes). Review the [timeline specification](../timeline/spec/README.md), [film project conventions](format/spec/project-format.md), and [agent workflows](AGENT_READINESS.md).
2. Run the [contributor checks](CONTRIBUTING.md#check-your-work). Build the CLI with `just host-native` and validate the bundled NCF films with `just examples-check`. Use the [OpenUSD reader checks](adapters/openusd/PROFILE.md#local-sdk-and-tests) and the [Cycles integration checks](adapters/cycles/README.md#qualify-the-integration) when those adapters change.
3. For a macOS viewer bundle, follow the [packaging check](hosts/electron/README.md#what-to-run-when-changing-the-host). Open an example in the bundle and exercise playback and export.

<a id="libnothing-and-the-n4-version"></a>

## libnothing and the runtime version

The [release workflow](../.github/workflows/release.yml) builds the
[Python](../sdk/python/README.md) and [JavaScript](../sdk/js/README.md)
authoring packages from one version. The runtime takes its major and minor from
[NCF](../ncf/spec/README.md) and advances its patch for releases on that line.
Source checkouts carry private development versions so they cannot be
uploaded by accident. Release versions are public on npm and PyPI. Candidate builds stage release metadata in
scratch directories. See [Python distribution](#python-distribution).
Use `nothing.editor` to edit a saved source and `libnothing/runtime` to
locate the optional native runtime.

| Release input | Python version | npm channel |
| --- | --- | --- |
| After `n4-v0.9.8` | `0.9.9.dev1` | Private build, no channel |
| `vX.Y.Z-alpha.1` | `X.Y.Za1` | `alpha` |
| `vX.Y.Z-beta.2` | `X.Y.Zb2` | `beta` |
| `vX.Y.Z-rc.3` | `X.Y.Zrc3` | `rc` |
| `vX.Y.Z` | `X.Y.Z` | `latest` |

Use the exact reviewed tag for a public version. The
[Python version specification](https://packaging.python.org/en/latest/specifications/version-specifiers/#pre-releases)
defines the suffixes. The [package checker](tools/release/check_libnothing.py)
rejects unknown labels, leading zeroes and build metadata. It compares
the expected version with [project metadata](../sdk/python/pyproject.toml),
both archive names and the metadata inside them. It requires POSIX pax
headers in the source archive, verifies both archived manifests against
the build input, checks the installed payload against the source files,
including the canonical editor and license, and prints both SHA-256 digests.

From `runtime/`, with Python 3.11+, uv 0.14.0 and Twine, check the current
private build in a fresh directory.

```sh
out="$(mktemp -d)"
uv build --out-dir "$out" ../sdk/python
twine check --strict "$out"/*.whl "$out"/*.tar.gz
python3 -IB tools/release/check_libnothing.py --after v0.9.9 "$out"
python3 -IB -m unittest discover -s tools/release -p test_check_libnothing.py
```

Keep the historical `n4-v0.9.8` base for the dev21 comparison. Use the
new `v` prefix for future bases here and in
[contributor checks](../.github/workflows/n4-ci.yml). The private package
carries `Private :: Do Not Upload`. The checker's separate `--tag` mode
requires the exact release version and rejects private packages. A tag
string verifies numbering only. It establishes no release authority.

Give each changed trial a fresh development number and retain both
archive hashes. Two dev19 builds carried different guides. A successful
same-version upgrade left the earlier guide installed.

**Development versions stay unpublished.** The [handoff review](wg/sdk-harness/artist-handoff.md#release-scope)
keeps dev20 private. The [dev21 trial](wg/sdk-harness/authoring-playback.md#private-build-and-repeatability)
is separate from the artist kit. [Issue 199](https://github.com/gridaco/nothing/issues/199)
records the earlier publication requirements. Never push a tag to test
packaging. Preserve verified artifacts and check registry hashes before
retrying missing files. Stop on a mismatched hash.

## Nothing npm packages

The release builds the same version across five coordinates from one revision.

| Package | npm coordinate |
| --- | --- |
| macOS arm64 runtime | `@nothing-sdk/runtime-darwin-arm64` |
| Linux x64 glibc runtime | `@nothing-sdk/runtime-linux-x64-gnu` |
| Windows x64 runtime | `@nothing-sdk/runtime-win32-x64` |
| Selector and authoring SDK | `libnothing` |
| Editor SDK | `@nothing-sdk/editor` |

The [selector manifest](../sdk/js/package.json) pins each optional platform
package to its exact version. Import `resolveRuntime` from
`libnothing/runtime` to find the directory and worker. The package ships
`nothing`, `nothing-host`, `ffmpeg`, `ffprobe` and `ffmpeg-nothing-export`
beside `native/nothing-runtime.json`. Executables have an `.exe` suffix
on Windows.

The version follows the NCF major and minor format version and advances
its patch for releases on that line. Before making native tarballs public,
review the distribution terms for bundled codecs. [Runtime redistribution](docs/runtime-redistribution.md)

### Build a candidate

Use a clean reviewed checkout, Python 3.12 or newer, CMake, Ninja, Node 24,
and the pinned pnpm and Rust toolchains. The macOS builder uses an Apple
Silicon Mac with Metal, Xcode command-line tools, and pkg-config. The Linux
builder uses Ubuntu 22.04 x64 for its glibc 2.35 baseline and LLVM 22 for
Skia and its bindings. The Windows builder uses an MSVC x64 developer shell,
LLVM 22 with libclang, MSYS2 for native dependency builds, and Direct3D 12
for playback. Set `LLVM_HOME` to the LLVM installation and put its `bin`
directory on `PATH`.
See the platform setup in the [release workflow](../.github/workflows/release.yml).
Use a desktop session when verifying playback locally. Linux CI uses Xvfb,
and Linux and Windows CI use SDL’s dummy audio driver.

Windows installations use the x64 [Microsoft Visual C++ v14 Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist).

```sh
pnpm install --frozen-lockfile
npm ci --ignore-scripts --prefix ../sdk/js
version=0.9.10
node --test tools/release/*.test.mjs
release_dir="$(mktemp -d)"
python3 -IB tools/release/check_libnothing.py --candidate "$version" "$release_dir/python"
node tools/release/release.mjs build --version "$version" --output "$release_dir/npm"
```

Receipts and manifests record the exact package identities. Assembly verifies
each platform's archives and requires both shared tarball digests to agree.

Use a fresh output directory outside the checkout. The Python command
needs uv 0.14.0 on PATH and Twine 7.0.0 in the calling interpreter. It
stages a source copy, checks both archives, installs the wheel offline
and runs its tests without changing the private checkout. Use the same
version and clean commit on all native builders.

The npm verifier checks the installed [native inventory](tools/release/verify-native.mjs)
against the checkout revision, Rust lockfile, target, toolchain metadata
and per-file digests. The CLI and worker use their packaged media tools and export H.264/AAC
with the bundled helper, ffprobe and FFmpeg. For the two-second smoke film,
[check every decoded picture timestamp](tools/release/verify-movie.mjs)
against the 24 fps grid and verify audio in both channels before and after
the cut. Allow one AAC packet of padding. The Nothing
Electron harness checks the first frame, forward and backward scrubbing,
playback, export progress, replacement, and cancellation.
Both candidate and registry checks open scratch copies of two films. The
installed CLI checks each project and the installed editor client asks the
worker to render in strict mode. [Offbeat](examples/offbeat/README.md) tests
progressive reveal, refitted strokes and scattered marks at frames 13, 29,
123 and 174. [Wren](examples/wren/README.md) tests a reusable action by
seeking to the open palm at frame 210 and back to the curled hand at 204.
Review the [pixel checks](tools/release/verify-examples.mjs) when either
film changes.
The build writes the host’s native tarball,
the shared selector and SDK, and a candidate manifest with their integrity
hashes. The native package includes the runtime inventory, build inputs,
licenses, and corresponding third-party notices and source.

On GitHub Actions, use a manual dispatch on a reviewed branch.
With `verification_only`, each native runner sends its manifest as a job
output. The [receipt comparison](tools/release/receipts.mjs) requires one
clean build per target at this commit, version and channel. Both shared
npm packages must have identical SHA-256 and SHA-512 digests on all three.
The Python candidate must also pass. No job uploads archives in this mode.
Only run a workflow on a remote revision when authorized.

```sh
branch=$(git branch --show-current)
gh workflow run release.yml --ref "$branch" -f version="$version" -f verification_only=true
```

A manual dispatch with `verification_only: false` transfers the archives,
repeats the comparisons, rehashes the tarballs and uploads `nothing-npm`
and `nothing-python`. Both manual
modes stop before publication. To assemble downloaded npm candidates locally,
use a fresh output directory.

```sh
node tools/release/release.mjs assemble --version "$version" --output "$release_dir/assembled" \
  /path/to/macos-candidate /path/to/linux-candidate /path/to/windows-candidate
```

For a local package rehearsal, use rebuilt macOS arm64 executables
and the existing local native dependency closure. Synthetic Linux and Windows
inputs can exercise package metadata, archive assembly and receipt rejection.
Full release qualification requires clean macOS arm64, Linux x64 GNU and
Windows x64 builds from one reviewed revision with the pinned dependency
sources. Compare their receipts, verify the assembled archives, and exercise
the installed runtime and editor on each target.

### Channel selection and retries

The [version parser](tools/release/channels.mjs) derives the npm channel
from the version. Install a released alpha with
`npm install --save-exact libnothing@alpha @nothing-sdk/editor@alpha`.
Keep the lockfile. A plain install selects the matching stable packages.
Only final versions can advance `latest`.

After the first stable release, the publisher requires a stable selector
that pins all three current platform packages. A prerelease requires the
same stable `latest` on all five packages and a newer base version. Before
advancing `libnothing`, the publisher rechecks the runtimes and editor in
the registry. To resume a partial npm release, rerun the failed publish job
in the original workflow run so it uses the original verified archives.
Stop if a published version, integrity or tag differs.

### First stable release on the current packages

Use the normal protected stable tag on the reviewed `main` revision, for
example `v0.9.10`, to release both npm and PyPI. Confirm the four reserved
npm names and the trusted publisher settings below before tagging.

Only the protected stable tag run of `release.yml` can make this transition.
The npm job requires `libnothing@latest` to be `0.9.9` with its original
three exact runtime pins. Each current runtime and the editor must have only
its `0.0.0-stage` reservation or already match the tagged archive byte for
byte at `latest`. The job verifies all four packages before publishing
`libnothing`. PyPI follows successful npm publication and its own approval.

### Publish locally

For a subsequent approved release, publish the assembled archives from the
source revision that built them using maintainer credentials with 2FA.

```sh
node tools/release/release.mjs publish --version "$version" --output "$release_dir/assembled"
node tools/release/verify.mjs --version "$version" --artifacts "$release_dir/assembled" --registry
```

For maintainer staging, use `channel="$(node tools/release/channels.mjs "$version")"`
and compare staged integrity against the manifest before approving the native
packages, the editor, then the selector. Run registry verification when the
complete release is public.

### Publish with GitHub Actions

For all five npm packages, configure owner `gridaco`, repository `nothing`,
workflow `release.yml`, environment `release`, and permission for direct
`npm publish`. Keep the existing package reservations. The protected npm
job uses `id-token: write`. npm expires a new connection if its first
trusted publication does not complete within two days.
[npm trusted publishing](https://docs.npmjs.com/trusted-publishers/)

Protect `refs/tags/v[0-9]*` from unauthorized creation, updates and deletion.
Keep the tag protections for historic releases. The `release` environment
accepts the current version-tag pattern and requires reviewer approval.

An authorized maintainer can push a `v<version>` tag on the reviewed `main`
revision after release approval.
The [release workflow](../.github/workflows/release.yml) builds and verifies
the packages from `runtime/`. The approved job publishes the exact tarballs
in dependency order and allows up to 30 minutes per upload for registry
visibility. A separate job checks the installed packages and performs MP4
export on each platform. For retries, use the original candidate and
follow the [channel checks](#channel-selection-and-retries).

### GitHub release notes

A tagged run publishes a GitHub release after npm, PyPI and the installed
package checks succeed. The notes come from that version's
[changelog](CHANGELOG.md) section. The run stops before building if the tag has
no section. A build-only run shows a warning. Preview the notes from `runtime/`.

```sh
node tools/release/notes.mjs --version "$version"
```

Relative links in the section point to the tagged files. If this job fails
after the packages are public, rerun it from the same workflow run. It leaves
an existing release unchanged. Prereleases are marked as such and never become
the latest release.

### Python distribution

The [Python SDK](../sdk/python/README.md) builds a wheel and source distribution
for `libnothing` on PyPI. The tagged release workflow accepts stable tags of
the form `vX.Y.Z` and numbered `alpha`, `beta`, and `rc` prereleases. A tag
of the form `vX.Y.Z-rc.1` becomes `X.Y.Zrc1` on PyPI.

Add a GitHub Actions Trusted Publisher to the existing `libnothing` project on
PyPI. Use owner `gridaco`, repository `nothing`, workflow filename `release.yml`,
and environment `release`. The PyPI job uploads the verified Python artifacts
after npm publication succeeds and the PyPI deployment is approved.
This keeps PyPI from publishing a tagged candidate before the first stable npm release.
Manual workflow runs can build and test the artifacts for both registries.
[PyPI trusted publishing](https://docs.pypi.org/trusted-publishers/adding-a-publisher/)
