# NCF source migrations

The date and, for same-day changes, the time identify the contract change.
Apply the entries in order to source authored under the corresponding earlier
contract. Contemporary scenes can intentionally rely on today's defaults.

## 2026-12-03 · Boxed geometry

From the repository root, pass the scene files to migrate. The first command
lists the files that would change. Add `--write` to apply those changes.
Each file must have an unqualified NCF `<scene>` root.

```sh
python3 ncf/migrations/2026-12-03-boxed-geometry.py path/to/scene.nothing
python3 ncf/migrations/2026-12-03-boxed-geometry.py --write path/to/scene.nothing
```

The rewrite maps rectangle `x/y` and circle or ellipse `cx/cy` to
`offset-x/y`. It also renames each directly owned animation target and
keeps the base, key values, timing units, easing and surrounding source bytes.
At this stage, rectangle offsets locate the top-left point. Continue with the
centered rectangle migration below to preserve that placement.

An existing unqualified registration or offset spelling on one of these
elements could belong to the host. The script reports a collision before it
writes the batch. Review the attribute's ownership and move metadata into a
host namespace before retrying. Inspect the resulting diff and resample any
animated artwork that changed. [Boxed geometry](../spec/boxed-geometry.md)

## 2026-12-03 14:30 UTC · Centered rectangles

Run this migration on scenes whose rectangles used the earlier top-left
default. Preview the affected paths, then pass `--write` to update the files.

```sh
python3 ncf/migrations/2026-12-03T1430Z-centered-rectangles.py path/to/scene.nothing
python3 ncf/migrations/2026-12-03T1430Z-centered-rectangles.py --write path/to/scene.nothing
```

Each previously omitted rectangle registration axis becomes an explicit zero.
For example, `<rect width="80" height="32" anchor-v=".5"/>` gains
`anchor-u="0"`. Dimensions and offsets still sample the same contour, including
between keys. A track on an axis with no written base gains the old base value
for Base and for any release. The rewrite inserts attributes into the original
bytes and retains numeric spellings, time units, host attributes and surrounding
XML. Re-running it on the same files writes nothing. [Current registration contract](../spec/boxed-geometry.md)

## 2026-12-14 · Saved performances

The addition of [character performances](../spec/performances.md) needs
no rewrite of existing Level 1 scenes. Only the pre-ratification experiment
used a namespaced `perform:inputs` attribute to direct a placement.
That attribute remains opaque host metadata. For scenes known to come
from the experiment, follow the [opt-in conversion and verification](../rfcs/rig-primitives/performers/README.md#migrate-the-earlier-trial).
