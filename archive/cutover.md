# Nothing cutover records

[Issue 209](https://github.com/gridaco/nothing/issues/209) retires the former
private names in the checkout. The current guides, RFCs, changelogs and
measurement tables use Nothing, `runtime/` and the current SDK imports.
For an exact quotation, original command, artifact key or recorded hash,
use the original revision. A renamed table does not represent another run.

## Retrieve the original records

The last main revision before this change is
`81334ab59baf9a8e88e0573a88c667585d92afee`. It contains the original
upgrade table, experimental XML writers, viewer profile selection, rig
approval manifest, build scripts and receipts. The checkout includes
older engine evidence by Git tree ID. The prefix `39af076a:` selects the
native workspace tree in commit `b95c2dedcee4354b8c45c8d72c68fb8df00e96c3`.
Paths after the colon are relative to that tree.

From the repository root, use a full clone or fetch the two **commits**
first. The commands below read Git objects without switching branches.

```sh
before=81334ab59baf9a8e88e0573a88c667585d92afee
earlier=b95c2dedcee4354b8c45c8d72c68fb8df00e96c3
workspace=39af076aa5ed52a110a52414627b7a340c06759a
git cat-file -e "$before^{commit}"
git ls-tree "$earlier" | grep "$workspace"
git show "${before}:runtime/CHANGELOG.md"
git show "${before}:runtime/hosts/electron/src/main/index.ts" | grep -F app.setName
git show "${workspace}:examples/kinetic-headline/mark.xml"
out=$(mktemp -d)
git archive "$workspace" | tar -x -C "$out"
```

The [rig approval](../ncf/rfcs/rig-primitives/review/README.md#approved-manifest)
includes a check for its original path-sensitive candidate ID. Use the
[brush comparison](../ncf/rfcs/artistic-strokes/candidates.md#running-the-comparison-again)
with its own reader revision. The [Cycles receipt](../runtime/adapters/cycles/verification/macos-arm64.json)
now labels the same digest `executable_sha256`. The [viewer baseline](../performance/baselines/runtime/viewer-idle-historical.toml)
retains its original measurements and unverified status.

## Move a checkout or project forward

| Owner | How to upgrade |
| --- | --- |
| Scene and timeline authors | Keep regular `.nothing` files, `composition.timeline`, project-local skills and opaque author labels. Use the [timeline migration rules](../timeline/spec/README.md#timeline-format-version) for pre-signature projects. |
| Studio and mesh-point trials | [Convert the namespace declarations](../runtime/format/migrations/ncf.md#private-scene-extensions) on a copy, then reopen it with the native reader or attachment experiment. |
| Desktop users | [Import the trusted profile](../runtime/hosts/electron/README.md#import-a-profile) before the first launch. The editor reads earlier versioned comment envelopes on replay. Agent session IDs stay with the original adapter. |
| Editor integrations | Rebuild main, preload, renderer and editor kit together. Use the kit's public methods. Internal channel names, selectors, data parts and the macOS harness bundle ID changed. Native sidecar protocol 6 is unchanged. |
| Renderer integrations | Rebuild the native media helpers and their Rust callers together. [Reprovision Cycles](../libs/cycles-rs/README.md#build-and-render) for bridge 3. The public Rust interface is unchanged. |
| Viewer cache | Completed Finals use `~/Library/Caches/Nothing/final` on macOS or `NOTHING_FINAL_STORE`. The viewer rebuilds derived pictures and ignores earlier files even in a shared override directory. The disk version no longer selects the sample pattern. |
| Test and measurement tools | Regenerate the [fixture fonts](../runtime/fixtures/fonts/README.md). Use `NOTHING_MEDIA_SAMPLE` and `NOTHING_ANIMATION_SAMPLE` for optional media tests. Build a new [qualification pair](../runtime/performance/README.md#prepare-the-pair) for new runs. Keep completed studies with their original tools. |
| CI and packaging | Select [runtime CI](../.github/workflows/runtime-ci.yml) and [OpenUSD qualification](../.github/workflows/runtime-usd-reader-macos.yml) by their current filenames. Use the [release guide](../runtime/RELEASING.md) for established npm and PyPI packages. |
| Site builds | Rebuild `www/` from clean inputs. Move stale generated film directories outside the site if the [staging script](../www/scripts/prepare-films.mjs) reports them. The published film guide lives at [nothing.graphics/docs/film](https://nothing.graphics/docs/film). |
