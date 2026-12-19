# libnothing public alpha readiness

**Private dev35** · [Support decisions](../../../sdk/TODO.md#active) · [Release policy](../../RELEASING.md)

**Continue internal use. Hold public distribution.** An author can install
the packages, find the right handle, make a first cut and revise it.
The original review found that the publisher would advance npm’s `latest`
on an alpha. The [channel policy](../../RELEASING.md#channel-selection-and-retries)
now gives the prerelease its own tag. All three native packages still need
verification on the same approved revision.

## Internal alpha contract

**Ratified for the private SDK.** Carry forward the
[14 internal promotions](promotion-review.md#decisions-by-job).
Use the [capability matrix](../../../sdk/parity/capabilities.md) for the
membership of each writer and the [semantic checks](../../../sdk/parity/semantics.md)
for the edits actually verified. The file profile remains NCF 0.9.0 with
the decisions in this checkout.

| Reader or writer | What an internal caller can rely on | Conditions and limits |
| --- | --- | --- |
| Both writers | Build a scene, retain tracks, freeze independent takes, save NCF, repeat and retime actions, place shots, discover controls and direct one use. | Test the expected edit, refusal and retry in each language. A link can pass writing and fail on native open. A checked shot has a known clock and length. |
| Python 3.11+ | Use the wider drawing profile, editable text, contour attachment, camera cuts, exact source requests and project edits. | The structural target includes all ratified Level 1 and six Level 2 brush rules. Keep advanced rigging, brush treatments, masks, typography and film helpers under their individual experimental labels. Of the optional helpers, only `vertex_progress` earned promotion. |
| TypeScript with Node 24+ | Offer the [eight-family subset](../../../sdk/js/README.md#choose-an-operation) as an experimental authoring API. Ship declarations and runnable ESM together. | A received rig can expose controls to TypeScript. Authoring that rig, timeline projects and delivery remain Python tasks. The runtime locator and the editor kit have separate entry points. |
| Matching N4 CLI | Measure with the entry's own fonts, inspect the saved project, verify each delivered entry and validate a bounded saved edit with `nothing.editor`. | Require the matching CLI and assets. Writes require POSIX locking. Reopen stale work. A receipt cannot establish artistic approval, playback through every cut or safe in-place media replacement. |
| Native pictures | Recommend the cases verified with N4 on Apple Silicon macOS and Metal. | Standalone NCF preview comparisons cover selected frames. Keep [reader limits](../../../sdk/parity/capabilities.md#native-limits-and-obligations), including compound stroke alignment and rig-driven gain, explicit. |

Keep the [experimental labels in the installed guide](../../../sdk/python/README.md#pick-a-tool).
Public support still requires approval for the exact packages and hosts.
The [three productions](promotion-review.md#migration-and-verification)
remain dev31 evidence. This review repeated the maintained controls for
their edits. It did not rebuild the full productions.

## What an author received

The [manual](../../../sdk/docs/index.md) has nine runnable guides, eight
Python cookbook chapters and two language references with 13 topic pages.
The four paired guides put Python and TypeScript on the same page. The
remaining five explain their Python dependency. The [contributor workflow](../../../sdk/tools/README.md)
builds the reference from installed packages and runs the files readers download.

| Installed surface | Active paths | Direct help | Owner notes | Linked paths | Reference headings |
| --- | ---: | ---: | ---: | ---: | ---: |
| Python | 743 | 680 | 63 | 743 | 333 |
| TypeScript | 81 | 81 | 0 | 81 | 79 |

Each path identifies an export or a member on a particular receiver.
Inherited definitions share headings. The 63 Python fields and aliases
get their explanation from the declaring class or module. Two retired
Python paths remain in the comparison. Against the pre-documentation
authoring revision `abbb6f16`, 272 Python and 67 TypeScript paths changed
help or notes. The [survey](../../../sdk/tools/README.md#review-api-coverage)
found no added or removed names or changed signatures. The older
`v0.9.9` packages predate the authoring inventory.

In an independent trial with only the installed packages and exported
text, an agent moved the [second hop](../../../sdk/docs/guides/two-hops.md)
from frame 16 to 14. Changing its rate from 3/2 to 6/5 kept the landing
at 24. Both writers agreed and preserved the earlier take. The trial led
to explicit setup instructions for archive recipients and a correction
to the text export. The final [delivery checks](../../../www/README.md#preview-the-sdk-manual)
covered all 33 pages, Markdown, search, links, code blocks, 18 files and
four ZIPs. The subsequent ordinary build excluded the SDK preview and
passed the existing format and N4 site checks.

## Upgrade and rollback

Use the [migration instructions](../../../sdk/README.md#moving-from-the-earlier-packages)
on copies. Retain the old script, project, environment, CLI and lockfile.
The rehearsal checked the archives against [PyPI metadata](https://pypi.org/pypi/libnothing/0.9.9/json)
and [npm metadata](https://registry.npmjs.org/libnothing/0.9.9).

- In Python, the saved rectangle edit changed width 12 to 32. The original
  `from n4 import Project`, the migrated `from nothing.editor import Project`
  and the restored 0.9.9 environment produced identical bytes.
- In TypeScript, move `resolveRuntime` and the type `NativeRuntime` from
  `libnothing` to `libnothing/runtime`. The old, migrated and restored
  imports passed strict checking and the expected missing-runtime test
  with optional native packages omitted.

Rollback restores the previous environment and original project together.
Older readers may reject features authored later.

## Local verification

**Private dev35.** The [checkout checks](../../../sdk/README.md#verify-a-checkout)
passed from tracked sources using cached dependencies, Python 3.12 and Node 24.
On Apple Silicon with Metal, both writers passed the
[Station and Lucky Cats edits](../../../sdk/parity/README.md), all nine guides passed picture checks,
and the [contour comparisons](../../../sdk/python/harness/test_contour_edits.py)
preserved the reader differences. The movie probe reproduced the
[uncached seek failure](https://github.com/gridaco/nothing/issues/205).
The stronger [export checks](../../tools/release/verify-movie.mjs) passed
against the earlier macOS candidate. A replay of those archives cannot
qualify a new build.

### Original dev34 review on 19 December 2026

Apple M4 Pro, macOS 26.6, release N4 with `device-probe,native-decode`
and Metal, debug NCF preview, CPython 3.11.14 and 3.12.12, uv 0.9.26,
Node 24.14.0 and TypeScript 7.0.2. These hashes identify the local
rehearsal. A public candidate must have its own provenance and hashes.

| Artifact | Built | SHA-256 |
| --- | --- | --- |
| `libnothing-0.9.10.dev34-py3-none-any.whl` | 2026-12-19T00:18:41+09:00 | `122ef6c6d248db58915f9765add517551ccc6986cb8985b1127f36db0be7fb4e` |
| `libnothing-0.9.10.dev34.tar.gz` | 2026-12-19T00:18:41+09:00 | `5e398c221c9bbf39dff87180c5256a8a98e2beed78973f9b4f1f9ca2e0a3846d` |
| `libnothing-0.9.10-dev.34.tgz` from the N4 packager | 2026-12-19T00:13:57+09:00 | `cbeca3b26e3d29efff9b5c79dc6c8e420721ca4aa69bac158df97eb370bc5636` |
| `n4` | 2026-12-19T00:06:31+09:00 | `8a2f697aa735afeef0aceb6ae3ceeff5095412135c4c464d07a4177290f1f404` |

- Both fresh Python environments passed 302 package tests, the installed
  metadata, starter and guide checks, 40 portable example tests, 39 portable
  harness tests, 48 shared tests, four paired comparisons and strict type
  checks. The JS consumer passed 28 tests and strict callers. The bundled
  archive installed offline with an empty cache. Its parser dependencies
  include the [upstream saxes notice](../../tools/release/saxes-6.0.0.LICENSE).
- The [matrix](../../../sdk/parity/README.md#check-the-capability-matrix)
  accounted for 747 Level 1 and 26 Level 2 Python observations and 104
  Level 1 TypeScript observations in files accepted by N4. Keep 44 trial
  exclusions. These counts measure syntax, independently of render results.
- With the 3.12 wheel, 48 shared tests, 73 Python parity tests and 45 native
  example tests passed. The [development harness](../../../sdk/python/harness/README.md)
  passed 81 checks with motion, pictures and preview, plus two Rust history
  tests. All nine guide edits passed native opening and frame comparisons.
- The private archives passed metadata and payload checks. A separate
  staged Python rehearsal verified the alpha version mapping, classifier
  removal and installed guide. No tag or upload was involved.

## Prerelease rehearsal

A later [candidate build](../../RELEASING.md#build-a-candidate) started
at `2026-12-19T01:30:04+09:00` from a clean checkout. Python
`0.9.10a1` passed 302 installed tests on each of CPython 3.11 and 3.12.
The npm `0.9.10-alpha.1` archives installed offline with the real macOS
arm64 payload. The installed packages passed the nine manual edits.
On an Apple M4 Pro with macOS 26.6 and Metal, the CLI, worker, playback,
replacement, cancellation and export checks passed. Electron logged
seven rejected calls after disposal during shutdown. No assertion failed.

Linux x64 glibc and Windows x64 used placeholders to check package
selection. The stable package in the local registry was simulated.
No hosted job ran. The three real native builds still need a common
revision and a joint archive check.

## Release gates

1. **Protect stable installs.** The five packages use `alpha` for a
   numbered alpha. Private dev35 changes the npm staging metadata and
   preserves the dev34 evidence above. Confirm that unqualified installs
   still resolve stable, opt-in installs select matching packages and
   retries use the original bytes. The [local checks](../../RELEASING.md#channel-selection-and-retries)
   cover the policy. Registry smoke checks follow authorized publication.
2. **Qualify one revision.** Subject to a fresh tag, ancestry and registry
   check, propose `v0.9.10-alpha.1` and Python `0.9.10a1`. Run the
   [build-only workflow](../../../.github/workflows/release.yml) on the
   reviewed revision. Verify the actual macOS arm64, Linux x64 GNU and
   Windows x64 payloads, CLI, worker, playback, export, redistribution
   obligations and archive integrity. A [verification-only run](../../RELEASING.md#build-a-candidate)
   compares receipts. Joint archive verification needs the actual tarballs.
   Rehearse recovery from a partial upload with the original bytes.
3. **Approve distribution.** Review the support statement, import changes
   and versioned install instructions together. Enable the public manual
   deliberately. Require [release authorization](../../RELEASING.md#publish-with-github-actions)
   and the configured registry protections. On a partial upload, keep the
   verified archives, compare remote hashes and stop on mismatch.

The [personal trial and artist session](../../../sdk/TODO.md#active) remain optional.
