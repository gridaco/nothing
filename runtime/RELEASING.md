# Releasing Nothing

Record the build date and time in ISO 8601 with its UTC offset. That timestamp
identifies the build. Record the hardware, build profile, SDKs, commands, and
results for the artifacts you qualify. Use an Apple Silicon Mac with Metal for
graphics and playback checks.

1. Review [Unreleased changes](CHANGELOG.md#unreleased), the [timeline specification](../timeline/spec/README.md), [film project conventions](format/spec/project-format.md), and [agent workflows](AGENT_READINESS.md).
2. Run the [contributor checks](CONTRIBUTING.md#check-your-work). Build the CLI with `just host-native` and validate the bundled NCF films with `just examples-check`. Use the [OpenUSD reader checks](adapters/openusd/PROFILE.md#local-sdk-and-tests) and the [Cycles integration checks](adapters/cycles/README.md#qualify-the-integration) when those adapters change.
3. For a macOS viewer bundle, follow the [packaging check](hosts/electron/README.md#what-to-run-when-changing-the-host). Open an example in the bundle and exercise playback and export.

<a id="libnothing-and-the-n4-version"></a>

## libnothing and the runtime version

The [release workflow](../.github/workflows/release.yml) builds the
[Python](../sdk/python/README.md) and [JavaScript](../sdk/js/README.md)
authoring packages from one version. The runtime takes its major and minor from
[NCF](../ncf/spec/README.md) and advances its patch for releases on that line.
Both checkouts are private development builds. Candidate builds stage release metadata in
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
both archive names and the metadata inside them. It checks the installed
payload against the source files, including the canonical editor and
license, and prints both SHA-256 digests.

From `runtime/`, with Python 3.11+, uv 0.9.26 and Twine, check the current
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

**The development builds remain private.** The [handoff review](wg/sdk-harness/artist-handoff.md#release-scope)
keeps dev20 private. The [dev21 trial](wg/sdk-harness/authoring-playback.md#private-build-and-repeatability)
is separate from the artist kit. [Issue 199](https://github.com/gridaco/nothing/issues/199)
records the earlier publication requirements. Never push a tag to test
packaging. Preserve verified artifacts and check registry hashes before
retrying missing files. Stop on a mismatched hash.

## Nothing npm packages

The npm release builds the three native runtimes, the `libnothing` authoring
SDK, and the editor SDK from one revision at matching versions on
[one channel](#libnothing-and-the-runtime-version). Import `resolveRuntime`
from `libnothing/runtime` to locate the `nothing-host` worker. The candidate
runtime directory contains the `nothing` CLI, the worker, and the compatibility
executables `n4` and `n4-host`. On Windows each executable has an `.exe` suffix.
Both candidate package sets use `native/n4-runtime.json` and the existing
worker protocol. Released 0.9.9 packages provide the earlier command names.
Edit the [libnothing manifest template](../sdk/js/package.json)
to change its npm metadata. Packaging adds the release version and pins each
optional platform package to that version.
The npm version follows the NCF major and minor format version. The patch
version advances as needed for Nothing package releases on the same format line.
Before making native tarballs public, confirm the distribution terms for their
bundled codecs. [Runtime redistribution](docs/runtime-redistribution.md)

### Select an npm package set

`legacy` is the default for local release commands and manual workflow
dispatches. Version-tagged jobs explicitly select `legacy`. The `branded` set
is an opt-in for building and qualifying candidates during this preparation.
Both sets use the same selector coordinate and pin the three platform packages
from their own set at the exact selector version.

| Package | Legacy | Branded |
| --- | --- | --- |
| macOS arm64 runtime | `@nothing-sdk/n4-darwin-arm64` | `@nothing-sdk/runtime-darwin-arm64` |
| Linux x64 glibc runtime | `@nothing-sdk/n4-linux-x64-gnu` | `@nothing-sdk/runtime-linux-x64-gnu` |
| Windows x64 runtime | `@nothing-sdk/n4-win32-x64` | `@nothing-sdk/runtime-win32-x64` |
| Selector and authoring SDK | `libnothing` | `libnothing` |
| Editor SDK | `@nothing-sdk/n4-editor` | `@nothing-sdk/editor` |

Released exact pins still select their original packages. For 0.9.9, keep
`libnothing@0.9.9` paired with `@nothing-sdk/n4-editor@0.9.9` and retain the
lockfile. The selector in that release pins the three legacy runtimes.
[Released quickstart](https://nothing.graphics/docs/quickstart)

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
version=0.9.10-alpha.1
node --test tools/release/*.test.mjs
release_dir="$(mktemp -d)"
python3 -IB tools/release/check_libnothing.py --candidate "$version" "$release_dir/python"
node tools/release/release.mjs build --version "$version" --output "$release_dir/npm"
```

To rehearse the branded package set locally, build into a separate output
directory. Pass `--package-set branded` to `qualify` and `assemble` for the
same set. Receipts and manifests record the package set, and assembly requires
every candidate to agree on it and on both shared tarball digests.

```sh
node tools/release/release.mjs build --package-set branded --version "$version" --output "$release_dir/branded"
```

Use a fresh output directory outside the checkout. The Python command
needs uv 0.9.26 on PATH and Twine 7.0.0 in the calling interpreter. It
stages a source copy, checks both archives, installs the wheel offline
and runs its tests without changing the private checkout. Use the same
version and clean commit on all native builders.

The npm verifier checks the installed [native inventory](tools/release/verify-native.mjs)
against the checkout revision, Rust lockfile, target, toolchain metadata
and per-file digests. It exercises both CLI names and both worker entry points.
The canonical CLI and worker use their packaged media tools and export H.264/AAC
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

For an authorized branded verification run, select the manual workflow input
`package_set: branded` and set `verification_only: true`. Manual jobs build or
assemble candidates. Version-tagged publishing keeps the legacy selection.

A normal manual dispatch transfers the archives, repeats the comparisons,
rehashes the actual tarballs and uploads `n4-npm` and `nothing-python`.
Both manual modes stop before publication. To assemble downloaded npm
candidates locally, use a fresh output directory.

```sh
node tools/release/release.mjs assemble --version "$version" --output "$release_dir/assembled" \
  /path/to/macos-candidate /path/to/linux-candidate /path/to/windows-candidate
```

For the local branded-package rehearsal, use rebuilt macOS arm64 executables
and the existing local native dependency closure. Synthetic Linux and Windows
inputs can exercise package metadata, archive assembly and receipt rejection.
Full release qualification requires clean macOS arm64, Linux x64 GNU and
Windows x64 builds from one reviewed revision with the pinned dependency
sources. Compare their receipts, verify the assembled archives, and exercise
the installed runtime and editor on each target.

### Channel selection and retries

The [version parser](tools/release/channels.mjs) derives the npm channel
from the version. Once the alpha is available, install it with
`npm install --save-exact libnothing@alpha @nothing-sdk/n4-editor@alpha`.
Keep the lockfile. A saved caret range can resolve a later final release
if a consumer regenerates the lockfile. A plain
install must continue to resolve the matching stable packages. Only final
versions can advance `latest`. Do not move a tag by hand to retry a job.

Before the first npm upload, the publisher checks the five coordinates in the
selected package set. A prerelease requires that each coordinate has the same
stable version at `latest` and that the prerelease has a newer base version.
The branded set also checks that the stable selector pins all three branded
runtimes to that version.
Each release must advance its own channel or resume a partial upload with the
same version, integrity and channel tag.
Stop on a mismatch and preserve the original verified archives.
After each prerelease upload, check that `latest` still names the same
stable version. The publisher cannot roll back a partial upload.

### First branded stable release

The branded preparation ends at build and verification. It requires no npm
sign-in or new registry secrets. A separately approved local maintainer
bootstrap establishes the first public branded stable cohort. Workflow
dispatch remains build-only, and version tags still select `legacy`.

1. Qualify the three clean native builds and assemble the five archives
   from one reviewed revision. Set `version` to an unused stable version
   newer than the public `libnothing@latest`.
   The shared selector version must be fresh because each published version
   has immutable dependency pins.
2. From the reviewed clean checkout, run the read-only bootstrap check
   against the assembled candidate before staging or publishing. It rehashes
   the archives. It expects the four branded peers to lack public registry
   metadata or, on a retry, to have only the approved version, with exact
   integrity and `latest` as the only dist-tag. If `libnothing@latest`
   already points at the bootstrap version, the check requires exact bytes
   at all five coordinates.
   A public `404` reports unavailable public metadata.
   Confirm creation rights for `@nothing-sdk` and publish access to
   `libnothing` through an authorized maintainer. [npm visibility and permissions](https://docs.npmjs.com/package-scope-access-level-and-visibility/)

   ```sh
   node tools/release/release.mjs check-bootstrap --package-set branded --version "$version" --output "$release_dir/assembled"
   ```

3. After approval, the authorized maintainer can run the local bootstrap
   using their npm publishing access and 2FA. It publishes the Windows x64,
   macOS arm64, and Linux x64 GNU archives, then the editor SDK. It rechecks
   all four branded packages in the registry before advancing `libnothing`.
   Retry with the same approved archives, version and tags. Stop and review
   any mismatch before continuing.

   ```sh
   node tools/release/release.mjs publish --package-set branded --bootstrap --version "$version" --output "$release_dir/assembled"
   ```

   For a staged release, a maintainer can separately stage the reviewed
   tarballs with public access and the `latest` tag, and approve them with
   2FA in the same order. Staging a new name can create a public
   `0.0.0-stage` placeholder before the real version is published. This
   placeholder requires the staged approval path because the local
   bootstrap check rejects it.
   [Scoped publishing](https://docs.npmjs.com/creating-and-publishing-scoped-public-packages/) ·
   [Staged publishing](https://docs.npmjs.com/staged-publishing/)
4. Verify `latest` and the exact archive integrity at all five coordinates.
   Run the registry verifier on each native target. It installs the reviewed
   set in a fresh directory and exercises the CLI, worker, editor client
   and export.

   ```sh
   node tools/release/verify.mjs --package-set branded --version "$version" --artifacts "$release_dir/assembled" --registry
   ```

5. Keep existing users on their matching pinned versions during the
   transition. The two sets share the `libnothing` dist-tags, so advancing its
   stable tag changes what an unpinned install selects. Review the
   tag-driven stable cutover separately, after the complete branded cohort
   has passed registry install checks. Reserve the bootstrap version for
   those branded archives while version tags still select the legacy set.
   Later local branded publication uses
   `publish --package-set branded` with an established matched stable set.
   Prereleases require the same stable `latest` on all five branded
   coordinates and a newer base version.

### Publish locally

For an approved legacy release, sign in to npm as a maintainer with 2FA and
publish the assembled release from the source revision that built it.

```sh
node tools/release/release.mjs publish --version "$version" --output "$release_dir/assembled"
node tools/release/verify.mjs --version "$version" --artifacts "$release_dir/assembled" --registry
```

With npm 11.15 or newer, use `channel="$(node tools/release/channels.mjs "$version")"`
and stage each verified tarball with
`npm stage publish <tarball> --tag "$channel" --access public`. Check the staged
integrity against the manifest before approving all native payloads first,
the selector second, and the editor SDK last. Run the registry verification
command once the full package set is public.

### Publish with GitHub Actions

Configure trusted publishing in the npm settings of each package in the
approved set. For newly branded coordinates, do this after their first public
release, and check the shared `libnothing` configuration too. Choose GitHub
Actions with owner `gridaco`, repository `nothing`, workflow filename
`release.yml`, and environment `release`. Enable direct `npm publish` for the
workflow and use `id-token: write` on its hosted publish job. A new connection
must complete its first successful trusted publish within two days or npm
expires it. Create connections close to an approved publish and recreate any
that expired. [npm trusted publishing](https://docs.npmjs.com/trusted-publishers/)

Add `refs/tags/v[0-9]*` to the tag rulesets that restrict
creation and prevent updates and deletion. Keep their `refs/tags/n4-v*` entries
to protect historical tags. Set the `release` environment to accept the
`v[0-9]*` tag pattern and require reviewer approval.

An authorized maintainer pushes `v<version>`, such as `v0.9.9`, on the reviewed
`main` revision. The [release workflow](../.github/workflows/release.yml) takes
the npm version from that tag and builds and verifies the candidate from `runtime/`
before approval. The approved job publishes the exact tarballs in dependency
order. Allow up to 30 minutes per upload for registry visibility.
A separate job resolves the unqualified stable dependency set and installs
the requested channel on each platform. It checks the installed packages
against the assembled tarballs and runs MP4 export with the registry
worker and media tools. Follow the [retry checks](#channel-selection-and-retries)
before rerunning a failed job with the original candidate.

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
