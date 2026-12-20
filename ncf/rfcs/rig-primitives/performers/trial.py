"""Exercise independent recorded inputs using the two actual painters, without a camera."""

import argparse
import json
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

HERE = Path(__file__).resolve().parent
NCF = HERE.parents[2]
CUE = "cue=0@0f,0@9/240s,1@1f"
BLACK, WHITE = (0, 0, 0), (255, 255, 255)
RED, BLUE = (255, 0, 0), (0, 0, 255)


def preview(scene, frame, host=(), error=None, save=None, reader=None):
    cmd = [reader or args.preview, scene, "--frame", str(frame), "--png", "-o", "-"]
    for value in host:
        cmd.extend(["--set", value])
    run = subprocess.run(cmd, capture_output=True)
    if error:
        assert run.returncode and error in run.stderr.decode(), run.stderr
        return
    assert run.returncode == 0, run.stderr
    if save:
        (args.out / save).write_bytes(run.stdout)
    return subprocess.run(
        ["ffmpeg", "-v", "error", "-i", "-", "-f", "rawvideo", "-pix_fmt", "rgba", "-"],
        input=run.stdout,
        stdout=subprocess.PIPE,
        check=True,
    ).stdout


def native(scene, frames, points, host=(), error=None, shapes=()):
    req = dict(
        path=str(scene),
        sets=host,
        headless=not args.metal,
        probes=[dict(frame=f, shapes=shapes, pixels=points, render=True) for f in frames],
    )
    run = subprocess.run(
        [args.native], input=json.dumps(req) + "\n", text=True, stdout=subprocess.PIPE, check=True
    )
    data = json.loads(run.stdout)
    if error:
        assert error in data.get("refusal", data.get("error", "")), data
        return
    assert "results" in data, data
    for result in data["results"]:
        assert "pixels" in result, result
    return data["results"]


def sample(scene, frame, expected, host=()):
    image = preview(scene, frame, host)
    painted = native(scene, [frame], list(expected), host)[0]["pixels"]
    for ((x, y), want), block in zip(expected.items(), painted):
        index = 4 * (y * 192 + x)
        for value in [image[index : index + 4], *block]:
            assert max(abs(a - b) for a, b in zip(value, (*want, 255))) <= 2, (
                scene,
                frame,
                x,
                y,
                want,
                value,
            )


def controls(folder):
    shutil.copy(HERE / "actor.nothing", folder)
    pair = folder / "pair.nothing"
    source = (HERE / pair.name).read_text()
    pair.write_text(source)
    # The first pivot jumped 24 units at step 10. The other stayed high
    # throughout. At this step the four-step fade is at .25, outgoing cap .8.
    start = {
        (32, 12): BLACK,
        (128, 12): BLACK,
        (28, 40): WHITE,
        (57, 40): BLACK,
        (124, 40): BLACK,
        (153, 40): WHITE,
        (68, 12): (255, 51, 51),
        (84, 12): (191, 191, 255),
        (164, 12): WHITE,
        (180, 12): BLUE,
    }
    sample(pair, 0, start)
    sample(pair, 2, {(47, 40): BLACK, (57, 40): WHITE, (124, 40): BLACK, (84, 12): BLUE})
    sample(pair, 4, dict.fromkeys(start, WHITE))
    sample(HERE / "nested.nothing", 0, dict.fromkeys(start, WHITE))
    sample(HERE / "nested.nothing", 1, start)
    sample(HERE / "nested.nothing", 3, dict.fromkeys(start, WHITE))
    if not args.metal:
        # N4's standalone point probe also walks each source edge.
        addrs = ["1/source/0/1", "2/source/0/1"]
        results = native(pair, [2, 0, 1, 2], list(start), shapes=addrs)
        assert results[0] == results[3]
        for result, expected in zip(results, [19.4687037, 28.6478898]):
            a, b = [result["shapes"][path]["maps"][-1][4] for path in addrs]
            assert abs(a - expected) < 1e-6 and b == 0
    # Host wins. Interpolate before clamping. Try both limits and an unbound copy.
    sample(pair, 0, {(8, 12): BLACK, (104, 12): BLACK, (68, 12): RED}, ["cue=0"])
    pair.write_text(
        source.replace(CUE, "cue=-2@0f,2@2f").replace('inputs="cue=1"', 'inputs="cue=3"')
    )
    sample(pair, 0, {(8, 12): BLACK, (128, 12): BLACK, (68, 12): RED})
    child = f'<performance inputs="{CUE}"/>'
    pair.write_text(source.replace(child, ""))
    sample(pair, 0, {(20, 12): BLACK, (128, 12): BLACK})
    # A host prefix cannot supply or shadow an unqualified attribute.
    pair.write_text(
        source.replace(child, f'<performance xmlns:p="urn:host" p:inputs="cue=0" inputs="{CUE}"/>')
    )
    sample(pair, 0, start)
    # The placement alone keeps the parent in its ordinary artwork profile.
    ordinary = source.replace('  <group><morph id="cue" min="0" max="1"/></group>', "")
    pair.write_text(
        ordinary.replace('href="actor.nothing"', 'href="actor.nothing" order="host" inputs="cue=0"')
    )
    sample(pair, 0, start)
    # Reversing non-overlapping placements changes neither source binding.
    a = source.index("  <sequence")
    b = source.index("  <sequence", a + 1)
    c = source.index("</scene>")
    pair.write_text(source[:a] + source[b:c] + source[a:b] + source[c:])
    sample(pair, 0, start)
    for invalid, error in [
        ("missing=0", "no parameter"),
        ("swing=1", "written by a spring"),
        ("cue=0 cue=1", "set twice"),
        ("cue=1@1f,0@0f", "strictly increase"),
        ("cue=NaN", "invalid value"),
        ("", "at least one assignment"),
    ]:
        pair.write_text(source.replace(CUE, invalid))
        preview(pair, 0, ["cue=1"], error=error)
        native(pair, [0], [(8, 12)], ["cue=1"], error=error)
    for replacement, error in [
        ("<performance/>", "at least one assignment"),
        ('<performance xmlns:h="urn:host" h:inputs="cue=0"/>', "at least one assignment"),
        (child + child, "at most one performance"),
        (child.replace("/>", ' extra="1"/>'), "unexpected attribute"),
        (child.replace("/>", ">text</performance>"), "empty <performance>"),
        (child.replace("/>", "><group/></performance>"), "empty <performance>"),
    ]:
        pair.write_text(ordinary.replace(child, replacement))
        preview(pair, 0, error=error)
        native(pair, [0], [(8, 12)], error=error)
    for invalid, error in [
        (ordinary.replace('href="actor.nothing"', "", 1), "referenced .nothing"),
        (ordinary.replace("actor.nothing", "clip.mp4", 1), "referenced .nothing"),
        (ordinary.replace("</scene>", child + "</scene>"), "directly under <sequence>"),
    ]:
        pair.write_text(invalid)
        preview(pair, 0, error=error)
        native(pair, [0], [(8, 12)], error=error)
    print("Both painters passed the placement, cut, history, override and refusal checks.")
    compatibility(pair, source, start)


def compatibility(pair, source, start):
    # Include an unrelated namespace, bare host attribute, alias for the
    # former trial URI, two tag forms and a non-trivial quoted attribute.
    legacy = source.replace(
        "<scene ", '<scene xmlns:t="urn:nothing:trial:performance" xmlns:h="urn:host" '
    )
    legacy = legacy.replace(
        f'>\n    <performance inputs="{CUE}"/>\n  </sequence>',
        f' h:inputs=">" inputs="cue=0" t:inputs="{CUE}"/>',
    ).replace(
        '>\n    <performance inputs="cue=1"/>',
        " t:inputs='cue=1'><!-- preserve -->",
    )
    pair.write_text(legacy)
    sample(pair, 0, {(20, 12): BLACK, (116, 12): BLACK})
    sample(pair, 0, {(8, 12): BLACK, (104, 12): BLACK}, ["cue=0"])
    old_readers = []
    if args.old_preview:
        old_readers.append([args.old_preview, pair, "--frame", "0", "--png", "-o", "-"])
    if args.old_validator:
        old_readers.append([args.old_validator, pair])
    for command in old_readers:
        subprocess.run(command, capture_output=True, check=True)
    migrate = [sys.executable, "-B", HERE / "migrate.py"]
    dry = subprocess.run([*migrate, pair], capture_output=True, check=True)
    assert dry.stdout and pair.read_text() == legacy
    collision = pair.with_name("collision.nothing")
    collision.write_text(legacy.replace("<!-- preserve -->", '<performance inputs="cue=0"/>'))
    blocked = subprocess.run([*migrate, "--write", pair, collision], capture_output=True)
    assert blocked.returncode and b"already has a performance" in blocked.stderr
    assert pair.read_text() == legacy
    subprocess.run([*migrate, "--write", pair], capture_output=True, check=True)
    edited = pair.read_text()
    assert 'h:inputs=">" inputs="cue=0"' in edited and "<!-- preserve -->" in edited
    assert edited.count("<performance ") == 2 and "t:inputs" not in edited
    again = subprocess.run([*migrate, "--write", pair], capture_output=True, check=True)
    assert not again.stdout and pair.read_text() == edited
    sample(pair, 0, start)
    for command in old_readers:
        result = subprocess.run(command, capture_output=True)
        assert (
            result.returncode
            and b"unexpected element" in result.stderr
            and b"<performance>" in result.stderr
        ), result.stderr
        print(f"{command[0]} accepted the old attributes and refused the migrated child.")
    print("Opaque metadata, explicit migration, duplicate protection and a second pass checked.")


def half(image, side):
    return b"".join(
        image[(row * 2 + side) * 3840 : (row * 2 + side + 1) * 3840] for row in range(920)
    )


def residuals(crop, separate):
    assert len(crop) == len(separate) == 720 * 1080 * 4
    changes, peak, min_range = 0, 0, 255
    for index, (placed, single) in enumerate(
        zip(memoryview(crop).cast("I"), memoryview(separate).cast("I"))
    ):
        if placed == single:
            continue
        changes += 1
        start = 4 * index
        peak = max(peak, *(abs(crop[i] - separate[i]) for i in range(start, start + 4)))
        # A five-by-five neighborhood of the independently painted control.
        y, x = divmod(index, 720)
        local = [
            separate[i : i + 3]
            for row in range(max(0, y - 2), min(1080, y + 3))
            for col in range(max(0, x - 2), min(720, x + 3))
            for i in [4 * (row * 720 + col)]
        ]
        min_range = min(min_range, max(max(c) - min(c) for c in zip(*local)))
    return f"{changes} changed pixels, peak {peak}, smallest local RGB range {min_range}"


def overlay(frame, prefix, singles=False):
    # Exact RGB difference, then expand marks by two pixels for inspection.
    mask = "if(gt(r(X,Y)+g(X,Y)+b(X,Y),0),255,0)"
    if singles:
        sources = [f"single-{frame}.png", f"single-{frame-6}.png"]
        frames = "[0:v][1:v]hstack,format=gbrp,split=2[pair][base];[2:v][3:v]"
        target = f"source-overlay-{frame}.png"
    else:
        sources = [f"{prefix}wren-{frame}.png"]
        frames = "[0:v]format=gbrp,split=2[pair][base];[1:v][2:v]"
        target = f"{prefix}overlay-{frame}.png"
    sources.extend([f"{prefix}single-{frame}.png", f"{prefix}single-{frame-6}.png"])
    filters = (
        frames + "hstack,format=gbrp[singles];"
        f"[pair][singles]blend=all_mode=difference,geq=r='{mask}':g='{mask}':b='{mask}',"
        "dilation,dilation[mask];color=s=1440x1080:c=0x00E4B5:d=0.04,format=gbrp[ink];"
        "[base][ink][mask]maskedmerge,format=rgb24"
    )
    subprocess.run(
        [
            "ffmpeg",
            "-v",
            "error",
            "-y",
            *(arg for filename in sources for arg in ("-i", args.out / filename)),
            "-filter_complex",
            filters,
            "-frames:v",
            "1",
            args.out / target,
        ],
        check=True,
    )


def offsets():
    def svg(scene, frame, reader):
        return subprocess.check_output([reader, scene, "--frame", str(frame), "-o", "-"]).strip()

    def crop(pair, side):
        return b"".join(pair[i * 2880 : (i + 1) * 2880] for i in range(side, 2160, 2))

    shot = HERE / "wren-offset.nothing"
    source = HERE.parent / "wren.nothing"
    points = [(x, y) for x in range(30, 720, 53) for y in range(20, 1080, 57)]
    both = points + [(x + 720, y) for x, y in points]
    for frame in (26, 206):
        pair = preview(shot, frame, save=f"wren-{frame}.png")
        embedded = svg(shot, frame, args.preview)
        if args.old_preview:
            old = preview(shot, frame, save=f"old-wren-{frame}.png", reader=args.old_preview)
        painted = native(shot, [frame], both)[0]["pixels"]
        for side in (0, 1):
            f = frame - 6 * side
            separate = preview(source, f, save=f"single-{f}.png")
            fragment = svg(source, f, args.preview)
            assert fragment in embedded
            controls = native(source, [f], points)[0]["pixels"]
            assert painted[side * len(points) : (side + 1) * len(points)] == controls
            print(
                f"Frame {frame}, source {f}. N4 matched {len(points)} blocks. "
                f"SVG embedded exactly. Preview has {residuals(crop(pair, side), separate)}."
            )
            if args.old_preview:
                control = preview(source, f, reader=args.old_preview, save=f"old-single-{f}.png")
                print(f"Archived preview has {residuals(crop(old, side), control)}.")
                print(f"Standalone old to new has {residuals(separate, control)}.")
        overlay(frame, "")
        if args.old_preview:
            overlay(frame, "old-")
            overlay(frame, "old-", singles=True)


def arcade(folder):
    source = HERE.parent / "arcade.nothing"
    shot = HERE / "arcade-pair.nothing"
    pair = preview(shot, 68, save="arcade-pair.png")
    single = preview(source, 68, save="arcade-open.png")
    # Independent standalone controls should reproduce every pixel in each half.
    points = [(x, y) for x in range(334, 574, 14) for y in (379, 385, 391, 405)]
    points += [(x, y) for x in (150, 180, 200, 230) for y in (118, 150, 184)]
    both = points + [(x + 960, y) for x, y in points]
    measured = native(shot, [68], both)[0]["pixels"]
    count = len(points)
    for side, value in enumerate(["blink=1", "look=-1"]):
        original = preview(source, 68, [value])
        assert half(pair, side) == original
        diff = sum(
            a != b for a, b in zip(memoryview(original).cast("I"), memoryview(single).cast("I"))
        )
        assert diff > 0
        standalone = native(source, [68], points, [value])[0]["pixels"]
        assert measured[side * count : (side + 1) * count] == standalone
        print(
            f"{value} differs from the original at {diff} pixels. N4 matched {count} probe blocks."
        )
    # Copy the one shared source and its textures before changing a painted bun.
    shutil.copytree(HERE.parent / "art", folder / "art")
    shared = folder / "arcade.nothing"
    local = folder / "arcade-pair.nothing"
    local.write_text(shot.read_text().replace("../arcade.nothing", shared.name))
    change = source.read_text().replace('bun-left.png" x="132"', 'bun-left.png" x="148"')
    shared.write_text(change)
    edited = preview(local, 68, save="arcade-hair.png")
    changed = native(local, [68], both)[0]["pixels"]
    for side in (0, 1):
        assert half(edited, side) != half(pair, side)
        section = slice(side * count, (side + 1) * count)
        assert changed[section] != measured[section]
    # A two-part pose swaps both earrings together. The second option is bare ears.
    root = ET.parse(source).getroot()
    group = root.find("group")
    group.insert(0, ET.Element("morph", id="costume", min="0", max="1"))
    group.insert(1, ET.Element("pose", morph="costume", parts="earL,earR bare", fade="0s"))
    ET.SubElement(group, "group", id="bare")
    for pivot, name in (("351", "earL"), ("609", "earR")):
        group.find(f'.//group[@pivot-x="{pivot}"]').attrib.update(id=name, order="6")
    ET.ElementTree(root).write(shared, encoding="unicode")
    local.write_text(local.read_text().replace("look=0@60f", "costume=1 look=0@60f"))
    costume = preview(local, 68, save="arcade-costume.png")
    earrings = [(354, 514), (596, 490), (1314, 514), (1556, 490)]
    before = native(shot, [68], earrings)[0]["pixels"]
    after = native(local, [68], earrings)[0]["pixels"]
    assert before[:2] == after[:2] and before[2:] != after[2:]
    assert half(pair, 0) == half(costume, 0) and half(pair, 1) != half(costume, 1)
    print("Shared bun changed on both copies. Removing the earrings changed only the right copy.")


def review_pair():
    import review

    review.generate(args.out)
    source = args.out / "arcade.nothing"
    pair = args.out / "arcade-pair.nothing"
    buns = [(178, 170), (680, 170)]
    both = buns + [(x + 960, y) for x, y in buns]
    colors = native(pair, [47, 48], both)
    for frame, result in zip((47, 48), colors):
        picture = preview(pair, frame, save=f"{frame}.png")
        for (x, y), block in zip(both, result["pixels"]):
            offset = 4 * (1920 * y + x)
            for red, _, blue, _ in [picture[offset : offset + 4], *block]:
                assert (blue > red) if frame == 47 else (red > blue + 50)
    print("Both buns on both copies changed from violet at 47 to coral at 48.")

    eyes = [(x, y) for x in range(325, 601, 7) for y in (362, 370, 375, 384, 388, 394, 403)]
    both = eyes + [(x + 960, y) for x, y in eyes]
    picture = preview(pair, 68, save="68.png")
    painted = native(pair, [68], both)[0]["pixels"]
    neutral = native(source, [68], eyes)[0]["pixels"]
    for side, control in enumerate(["wink=1", "look=-1"]):
        single = preview(source, 68, [control])
        assert half(picture, side) == single
        measured = native(source, [68], eyes, [control])[0]["pixels"]
        placed = painted[side * len(eyes) : (side + 1) * len(eyes)]
        peak = max(
            abs(a - b)
            for observed, expected in zip(placed, measured)
            for p, q in zip(observed, expected)
            for a, b in zip(p, q)
        )
        assert peak <= 2, (side, peak)
        changed = [x for (x, _), a, b in zip(eyes, neutral, measured) if a != b]
        assert changed and max(changed) > 480
        assert (min(changed) > 480) == (side == 0)
        print(f"Frame 68, {control}. Preview matches. {len(eyes)} N4 eye blocks, peak {peak}.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--preview", type=Path, default=NCF / "target/release/ncf-preview")
    parser.add_argument("--old-preview", type=Path, help="Optional pre-trial preview binary")
    parser.add_argument(
        "--old-validator", type=Path, help="Optional pre-trial N4 validator taking a scene path"
    )
    parser.add_argument(
        "--native", type=Path, default=NCF.parent / "runtime/target/debug/examples/rig_cases"
    )
    parser.add_argument("--metal", action="store_true")
    parser.add_argument("--small", action="store_true")
    parser.add_argument(
        "--review", action="store_true", help="Build and check the Arcade review shot"
    )
    parser.add_argument(
        "--offsets", action="store_true", help="Also measure the Wren in-point control"
    )
    parser.add_argument("--out", type=Path, default=NCF / "target/performers")
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    if args.review:
        review_pair()
        raise SystemExit
    with TemporaryDirectory() as directory:
        controls(Path(directory))
        if not args.small:
            arcade(Path(directory))
        if args.offsets:
            offsets()
