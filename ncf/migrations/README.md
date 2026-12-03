# NCF source migrations

The date identifies the contract change. Run a migration on source from before
that date. The current readers use the current spelling.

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
The default registration reproduces the previous contour.

An existing unqualified registration or offset spelling on one of these
elements could belong to the host. The script reports a collision before it
writes the batch. Review the attribute's ownership and move metadata into a
host namespace before retrying. Inspect the resulting diff and resample any
animated artwork that changed. [Boxed geometry](../spec/boxed-geometry.md)
