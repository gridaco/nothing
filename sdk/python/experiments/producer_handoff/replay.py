"""Replay the outside handoff with a disposable producer and independent deliveries."""

from argparse import ArgumentParser
from hashlib import sha256
import json
import os
from pathlib import Path
from shutil import copyfile, copytree, which
from subprocess import check_output, run

from PIL import Image, ImageChops, ImageStat
from nothing import Scene
from nothing.delivery import deliver, inspect, verify

from edit import check_windows, movie_shot, numbered_shot, requests, two_cuts
from shoot import NUMBERS, prepare, validate


FIRST = [1001, 1002, 1003, 1004, 1006, 1007]
RETURN = [1003, 1004, 1006, 1007, 1008, 1009]
SLIPPED = [1002, 1003, 1004, 1006, 1007, 1008]
SEEKS = [11, 2, 6, 0, 5, 9, 2]
INDEX = "composition.timeline"

CLI = os.getenv("NOTHING_BIN") or os.getenv("N4_BIN") or which("nothing") or "n4"


def render(project, out, frames):
    run(
        [CLI, "render", project, "--strict", "--frames", ",".join(map(str, frames)), "--out", out],
        check=True,
    )
    report = json.loads((out / "receipt.json").read_bytes())
    assert not report["diagnostics"]
    result = []
    for frame, row in zip(frames, report["frames"], strict=True):
        assert row["trace"]["request"]["timeline_frame"] == frame and not row["diagnostics"]
        with Image.open(out / row["file"]) as picture:
            assert picture.size == (640, 360)
            result.append(picture.convert("RGB"))
    return result


def pixels(picture):
    return sha256(picture.tobytes()).hexdigest()


def references(folder, project, kind, out):
    """Match all 30 fps native samples to supplier stills before checking 24 fps cuts."""
    photos = {}
    for n in NUMBERS:
        with Image.open(folder / f"{n}.png") as source:
            photos[n] = source.convert("RGB")
    decoded = render(project / "shot.nothing", out, range(10))
    for n, frame in zip(NUMBERS, decoded, strict=True):
        scores = sorted(
            (sum(ImageStat.Stat(ImageChops.difference(frame, p)).mean), i)
            for i, p in photos.items()
        )
        best, runner_up = scores[:2]
        assert best[1] == n and best[0] < runner_up[0] / 2, scores
        if kind == "png":
            extrema = ImageChops.difference(frame, photos[n]).getextrema()
            assert max(hi for lo, hi in extrema) <= 1, (n, extrema)
    black = pixels(Image.new("RGB", (640, 360)))
    return {None: black, **dict(zip(NUMBERS, map(pixels, decoded), strict=True))}


def stage(dest, film, take, kind):
    if kind == "movie":
        shot = movie_shot()
        names = ["take.mp4"]
    elif kind == "png":
        shot = numbered_shot()
        names = [f"{n}.png" for n in NUMBERS]
    else:
        raise ValueError(kind)
    return deliver(
        dest,
        film.files(drawings={"shot.nothing": shot}),
        assets={name: take / name for name in names},
    )


def check(project, output, frames, order, expected):
    actual = [pixels(p) for p in render(project, output, frames)]
    assert actual == [expected[order[f]] for f in frames], (project, frames)
    return actual


def damaged_input(take, work, film, events):
    """A failed preflight leaves the accepted projects available to the recipient."""
    incoming = copytree(take, work / "incoming")
    for n, substitute in ((1010, None), (1006, None), (1006, "1005.png")):
        path = incoming / f"{n}.png"
        path.rename(work / "held.png")
        if substitute:
            copyfile(incoming / substitute, path)
        try:
            validate(incoming, take.name)
        except ValueError as error:
            assert str(n) in str(error)
            events.append(str(error))
        else:
            raise AssertionError(f"accepted a broken take at {n}")
        if not substitute:
            destination = work / f"incomplete-{n}"
            try:
                stage(destination, film, incoming, "png")
            except ValueError as error:
                assert path.name in str(error) and not destination.exists()
            else:
                raise AssertionError("missing input accepted")
        (work / "held.png").replace(path)
    validate(incoming, take.name)


def replay(root):
    root.mkdir(parents=True)
    work = root / "producer"
    work.mkdir()
    sail = work / "sail.json"
    sail.write_text('{"sail":"#F45139"}')
    launches, media, failures = [], {}, []
    results = {"producer": launches, "edits": media, "refused": failures}
    film, _ = two_cuts()
    slate = Scene(640, 360, fps=30, background="#132E41FF").freeze()
    deliver(root / "slate", film.files(drawings={"shot.nothing": slate}))
    index = (root / "slate" / INDEX).read_bytes()

    # A and B are separate recipient folders. The source edit never changes.
    editions = root / "cuts"
    editions.mkdir()
    saved, refs = {}, {}

    def review(name, edit, order):
        check_windows(edit)
        take = prepare(work, sail, launches, name)
        dest = editions / name
        dest.mkdir()
        frames = [i for i, n in enumerate(order) if n is not None]
        addresses = requests(edit, frames)
        assert addresses == [order[i] for i in frames]
        media[name] = {"frames": frames, "callbacks": addresses, "order": order}
        for kind in ("movie", "png"):
            project = dest / kind
            receipt = stage(project, edit, take, kind)
            assert (project / INDEX).read_bytes() == edit.index()
            if name in ("A", "B"):
                assert edit.index() == index
                refs.setdefault(name, {})[kind] = references(
                    take, project, kind, root / f"direct-{name}-{kind}"
                )
            expected = refs["B" if name == "B" else "A"][kind]
            info = inspect(project)
            assert info.duration == len(order) and info.fps == 24
            assert info.definition_ids == {"shot.nothing"}
            assert [(u.start, u.end, u.source_start) for u in info.uses("shot.nothing")] == [
                (r.start, r.end, r.source_start) for r in edit.placements
            ]
            actual = check(project, root / f"{name}-{kind}", range(len(order)), order, expected)
            saved[name, kind] = (receipt, actual)
        return take

    a = review("A", film, FIRST + RETURN)
    assert prepare(work, sail, launches, "seek") == a
    seek_calls = requests(film, SEEKS)
    assert seek_calls == [1009, 1003, 1003, 1001, 1007, 1007, 1003]
    results["seek_callbacks"] = seek_calls
    for kind in refs["A"]:
        check(editions / "A" / kind, root / f"seek-{kind}", SEEKS, FIRST + RETURN, refs["A"][kind])

    moved, second = two_cuts()
    second.move(start=9)
    review("move", moved, FIRST + [None] * 3 + RETURN)
    slipped, second = two_cuts()
    second.slip(source_start=1)
    review("slip", slipped, FIRST + SLIPPED)
    note, _ = two_cuts()
    note.marker("review", at=6, label="Check the sail")
    review("note", note, FIRST + RETURN)
    assert note.index() != index

    # Deliberately bypass the coverage guard in scratch. Delivery can succeed
    # for a drawing whose last sample falls outside its own visible content.
    invalid, second = two_cuts()
    second.slip(source_start=3)
    try:
        check_windows(invalid)
    except ValueError as error:
        assert "[3,9)" in str(error)
        results["overrun"] = str(error)
    else:
        raise AssertionError("overrun not detected")
    direct = invalid.replace_source("shot.nothing", "take.mp4")
    try:
        deliver(root / "overrun-direct", direct.files(), assets={"take.mp4": a / "take.mp4"})
    except RuntimeError as error:
        assert "requested [3,9), available [0,8)" in str(error)
        assert not (root / "overrun-direct").exists()
    else:
        raise AssertionError("direct movie overrun accepted")
    for kind in refs["A"]:
        project = root / f"overrun-{kind}"
        stage(project, invalid, a, kind)
        check(
            project,
            root / f"last-{kind}",
            range(12),
            FIRST + [1004, 1006, 1007, 1008, 1009, None],
            refs["A"][kind],
        )

    damaged_input(a, work, film, failures)
    for kind in refs["A"]:
        saved["A", kind][0].verify(editions / "A" / kind)

    # Defeat path, length and mtime keys. Every sail depends on this input.
    stamp = sail.stat()
    sail.write_text('{"sail":"#1263A4"}')
    os.utime(sail, ns=(stamp.st_atime_ns, stamp.st_mtime_ns))
    assert sail.stat().st_size == stamp.st_size and sail.stat().st_mtime_ns == stamp.st_mtime_ns
    b = review("B", film, FIRST + RETURN)
    assert a != b
    for kind in refs["A"]:
        assert all(refs["A"][kind][n] != refs["B"][kind][n] for n in NUMBERS)
        assert saved["A", kind][1] == saved["note", kind][1]
    # Reverting the dependency reuses A without making it the active choice.
    copyfile(a / "sail.json", sail)
    assert prepare(work, sail, launches, "restore") == a
    assert [e["launches"] for e in launches] == [1, 0, 0, 0, 0, 1, 0]
    results["bytes"] = {
        "movie": (a / "take.mp4").stat().st_size,
        "all_png": sum(p.stat().st_size for p in a.glob("*.png")),
        "used_png": sum((a / f"{n}.png").stat().st_size for n in set(FIRST + RETURN)),
    }

    # Remove both producer and original delivery paths before cold verification.
    work.rename(root / "offline-producer")
    recipient = root / "recipient"
    editions.rename(recipient)
    for name in ("B", "A"):
        for kind in refs[name]:
            project = recipient / name / kind
            receipt, old = saved[name, kind]
            receipt.verify(project)
            if name == "B":
                # The cuts and definition IDs still match A. The pictures changed.
                earlier = saved["A", kind][0]
                try:
                    verify(project, entries=earlier.entries, sha256=earlier.sha256)
                except ValueError as error:
                    member = "take.mp4" if kind == "movie" else "1001.png"
                    assert member in str(error), error
                else:
                    raise AssertionError(f"A's checks accepted B's {kind} take")
            output = root / f"repeat-{name}-{kind}"
            assert check(project, output, range(12), FIRST + RETURN, refs[name][kind]) == old
            movie = root / f"{name}-{kind}.mp4"
            report = json.loads(check_output([CLI, "export", project, "--strict", "--out", movie]))
            rgba = sha256()
            for frame in sorted(output.glob("*.png")):
                with Image.open(frame) as picture:
                    rgba.update(picture.convert("RGBA").tobytes())
            assert report["frames"] == 12 and not report["diagnostics"]
            assert report["rgba_sha256"] == rgba.hexdigest()
            media[name][kind] = rgba.hexdigest()
    (root / "results.json").write_text(json.dumps(results, indent=2) + "\n")
    print(root / "results.json")


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run this trial with Python assertions enabled.")
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    replay(parser.parse_args().root)
