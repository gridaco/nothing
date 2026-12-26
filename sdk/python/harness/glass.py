"""The glass should soften a stripe inside the painted window and nowhere else."""

from pathlib import Path
from tempfile import TemporaryDirectory
from xml.etree import ElementTree as ET

from nothing import Scene

# Original opaque test texture. Pixel coordinates match the rectangular quad.
PANE = b'<svg xmlns="http://www.w3.org/2000/svg" width="40" height="32"><rect width="40" height="32" fill="white"/></svg>'


def window(mode):
    scene = Scene(128, 80, fps=24, background="#142341FF")
    stripe = scene.rect(at=(48, 40), width=10, height=80, fill="white")
    # At 5 the stripe ends at x=27 just outside the pane. Its blur reaches inside.
    stripe.x.linear([(0, 40), (4, 56), (5, 22)], fill="freeze")
    # The independent picture has exactly the requested area of frosted glass.
    if mode == "reference":
        scene.rect(at=(48, 40), width=40, height=32).backdrop_blur(3)
    elif mode != "clear":
        if mode != "mask":
            edge = scene.mesh(
                "pane.svg",
                name="window",
                at=(28, 24),
                opacity=0,
                points=[(0, 0), (40, 0), (40, 32), (0, 32)],
                triangles=[(0, 1, 2), (0, 2, 3)],
            )
        if mode in ("pass", "isolated"):
            owner = scene.group(
                name="glass", blend_mode="normal" if mode == "isolated" else "pass-through"
            )
            owner.clip(edge)
        else:
            owner = scene
        lens = owner.circle(at=(48, 40), r=34)
        lens.backdrop_blur(3)
        if mode == "direct":
            lens.clip(edge)
        elif mode == "mask":
            lens.mask(mode="geometry").rect(at=(0, 0), width=40, height=32)
        elif mode not in ("isolated", "pass"):
            raise ValueError(mode)
    lamp = scene.group(name="lamp")
    lamp.circle(at=(108, 40), r=9, fill="#FFB741FF")
    lamp.y.hold([(0, 0), (3, -10)], fill="freeze")
    return scene.freeze()


def panes(mode, *, frosted=True):
    """Two panes meet at 1, overlap at 2 and separate again at 3."""
    scene = Scene(128, 80, fps=24, background="#142341FF")
    stripe = scene.rect(at=(56, 40), width=8, height=80, fill="white")
    stripe.x.linear([(0, 44), (4, 68)], fill="freeze")

    def paint(pane):
        pane.stroke("#FFB741FF", width=2)
        if frosted:
            pane.backdrop_blur(3)

    if mode == "reference":
        # One plain rectangle covers exactly the joined area on frames 1 and 2.
        pane = scene.rect(at=(56, 40), width=64, height=32)
        pane.x.hold([(0, 56), (2, 52)], fill="freeze")
        pane.width.hold([(0, 64), (2, 56)], fill="freeze")
        paint(pane)
    else:
        owner = scene.boolean("union") if mode == "union" else scene
        left = owner.rect(at=(40, 40), width=32, height=32)
        right = owner.rect(at=(96, 40), width=32, height=32)
        # At 3 they are 10 units apart. The blur of the right pane reaches 9, so it
        # can't take in the rim of the left one, which a union doesn't have there.
        right.x.linear([(0, 96), (1, 72), (2, 64), (4, 100)], fill="freeze")
        if mode == "union":
            paint(owner)
        elif mode == "separate":
            paint(left)
            paint(right)
        else:
            raise ValueError(mode)
    scene.rect(at=(48, 40), width=2, height=80, fill="#EE506EFF")
    return scene.freeze().ncf()


def compare_glass(case, pictures):
    """Compare each painter with its own independently placed glass and clear controls."""
    with TemporaryDirectory() as tmp:
        path = Path(tmp) / "panel.nothing"
        path.with_name("pane.svg").write_bytes(PANE)
        frames = [2, 0, 3, 4, 5, 2]
        art = {
            mode: window(mode).ncf()
            for mode in ("reference", "clear", "direct", "pass", "isolated", "mask")
        }
        lamps = {
            ET.tostring(ET.fromstring(data).find("group[@id='lamp']")) for data in art.values()
        }
        case.assertEqual(len(lamps), 1)

        def draw(mode):
            path.write_bytes(art[mode])
            return pictures(path, frames)

        glass = draw("reference")
        clear = draw("clear")
        case.assertTrue(all(a != b for a, b in zip(glass, clear, strict=True)))
        case.assertTrue(glass[0] == glass[-1] and glass[0] != glass[1])
        for mode in ("direct", "pass", "mask"):
            with case.subTest(mode=mode):
                case.assertTrue(draw(mode) == glass)
                case.assertEqual(path.read_bytes(), art[mode])
        case.assertTrue(draw("isolated") == clear, "the isolated blur sees no stripe")
