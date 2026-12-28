# Character rig and motion · Ratification review

**Ratified for Level 1 on 14 December 2026.** The format owner replied
**GO** to the complete recommendation for [candidate `6dcf5ef771a3`](#approved-manifest)
on base `8bfb682c`. The decision adopts 1B, 2, 3 and 4 below.
[Character performances](../../../spec/performances.md) is the twelfth
chapter of [character and rig motion](../../../spec/README.md#character-and-rig-motion).
[Issue 195](https://github.com/gridaco/nothing/issues/195) · [PR 197](https://github.com/gridaco/nothing/pull/197)

## Approved scope

The 908-frame reel at 24 fps showed the following comparisons. The
[offline review](#reproduce) also contains negative controls and a second
interruption time. The [record of alternatives](../performance.md) explains
the scope of each rule.

| Reel | Decision | Observation | Limit |
| --- | --- | --- | --- |
| 0–10.5 s | **1B · Reusable actions with optional fades.** A cut remains the default. | The hand taps a button and rejoins the wave already in progress. The fist switches at the same instant in A and B. | A means cuts only. B adds explicit time on entry and release. Neither version infers transitions or mixes entire rigs. |
| 10.5–19.3 s | **2 · Saved performances on each placement.** | Both hairstyles change at once. Only one performer winks. Two Wrens can blink together and wave apart. | Parameter takes work independently. Delaying a named gesture requires 1. |
| 19.3–26.2 s | **3 · Selective following.** | The cup stays upright. The left shadow tracks the edited foot. | The artist authors the landing. The mismatched example on the right jumps by 64 units. |
| 26.2–34 s | **4 · One-bone aim.** | The arrow keeps pointing at the ball after reflection. A target on the pivot restores the drawn orientation. | Only one-way helpers are eligible. Feedback is an error. |
| 34–37.8 s | **All four together.** | Two copies tap six frames apart. Button pointers track the wrists and the shadows share one march. | This is an integration check, with no additional rule to approve. |

The decision covers file semantics. Four frames is the chosen duration
for Wren, with zero as the file default. It excludes inferred transitions,
additive stacks, reusable takes across unrelated rigs, switching parents,
live capture and editor tools. The [portrait and expression recipes](../portrait/README.md)
use existing rules. The owner did not authorize a release tag or deployment
with this decision. See [release status](../../../RELEASING.md).

## Why these rules

- [Moho's referenced gesture](https://www.lostmarble.com/moho/manual/tut05/06/index.html)
  and [Spine's animation tracks](https://esotericsoftware.com/spine-applying-animations)
  support the edit of a reusable wave over locomotion. The [Wren study](../acting/README.md)
  reduced a second timing edit from 63 keys on ten tracks to one play.
  The 6° to 9° wrist edit reached both waves. In the [interruption study](../acting/interruption.md),
  explicit four-frame transitions reduced the peak knuckle step from
  183.52 to 67.29 units and from 176.18 to 55.27 six frames later.
  At both timings the hand still touched the 37-unit button. The control
  can bake the reach into ordinary keys, but moving it requires resampling
  the underlying wave. Four frames is an example chosen for this shot.
- [Character Animator's instance controls](https://helpx.adobe.com/adobe-character-animator/desktop/recording-and-playback/refining-a-recorded-performance.html)
  support directing an individual puppet. [Arcade and the paired pendulums](../performers/README.md)
  distinguish a shared drawing from per-copy history. A changed source
  in-point would also delay Wren's feet. An exported SVG keeps a single
  pose and loses the control tracks, action timing and binding history.
- [Selective transform constraints](https://esotericsoftware.com/spine-transform-constraints)
  and [one-bone IK](https://esotericsoftware.com/spine-ik-constraints)
  support the two [helper edits](../acting/constraints_review.md).
  The visible shadow follows the shoe. A separate numerical probe reads
  a solved ankle under a rotated parent at half influence. Parenting a
  shadow to a shoe would also copy the vertical lift and rotation.
  The [small case](../../../conformance/performances/03-helpers.expect)
  checks the world axes and reflected local forward direction separately.

An independent agent received only a brief guide and three new edits.
Moving the reach by a quarter second, swapping the two Arcade takes,
and changing the shadow to y-only with half aim took five attribute
changes altogether. All three files matched the expected bytes.
The guide needed to say that axes are in timeline space and half aim
scales the correction before the parent transform. This tests whether
another author can repeat the edit. The owner chose the version with explicit fades.

## Verification of the review candidate

| Reader or test | Result |
| --- | --- |
| Standalone preview | 101 existing scenes with 1,780 expectations and [four performance cases](../../../conformance/README.md#performances) with 103 more passed. |
| Nothing headless CPU, GPU artwork on Metal, CPU artwork on Metal | Each passed all 105 scenes and 1,883 expectations. |
| Interruption against independently keyed controls | 60 preview PNG pairs plus eight fresh subframe seeks matched. Nothing matched 160 transform probes. All 512 native RGBA frame pairs matched before compression, including both starts. Each A/B pair differed only at local frames 0–3 and 9–11. |
| Helper controls | 204 Wren poses, 96 double-pointer frames and two reverse seeks passed. The missed landing differed only at 241–248, the stale shadow at 22–41. The fixed arrow differed on all 45 frames. |
| Regression and delivery | 230 NCF workspace tests, 76 Nothing format tests, 13 selected engine tests and 10 native snapshot tests passed. Both readers painted all 27 scenes after fresh extraction. A second native render matched all 2,007 source frames from the first assembly. |

The readers share motion math. Independent evidence includes hand-derived
[bar positions](../../../conformance/performances/04-interruption.expect),
an authored arm pose sheet, independent spline sampling, a two-link
triangle solution, pointer direction and contact probes. Pixel equality
is checked within a painter. The preview and Nothing use different edge coverage.

The [reader tests](../../../shared/motion/tests/performance.rs) cover
overlaps, equal starts, fractional contributions, camera and sound
exclusion, a sprung target, XML formatting and an inline IK whose
clock could otherwise escape its sequence. [Nothing's project tests](../../../../runtime/engine/tests/rig_drafts.rs)
exercise prior snapshots, undo, duration and the real final frame of
a 15-frame project. The review scenes are silent.

Both archived readers at `8bfb682c` refused the unsupported declarations
at their own source locations. Actions failed at line 2, column 3 of
01, performance at line 4, column 5 of 02, following at line 25, column 7 of 03, and aim at
line 42, column 7 after removing only the follow tag and retaining the line breaks.
The [migration guide](../performers/README.md#migrate-the-earlier-trial)
covers the earlier namespaced spelling that could silently lose acting.
Only migrate an explicitly identified trial file.

The [preview crop regression](../acting/constraints_review.md) reduced
to two rectangles. Removing redundant isolation restored the shoe at
1.36×. All 27 backdrop and blending controls stayed identical.
Very large nested translucent layers may still clip. For the
[Wren in-point comparison](../performers/README.md#wren-in-point-control),
all four standalone SVGs occur verbatim in the corresponding placed SVG.
Up to 344 of 777,600 pixels per half differ at edges, with a largest
8-bit channel change of 10. No displaced pose or lost drawing appeared.

### Native playback

[Repeated the original measurement](../performance.md#native-playback-sample)
at 1440 × 1080 and 24 fps on an Apple M2 Pro with release GPU Skia on
Metal. Three fresh processes per scene and request sequence alternated
solo and duet. Readback is included. Encoding and presentation are excluded.
Memory sampling used separate runs.

| Measured | Solo | Duet |
| --- | ---: | ---: |
| Open through frame 218, median | 223.8 ms | 373.5 ms |
| Warm contiguous paints, median / nearest-rank p95 | 21.0 / 26.4 ms | 38.3 / 45.8 ms |
| Over 41.67 ms | 0 of 48 | 6 of 48 |
| First four fresh seeks after 218, median of 12 | 21.7 ms | 42.0 ms |
| Peak sampled Metal allocation | 391 MiB | 528 MiB |

**Hold any guarantee of real-time duet playback.** The reel presents
offline frames. The repeat measurement still exceeds the budget in
the upper tail. This limits a playback promise independently of the
file semantics.

## Level 1 checks after approval

The four cases moved into the [Level 1 performance suite](../../../conformance/README.md#performances).
The nine input and expectation files, 27 editable scenes and 30 bundled
images have the same hashes as the [approved inputs](#approved-manifest).
Only the bundle's readme changed to describe Level 1. Both readers painted
all 27 extracted scenes. A fresh native render reproduced all 2,007
uncompressed review frames byte for byte.

- The preview and Nothing headless CPU, CPU artwork on Metal and GPU artwork
  on Metal each passed 1,883 expectations in 105 cases.
- The promoted build passed 231 NCF tests, 77 Nothing format tests, 14 selected
  engine tests and 10 native snapshot tests. The additional checks cover
  older documents whose host metadata now shares a performance spelling.
- Five new reference articles share three [editable examples](../../../examples/performances/).
  The nine new frames passed independent pixel checks. The earlier
  pass-through crop correction changed 7–11 pixels per frame by one
  channel level in the four [Turn and blink](../../../docs/reference/morph.md)
  images. Those images were refreshed. No reviewed motion changed.
- The local production build served all 110 format pages and 14 example
  galleries. HTML, Markdown, text exports, exact-name search, downloaded
  scenes and referenced asset hashes passed the website check.

## Reproduce

Prepare the [shared fixtures](../../../../AGENTS.md#shared-resources).
Use [the preview build](../../../tools/ncf-preview/README.md#first-build)
and [native prerequisites](../../../../runtime/docs/tests.md#character-and-rig-motion).
The review used Rust 1.92, Python 3.13, Node 25.9, FFmpeg 9.1 with
libx264, resvg CLI 0.44 and Arial on macOS. Run from the repository root.

```sh
(cd ncf && cargo build --release --locked -p ncf-preview)
(cd runtime && cargo build --release --locked -p nothing-engine --no-default-features --example rig_cases --example rig_frame)
cd ncf
out=target/ratification-replay
study=rfcs/rig-primitives
python3 -B "$study/acting/trial.py" "$out/acting"
python3 -B "$study/acting/interruption.py" "$out/actions" --nothing ../runtime/target/release/examples/rig_cases --preview target/release/ncf-preview
python3 -B "$study/performers/trial.py" --review --out "$out/performers" --native ../runtime/target/release/examples/rig_cases
python3 -B "$study/acting/constraints_review.py" --out "$out/helpers" --check
python3 -B "$study/review/ensemble.py" "$out"
(cd ../runtime && bash "../ncf/$study/review/native.sh" "../ncf/$out")
node "$study/review/reel.mjs" "$out"
python3 -B "$study/review/bundle.py" "$out"
python3 -B "$study/review/page.py" "$out"
```

Open `review.html` under the output directory. [The packager](bundle.py)
verifies the extracted sources. [The page builder](page.py) writes
`manifest.json` with the base commit, fixture revision, changed reader
and conformance source hashes, each bundled file hash and final media hashes.
The short candidate ID identifies source and scene contents on that base.

## Approved manifest

The candidate ID includes the original source paths. Retrieve the exact
manifest from the [pinned checkout](../../../../archive/cutover.md) before
checking the scene, fixture or output hashes. From the repository root run

```sh
python3 - <<'PYTHON'
import hashlib, json, subprocess
before = "81334ab59baf9a8e88e0573a88c667585d92afee"
data = subprocess.check_output(["git", "show", before + ":ncf/rfcs/rig-primitives/review/approved.json"])
assert hashlib.sha256(data).hexdigest() == "caf847113e3dfbcef786e17c9be6ddebe9f19e5425d14866438a620acc75c6e9"
manifest = json.loads(data)
candidate = manifest.pop("candidate")
manifest.pop("outputs")
assert hashlib.sha256(json.dumps(manifest, sort_keys=True).encode()).hexdigest() == candidate
print(candidate)
PYTHON
```

The original experiment was reviewed on a working tree.
To check out the original base after the
branch timestamp adjustment, use `b84d24a3`. It has the same Git tree
(`3ab77fba762aef1f32150b10ce1924a3a11f0807`) as `8bfb682c`.
The four cases and referenced source moved
byte for byte into [performances](../../../conformance/performances/).
A rerun on a different base or after promotion receives its own ID.
