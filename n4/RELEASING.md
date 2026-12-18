# Releasing N4

Record the build date and time in ISO 8601 with its UTC offset. That timestamp
identifies the build. Record the hardware, build profile, SDKs, commands, and
results for the artifacts you qualify. Use an Apple Silicon Mac with Metal for
graphics and playback checks.

1. Review [Unreleased changes](CHANGELOG.md#unreleased), the [timeline specification](../timeline/spec/README.md), [N4 project conventions](format/spec/project-format.md), and [agent workflows](AGENT_READINESS.md).
2. Run the [contributor checks](CONTRIBUTING.md#check-your-work). Build the CLI with `just host-native` and validate the bundled NCF films with `just examples-check`. Use the [OpenUSD reader checks](adapters/openusd/PROFILE.md#local-sdk-and-tests) and the [N4 Cycles integration checks](adapters/cycles/README.md#qualify-the-integration) when those adapters change.
3. For a macOS viewer bundle, follow the [packaging check](hosts/electron/README.md#what-to-run-when-changing-the-host). Open an example in the bundle and exercise playback and export.

## libnothing and the N4 version

The [release workflow](../.github/workflows/release.yml) builds the
[Python](../sdk/python/README.md) and [JavaScript](../sdk/js/README.md)
authoring packages from one version. N4 takes its major and minor from
[NCF](../ncf/spec/README.md) and advances its patch for releases on that line.
Both checkouts are private development builds. Only the candidate workflow
stages release metadata. See [Python distribution](#python-distribution).
Use `nothing.editor` to edit a saved source and `libnothing/runtime` to
locate the optional native runtime.

| N4 input | Python version | Use |
| --- | --- | --- |
| After `n4-v0.9.8` | `0.9.9.dev1` | First private build for the next patch. Increment the development number for another trial. |
| `vX.Y.Z-alpha.1` | `X.Y.Za1` | Alpha |
| `vX.Y.Z-beta.2` | `X.Y.Zb2` | Beta |
| `vX.Y.Z-rc.3` | `X.Y.Zrc3` | Release candidate |
| `vX.Y.Z` | `X.Y.Z` | Final |

Use the exact reviewed tag for a public version. The
[Python version specification](https://packaging.python.org/en/latest/specifications/version-specifiers/#pre-releases)
defines the suffixes. The [package checker](tools/release/check_libnothing.py)
rejects unknown labels, leading zeroes and build metadata. It compares
the expected version with [project metadata](../sdk/python/pyproject.toml),
both archive names and the metadata inside them. It checks the installed
payload against the source files, including the canonical editor and
license, and prints both SHA-256 digests.

From `n4/`, with Python 3.11+, uv 0.9.26 and Twine, check the current
private build in a fresh directory.

```sh
out="$(mktemp -d)"
uv build --out-dir "$out" ../sdk/python
twine check --strict "$out"/*.whl "$out"/*.tar.gz
python3 -IB tools/release/check_libnothing.py --after n4-v0.9.8 "$out"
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

**The development builds remain private.** The [handoff review](wg/sdk-harness/artist-handoff.md#release-scope)
keeps dev20 private. The [dev21 trial](wg/sdk-harness/authoring-playback.md#private-build-and-repeatability)
is separate from the artist kit. [Issue 199](https://github.com/gridaco/nothing/issues/199)
records the earlier publication requirements. Never push a tag to test
packaging. Preserve verified artifacts and check registry hashes before
retrying missing files. Stop on a mismatched hash.

## Nothing npm packages

The npm release builds the macOS arm64, Linux x64 GNU, and Windows x64
`@nothing-sdk/n4-*` runtimes, the `libnothing` authoring SDK, and the
`@nothing-sdk/n4-editor` SDK from one revision and publishes matching
versions under `latest`. `libnothing` pins each native runtime as an exact
optional dependency. Import `resolveRuntime` from `libnothing/runtime`.
The runtime directory contains the
`n4` CLI and `n4-host` worker.
Edit the [libnothing manifest template](../sdk/js/package.json)
to change its npm metadata. Packaging adds the release version and pins each
optional platform package to that version.
The npm version follows the NCF major and minor format version. The patch
version advances as needed for N4 package releases on the same format line.
Before making native tarballs public, confirm the distribution terms for their
bundled codecs. [Runtime redistribution](docs/runtime-redistribution.md)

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
version=0.9.9
release_dir="$(mktemp -d)"
node tools/release/release.mjs build --version "$version" --output "$release_dir/npm"
```

Each build checks the SDK, the installed CLI and worker with their packaged
media tools, and H.264/AAC export using the bundled helper and ffprobe. The N4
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

On GitHub Actions, use manual dispatch to build and verify the three native
candidates. Use `verification_only` to run those checks without uploading
tarballs while redistribution is under review.

```sh
branch=$(git branch --show-current)
gh workflow run release.yml --ref "$branch" -f version="$version" -f verification_only=true
```

A normal manual dispatch uploads the assembled release as the `n4-npm`
artifact. To assemble the candidates from the same clean revision, run:

```sh
node tools/release/release.mjs assemble --version "$version" --output "$release_dir/npm" \
  /path/to/macos-candidate /path/to/linux-candidate /path/to/windows-candidate
```

### Publish locally

Sign in to npm as a maintainer and keep 2FA enabled. Publish an assembled
release from the source revision that built it.

```sh
node tools/release/release.mjs publish --version "$version" --output "$release_dir/npm"
node tools/release/verify.mjs --version "$version" --artifacts "$release_dir/npm" --registry
```

With npm 11.15 or newer, stage the same tarballs with
`npm stage publish <tarball> --tag latest --access public`. Check the staged
integrity against the manifest before approving all native payloads first,
the selector second, and the editor SDK last. Run the registry verification
command once the full package set is public.

### Publish with GitHub Actions

Configure trusted publishing for each npm package in the set, including
`libnothing` and `@nothing-sdk/n4-win32-x64`, with owner `gridaco`, repository `nothing`,
workflow filename `release.yml`, and environment `release`. Enable the direct
`npm publish` action. Add `refs/tags/v[0-9]*` to the tag rulesets that restrict
creation and prevent updates and deletion. Keep their `refs/tags/n4-v*` entries
to protect historical tags. Set the `release` environment to accept the
`v[0-9]*` tag pattern and require reviewer approval.
[npm trusted publishing](https://docs.npmjs.com/trusted-publishers/)

An authorized maintainer pushes `v<version>`, such as `v0.9.9`, on the reviewed
`main` revision. The [release workflow](../.github/workflows/release.yml) takes
the npm version from that tag and builds and verifies the candidate from `n4/`
before approval. The approved job publishes the exact tarballs in dependency
order. A separate job installs the selector and editor
SDK by package name and checks that the default install resolves the release
version, matches the verified tarball contents, and exports MP4 with the
registry-installed worker and tools on all three platforms. The publish job
allows up to 30 minutes per upload for npm to serve the expected integrity and `latest`
tag. Publish one increasing version at a time. After a partial upload, rerun the
failed jobs to reuse the original candidate. The publisher skips an existing
package when its integrity matches and its `latest` tag points to the release
version.

### Python distribution

The [Python SDK](../sdk/python/README.md) builds a wheel and source distribution
for `libnothing` on PyPI. Use a stable release tag such as `v0.9.9` or a numbered
prerelease such as `v0.9.9-rc.1`. The latter becomes `0.9.9rc1` on PyPI. The
workflow also accepts numbered `alpha` and `beta` prereleases.

Add a GitHub Actions Trusted Publisher to the existing `libnothing` project on
PyPI. Use owner `gridaco`, repository `nothing`, workflow filename `release.yml`,
and environment `release`. The PyPI job uploads the verified Python artifacts
after the npm and Python candidates pass and the deployment is approved.
Manual workflow runs can build and test the artifacts for both registries.
[PyPI trusted publishing](https://docs.pypi.org/trusted-publishers/adding-a-publisher/)
