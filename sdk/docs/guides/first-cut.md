---
title: Shorten a light’s move
description: Revise the last key of a moving light while keeping the original take and the duration intact.
calls: Scene.group, Group.x, Channel.linear, Track.set_key, Track.setKey, Scene.freeze, Drawing.ncf
---

The light travels too far. Shorten its path by 40 units and keep the
move at half a second. Save both takes for review.

## Set up a folder

Choose one setup. Both programs write `first.nothing` and `revised.nothing`
in the working folder, replacing files with those names.

**With an installed package**, save the Python block as `main.py` inside
an empty folder and run `python main.py` with the environment that has
`libnothing`. For TypeScript, save `main.ts` in your Node 24+ project,
set `"type": "module"` in that project's `package.json` and run
`node main.ts`. A supplied wheel or npm archive can be installed with
`python -m pip install ./package.whl` or `npm install ./package.tgz`.
Substitute the actual archive filename.

**From a source checkout**, start at the repository root.

- **Python 3.11+** — in a fresh virtual environment run
  `python -m pip install ./sdk/python`. In an empty folder save the script
  as `main.py` and run `python main.py`.
- **TypeScript** — with Node 24+, run `cd sdk/js`, then `npm ci` and `npm run build`.
  Create an empty folder inside `sdk/js` so Node can resolve the local
  package by name. Save the script there as `main.ts` and run `node main.ts`
  from that folder.

## Make two takes

Keep the track returned by `linear`. The first `freeze()` captures the long
move. Edit the existing key on `travel`, then capture again. Both files
are written after the edit so the first one tests what the snapshot kept.

[Run the moving light](../examples/first-cut/)

## Check the cut

Both versions start at the same spot. Halfway through, the revised light
should be 20 units behind. At frame 12 the track’s `fill` holds the last
position. Calling `scene.freeze()` captures the whole scene for later use.

If you have a matching Nothing CLI, check both files in the output folder.

```sh
nothing check first.nothing
nothing check revised.nothing
```

## Try another revision

Aim the light at x = 112 instead. Change just the value on the line that
edits `travel`. At frame 6 the new center should be x = 68.

A key edit needs an existing address. If you try frame 11, the track
rejects the edit and keeps its last good values. Retry on the same handle
at frame 12. Use `set_key` in Python and `setKey` in TypeScript.
