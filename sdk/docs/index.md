---
title: libnothing
description: Create animated scenes in Python or TypeScript, revise a take and save editable .nothing files.
---

Install the package for your language.

```sh
python -m pip install libnothing
```

```sh
npm install libnothing
```

Authoring needs no separate engine. To check or render a saved scene,
[build the Nothing CLI](https://nothing.graphics/docs/quickstart).

## Start with a shot

Run [Shorten a light’s move](guides/first-cut.md) first. You will end up
with two editable takes and an exact position to check halfway through.

[Browse the guides](guides/)

## Choose a package

- **Python 3.11+** — import `nothing`. Use Python for the wider set of
  drawing tools, rigs and project workflows.
- **TypeScript** — import `libnothing`. Node 24+ runs the `.ts` examples
  directly. Use it for shapes, text, tracks, actions and checked shot
  placements. The same package also works in JavaScript.

The shared examples use the same expected edit in both languages.
The Python cookbook includes the longer experiments from the installed
guide. Follow the setup in each chapter for fonts and native requirements.

## Keep editing after capture

A `Scene` is the editable drawing. Keep the handles returned while you
build it. Call `freeze()` to take a snapshot, then edit through those
same handles. Calling `ncf()` on a snapshot gives you bytes to save.

The [scene format](../../ncf/spec/README.md) defines what the file means.
Use [the Nothing CLI](../../runtime/README.md) to check and render a saved scene.

## Open a saved project

Use `from nothing.editor import Project` with the Nothing CLI.
Set `NOTHING_BIN` or pass `executable=` to `Project.open` to select a
specific build. Saved edits require POSIX file locking. In TypeScript,
import `resolveRuntime` and `type NativeRuntime` from `libnothing/runtime`.
