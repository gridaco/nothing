---
title: Direct one of two birds
description: Discover a drawing’s controls, then delay a hop and add a blink on just one copy.
calls: nothing.edit.controls, libnothing.controls, Scene.sequence, LinkedSequence.delay, Sequence.delay, LinkedSequence.parameter, Sequence.parameter
---

An animator sent a bird with two hops. Put two copies side by side.
Let the right bird follow the left by six frames and blink at the top
of its first hop. Keep the original artwork untouched.

## Inspect the drawing

[Set up a folder](first-cut.md#set-up-a-folder). Download `bird-hop.nothing`
beside the program, then run `python main.py` or `node main.ts`. Each
program writes `first.nothing` and `revised.nothing` in the current
folder, replacing existing files. Keep the source beside both cuts.

Call `controls` on the source itself. It lists the local action `hop` and
the bounded eye control `blink`. The base weight opens the eye and the
maximum closes it. A parent drawing with two links will only list the
parent's own controls.

## Direct the right bird

Each `sequence` returns a separate handle. A delay shifts **both** plays
of the action on the right. The blink still follows source time, so key
it closed at frame 14, six frames after the original peak at frame 8.
The table shows the revised birds' rise in pixels from their resting poses.

[Direct the second bird](../examples/bird-pair/)

At frame 34 the right bird peaks again with its eye open. In the original
cut both birds rise together and neither blinks. To restore that timing,
set the delay to zero. To release the eye separately, pass `None` in
Python or `null` in TypeScript as the second argument to `parameter`.

If a replacement drawing lacks a control, inspect its names before
revising the cut. These links keep the source external. Run
`nothing check revised.nothing` with the matching Nothing CLI to resolve both links
and verify their assignments.
