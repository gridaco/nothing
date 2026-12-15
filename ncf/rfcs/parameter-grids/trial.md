# Implementation prompt for RFC #198

**Historical brief · completed 14 December 2026.** The instructions below
describe the [completed experiment](study.md). For future work, follow the
[decision and conditions for resuming](README.md#when-to-resume).

Study [multidimensional parameter interpolation](README.md) in NCF.
Decide whether a two-axis drawing grid belongs in the format, in an
authoring SDK, or in the existing documentation as a recipe. Start with
[issue #198](https://github.com/gridaco/nothing/issues/198), the
[format doctrine](../../DOCTRINE.md), [shape keys](../../spec/shape-keys.md),
[correctives](../../spec/correctives.md) and the [rig studies](../rig-primitives/studies.md).
Follow the repository and project instructions. Preserve concurrent edits.

## Build three comparable versions

Use the same drawings, controls and timings for all three. Start with the
moving dot in the RFC and reproduce the four rows of expected positions.
Then use a 3 × 3 turn and pitch grid on the [painted head](../rig-primitives/README.md).
Include separate face, ear, fringe and back hair owners. Keep blink and
jaw independent. Repeat the important edits on a map with two folds.

1. Write ordinary NCF with one drive per axis stop and one shared product
   per drawing. Include a version with a common input remap for each axis.
   Give the neutral drawing an explicit target. Reuse the existing portrait
   study under `ncf/rfcs/rig-primitives/portrait/` when available.
2. Build a small authoring tool that generates and reopens that NCF.
   Demonstrate which edits survive when the receiving tool has only the
   scene and media. Report any reliance on generated IDs, metadata or a
   separate project file. Include unrelated products as a negative control.
3. Prototype the RFC's direct table in the study directory. Evaluate
   bilinear interpolation independently and export ordinary NCF for both
   readers. Keep experimental syntax out of production parsers and examples.

## Make the same edits in each

- Move the upper-right cheek point by (+8, −8). Check the eight untouched
  drawings, the (+2, −2) midpoint change and the same change during a blink.
  Then edit the neutral drawing alone.
- Insert a turn stop at 0.25. Initialize the new column by interpolation
  so the sampled image stays unchanged. Adjust just the upper far ear.
  Hand-edit one target in the exported scene, reopen it in a fresh process,
  then move the inserted stop to one third. Show the source patches and
  verify the hand edit survives. Check a no-op save for byte preservation.
- Exercise nonuniform intervals, exact stops, both sides of a boundary,
  clamped inputs, host overrides and backward seeks. Compare coordinates
  with an independent oracle and compare each reader's renders against its
  own baseline. Report tolerances, sampling addresses and worst errors.
- Try missing and duplicate entries, mismatched point counts, unknown
  names, illegal driven targets, timeline crossings and cycles. Check older
  files with unqualified host labels. Record the source location and reason
  for each refusal. Demonstrate how a current reader handles trial syntax.

## Return a decision

Keep reproducible scripts and the decision record in the RFC area. Put
generated renders under the project's ignored target directory. Provide
commands, sample scenes, focused diffs, a visual comparison and a table
of results. Count shared declarations separately from targets per owner.
Measure source size, edits, diagnostics and recovery after handoff.
Distinguish a changed drawing from extra wiring. Report reader versions,
checks run and gaps in the evidence.

Recommend the simplest approach that preserves the second edit. If you
recommend syntax, give a failing case for the strongest SDK approach and
explain compatibility and migration. Keep skull projection and automatic
rig construction in authoring tools. Leave the specification, vocabulary,
shared examples and release state unchanged pending a separate decision.
Keep private artwork local. Do not publish, push or merge.
