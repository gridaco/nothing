"""Test the same publication boundary with the frozen two-point experiment."""

from pathlib import Path
import re
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory

from experiments.attachment import contact, map_case, triangle
from experiments.attachment._attachment import AttachmentError, bind, rebind
from revision import Revision


def preview(before, registration=None):
    # Explicit research dependency. The old experiment still owns pin geometry,
    # generated-output checksums and domain diagnostics. Never call Preview.save.
    scene = before.reopen()
    if registration:
        draft = bind(scene, registration.HOST, registration.FOLLOWER, content=registration.CONTENT)
    else:
        draft = rebind(scene)
    assert draft.path == before.path and draft.original.encode() == before.data
    return before.propose(draft.source.encode())


def repair(path):
    proposal = preview(Revision.read(path))
    proposal.check()
    assert proposal.before.data == path.read_bytes()
    changed = proposal.save()
    assert changed == bool(proposal.diff())
    sys.stdout.buffer.write(proposal.diff().encode())


def refuse(path):
    before = Revision.read(path)  # still a valid, playable scene
    try:
        preview(before)
    except AttachmentError as error:
        assert path.read_bytes() == before.data
        return str(error)
    raise AssertionError(f"Unexpectedly adopted edited output in {path}")


def handoff(folder, case, replacements):
    case.write(folder)
    registered = folder / "registered.nothing"
    shutil.copyfile(folder / "start.nothing", registered)
    plan = preview(Revision.read(registered), case)
    plan.check()
    (folder / "register.diff").write_text(plan.diff())
    changed = plan.save()
    assert changed and registered.read_bytes() == plan.data
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "received.nothing"
        for asset in folder.iterdir():
            if asset.suffix in (".svg", ".png"):
                shutil.copyfile(asset, path.parent / asset.name)
        path.write_bytes(plan.data)
        def fresh():
            return subprocess.check_output([sys.executable, "-B", __file__, path])

        diff = fresh()
        assert not diff
        note = "<!-- Keep this crease and both artists' edits. -->\n"
        path.write_text(note + case.edit(plan.data.decode()))
        shutil.copyfile(path, folder / "stale.nothing")
        for stage in ("rebound", "second"):
            if stage == "second":
                old, new = replacements
                source = path.read_bytes()
                assert source.count(old) == 1
                path.write_bytes(source.replace(old, new))
            diff = fresh()
            (folder / f"{stage}.diff").write_bytes(diff)
            inode = path.stat().st_ino
            repeat = fresh()
            assert diff and not repeat and path.stat().st_ino == inode
            assert path.read_bytes().startswith(note.encode())
            shutil.copyfile(path, folder / f"{stage}.nothing")

    repaired = (folder / "rebound.nothing").read_bytes()
    stripped = folder / "stripped.nothing"
    stripped.write_bytes(re.sub(rb'\s+(?:xmlns:pin|pin:[\w-]+)="[^"]*"', b"", repaired))
    assert "0 bindings" in refuse(stripped)


def counterexample(folder):
    # Deliberately bypass the conservative rename policy on a disposable copy.
    # This is a bounded input. A host mapping or a repair record can depend on it.
    repaired = (folder / "rebound.nothing").read_bytes()
    assert repaired.count(b'id="fold"') == 1 and repaired.count(b'morph="fold"') == 2
    renamed = folder / "renamed.nothing"
    renamed.write_bytes(repaired.replace(b'id="fold"', b'id="crease"')
                        .replace(b'morph="fold"', b'morph="crease"'))
    message = refuse(renamed)
    assert "generated translations or registration changed" in message
    return message


def run(folder):
    handoff(folder / "triangle", triangle, (b"12,0 -3,8", b"12,0 2,10"))
    handoff(folder / "map", map_case, (b"176,32", b"208,16"))
    results = {"rename_refusal": counterexample(folder / "map")}
    for name, stages in contact.measure(folder).items():
        results[name] = {key: {k: v for k, v in stage.items() if k != "samples"}
                         for key, stage in stages.items()}
    return results


def compare(folder, readers):
    from experiments.attachment import pictures
    orders = {"triangle": triangle.FRAMES, "map": map_case.FRAMES}
    if set(readers) == {"preview", "nothing"}:
        pictures.compare(folder, orders)
    results = {}
    for reader in readers:
        images = folder / "images" / reader
        if len(set(readers)) == 1:
            for case, order in orders.items():
                (images / case).mkdir(parents=True)
                files = {s: pictures.render(reader, folder / case / f"{s}.nothing",
                                             order, images / case / s)[0]
                         for s in pictures.VARIANTS}
                pictures.check(files, order)
        order = orders["map"]
        paths, _ = pictures.render(reader, folder / "map/renamed.nothing", order, images / "renamed")
        for i, path in enumerate(paths):
            base, = (images / "map/rebound").glob(f"{i:03}-*.png")
            assert pictures.difference(pictures.rgba(path), pictures.rgba(base))["changed_pixels"] == 0
        results[reader] = {"samples": sum(map(len, orders.values())) * len(pictures.VARIANTS),
                           "unchanged_after_rename": len(order)}
    return results


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without -O")
    repair(Path(sys.argv[1]))
