# Rig editing experiment

**Private checkout trial · 15 December 2026.** Read the
[Ring 1 findings](../../../../runtime/wg/sdk-harness/rig-trial.md) for the decisions
under review. This folder lives outside `src/nothing`. None of these names
are available through `import nothing`.

Can a tool open a scene made elsewhere, show one coordinated proposal
and let the caller decide whether to publish it? The three cases use
copies of the repository examples. Their only common output is the
proposed replacement for a **single** document at a known revision.

The [received artwork review](../../../../runtime/wg/sdk-harness/received-artwork.md#repair-after-another-edit)
adds [two recovery cases](test_repair.py) to the [development harness](../../harness/README.md).
The wheel comparison uses the hand-authored ticket. [The checkout test](test_mesh.py)
also exercises the actual generated correction and registration.

## Reproduce

Use Python 3.11+ and the [Nothing build setup](../../../../runtime/README.md#run-the-first-film)
on Apple Silicon macOS. From `runtime/`, choose a fresh output directory.

```sh
cargo build --locked --release --bin nothing --example rig_frame --no-default-features --features skia-gpu
export NOTHING_BIN="$PWD/target/release/nothing"
export PYTHONPATH="$PWD/../sdk/python/src:$PWD/../sdk/python"
trial=../sdk/python/experiments/rig
python3 -B -m unittest discover -s "$trial" -v
python3 -B "$trial/replay.py" target/rig-source
```

The source run uses the standard library, the existing checkout of
[Python authoring](../../README.md) and native validation. For
pictures, use Pillow 10.4+ and the
[standalone preview build](../../../../ncf/tools/ncf-preview/README.md#first-build).
Nothing picture requests require a visible Metal device.

```sh
(cd ../ncf && cargo build --locked --release -p ncf-preview)
export NCF_PREVIEW_BIN="$PWD/../ncf/target/release/ncf-preview"
python3 -B "$trial/replay.py" target/rig-evidence --pictures nothing preview
```

Use `--study wren`, `--study grid` or `--study mesh` for one case. A single
reader also works. Run with assertions enabled. Each study refuses to
overwrite its output directory. The trial reads checked-in examples and
writes only to the output directory and temporary copies. Inspect the
following outputs.

- `wren/rename.diff` shows every edited value. The disabled version
  removes the knee drive's contribution at frame 18.
- `grid/{arcade,map}/` contains the base, received, inserted, corrected
  and moved scenes, along with both edit diffs. The pictures use the
  same input values across each pair, except for the deliberate map
  check at the new stop.
- `mesh/contact.json` records contact at each sampled frame and control
  combination. With both painters, `mesh/contact.png`, `mesh/preview.png`
  and `mesh/pictures.json` compare the original and repaired drawings
  against their respective hand-authored references.
- Each study writes `report.json` after its checks pass. PNGs, Nothing receipts
  and grid renderer logs stay beside the comparisons.

## The code under test

These are actual calls inside the experiment. Use a disposable copy of
[Wren](../../../../runtime/examples/wren/README.md) as `project`. Add this directory to
the Python import path when trying the snippets.

```python
from revision import Revision
from wren import rename

before = Revision.read(project, "wren.nothing")
edit = rename(before.data, "knee-L-depth", "knee-L-profile")
print(edit.uses)                    # lines in this revision only
proposal = before.propose(edit.data)
print(proposal.diff())
proposal.check()                    # validate inside the owning timeline
# Only after review, call proposal.save() to replace this copy.
```

For a copy of `grid/arcade/received.nothing` beside its `art/` directory,
the caller supplies the axes and an independent selection of expected parts.

```python
from grid import Grid
from grid_case import portrait

before = Revision.read(scene_path)
grid = Grid(before.data, ("turn", "pitch"), portrait)
proposal = before.propose(grid.insert(.25))
proposal.check()
```

After saving and making the second artist's correction, open the actual
file again. To move the inserted column in the portrait, use the same
`portrait` selection. On the folding map, substitute
`("fold-x", "fold-y")` and `grid_case.paper`.

```python
before = Revision.read(scene_path)
grid = Grid(before.data, ("turn", "pitch"), portrait)
proposal = before.propose(grid.move(.25, 1/3))
proposal.check()
```

If an expected part has no targets, confirm whether it was meant to
stay static or recover the drawing from an earlier revision. The absence
alone cannot establish intent.

For a copy of `mesh/map/stale.nothing` beside both SVG textures, the
document already carries the two selected points and a record of the
previous generated output.

```python
from mesh_case import preview

proposal = preview(Revision.read(map_path))
print(proposal.diff())
proposal.check()
```

If the registration has changed, compare the generated group with the
last accepted copy. A checksum flags a mismatch. It cannot recover a
previous coordinate or distinguish a deliberate artist offset from a
mistake. Resolve that with the artist before attempting another rebind.

[Revision](revision.py) deliberately gives the host the last word. It
uses the existing `Project` and `Scene` validation and save operations.
[Markup](markup.py) holds a short-lived index for queries and byte edits
in [Wren](wren.py) and the [grid](grid.py). The [mesh bridge](mesh_case.py)
instead takes a complete preview from the private
[attachment experiment](../attachment/README.md).
It never calls that preview's save method. Reusing that experiment makes
this an integration test of publication, with an
[independent geometry check](../attachment/contact.py).

## Limits

The caller is trusted to derive replacements from the indicated bytes.
A proposal offers no proof that the caller chose the right part. This
trial has no cross-file transaction, watch service, undo history or
project-wide snapshot. The writer checks the scene bytes and uses a
cooperating lock, project validation and atomic file replacement. An
uncoordinated writer can still race the last check. The host chooses
what to do when other inputs or a live editor's draft have changed.

The private XML helper expects already validated Level 1 examples and
only implements the literal edits exercised here. Comment association
is a convention. Insertions keep a leading comment block beside the
following drawing. Moving a stop requires literal numbers in the remap.
A new selection is needed after each change. The mesh bridge depends on
checkout-only code. This is no evidence of a supported installed workflow.
