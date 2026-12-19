"""Reproduce the two handoffs from runtime/. Every repair runs in a fresh process."""

from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

from nothing.editor import Project
from experiments.attachment._attachment import AttachmentError, bind, bindings, rebind


def read(path):
    return Project.open(path).scene(path.name)


def repair(path):
    scene = read(path)
    before = path.read_bytes()
    patch = rebind(scene)
    assert path.read_bytes() == before and scene.source.encode() == before
    saved = patch.save(scene)
    assert saved == bool(patch.diff())
    assert path.read_bytes() == patch.source.encode()
    sys.stdout.write(patch.diff())


def fresh(path):
    return subprocess.check_output([sys.executable, "-B", __file__, "--rebind", path])


def handoff(folder, example, second_edit):
    example.write(folder)
    start = folder / "start.nothing"
    scene = read(start)
    patch = bind(scene, example.HOST, example.FOLLOWER, content=example.CONTENT)
    assert start.read_bytes() == patch.original.encode()
    (folder / "register.diff").write_text(patch.diff(), encoding="utf-8")

    registered = folder / "registered.nothing"
    shutil.copyfile(start, registered)
    scene = read(registered)
    bind(scene, example.HOST, example.FOLLOWER, content=example.CONTENT).save(scene)
    assert registered.read_bytes() == patch.source.encode()
    with tempfile.TemporaryDirectory() as tmp:
        # Only the registered scene and media cross this boundary.
        work = Path(tmp) / "scene.nothing"
        for asset in folder.iterdir():
            if asset.suffix in (".png", ".svg"):
                shutil.copyfile(asset, work.with_name(asset.name))
        shutil.copyfile(registered, work)
        assert not fresh(work)

        artist = read(work)
        artist.source = example.edit(artist.source)
        artist.write()
        shutil.copyfile(work, folder / "stale.nothing")
        first = fresh(work)
        assert first and not fresh(work)
        (folder / "rebind.diff").write_bytes(first)
        shutil.copyfile(work, folder / "rebound.nothing")

        # Strip only the test's registration fields. The saved group must still play.
        stripped = folder / "stripped.nothing"
        stripped.write_bytes(re.sub(rb'\s+(?:xmlns:pin|pin:[\w-]+)="[^"]*"',
                                    b"", work.read_bytes()))
        blind = read(stripped)
        assert not bindings(blind)
        try:
            rebind(blind)
        except AttachmentError:
            assert stripped.read_bytes() == blind.source.encode()
        else:
            raise AssertionError("Tried to adopt translations without a registration")

        artist = read(work)
        old, new = second_edit
        assert artist.source.count(old) == 1
        artist.source = artist.source.replace(old, new)
        artist.write()
        second = fresh(work)
        assert second and not fresh(work)
        (folder / "second.diff").write_bytes(second)
        shutil.copyfile(work, folder / "second.nothing")


def run(root):
    import contact
    import map_case
    import triangle

    root.mkdir(parents=True, exist_ok=False)
    handoff(root / "triangle", triangle, ("12,0 -3,8", "12,0 2,10"))
    handoff(root / "map", map_case, ("176,32", "208,16"))
    for name, cases in contact.measure(root).items():
        print(name, {stage: row["max_error"] for stage, row in cases.items()})


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run this experiment with assertions enabled.")
    if sys.argv[1] == "--rebind":
        repair(Path(sys.argv[2]))
    else:
        run(Path(sys.argv[1]))
