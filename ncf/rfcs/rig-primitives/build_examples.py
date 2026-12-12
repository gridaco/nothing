"""Write the rig-primitive example scenes from the painted parts in art/.

Each part becomes a mesh on a grid of points over its image. The head turns with one keyed
weight, `turn`, from -1 to 1. Three warps carry the parts, each with its own travel for the
turn: the back hair, the face, and the front hair. Run python3 make_art.py first.
"""

from math import pi, sin
from pathlib import Path

HERE = Path(__file__).resolve().parent
PARTS = {}
for line in (HERE / "art" / "parts.txt").read_text().splitlines():
    name, *box = line.split()
    PARTS[name] = tuple(int(v) for v in box)

TURN = """<morph id="turn">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="spline" keySplines="0.42 0 0.58 1"/>
        <key frame="24" value="1" ease="spline" keySplines="0.42 0 0.58 1"/>
        <key frame="60" value="-1" ease="spline" keySplines="0.42 0 0.58 1"/>
        <key frame="96" value="0"/>
      </animate>
    </morph>"""


def fmt(v):
    return f"{v:.2f}".rstrip("0").rstrip(".")


def mesh(name, extra="", children="", indent="      "):
    x, y, w, h = PARTS[name]
    cols, rows = max(2, round(w / 28)), max(2, round(h / 28))
    points = [(w * i / cols, h * j / rows) for j in range(rows + 1) for i in range(cols + 1)]
    tris = []
    for j in range(rows):
        for i in range(cols):
            a = j * (cols + 1) + i
            b, c, d = a + 1, a + cols + 1, a + cols + 2
            tris += [a, b, d, a, d, c]
    pts = " ".join(f"{fmt(px)},{fmt(py)}" for px, py in points)
    attrs = f'href="art/{name}.png" x="{x}" y="{y}"{extra}'
    body = f'<mesh {attrs} points="{pts}" triangles="{" ".join(map(str, tris))}"'
    if not children:
        return f"{indent}{body}/>"
    return f"{indent}{body}>\n{children}\n{indent}</mesh>"


def warp(label, travel, squash, content):
    """A 4 x 4 lattice over the head. At turn 1 its middle moves `travel` to the right and its
    far (right) side narrows by `squash`; at turn -1 the move mirrors."""
    x, y, w, h, cols, rows = 60, 40, 280, 340, 4, 4
    rest, turned = [], []
    for j in range(rows + 1):
        for i in range(cols + 1):
            u = i / cols
            px, py = x + w * u, y + h * j / rows
            rest.append((px, py))
            turned.append((px + travel * sin(pi * u) - squash * u * u, py))
    flat = lambda ps: " ".join(f"{fmt(a)},{fmt(b)}" for a, b in ps)
    return f"""    <!-- {label} -->
    <warp x="{x}" y="{y}" width="{w}" height="{h}" columns="{cols}" rows="{rows}" points="{flat(rest)}">
      <morph-target morph="turn" points="{flat(turned)}"/>
{content}
    </warp>"""


def scene(body, turn=TURN):
    return f"""<scene width="400" height="400" frame-rate="24" background="#ECE8F4FF">
  <group>
    {turn}
{body}
  </group>
</scene>
"""


LOOK = """<morph id="look">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="spline" keySplines="0.42 0 0.58 1"/>
        <key frame="16" value="1" ease="spline" keySplines="0.42 0 0.58 1"/>
        <key frame="40" value="1" ease="spline" keySplines="0.42 0 0.58 1"/>
        <key frame="64" value="-1" ease="spline" keySplines="0.42 0 0.58 1"/>
        <key frame="84" value="-1" ease="spline" keySplines="0.42 0 0.58 1"/>
        <key frame="96" value="0"/>
      </animate>
    </morph>"""


def eyes(clip=False, look=False):
    """The eye whites, the irises, their shine and the lash lines. With `look` the irises shift
    12 px and the shine 8 px; a clip by the whites keeps both inside the eyes."""
    def moving(name, order, shift):
        x, y, w, h = PARTS[name]
        cols, rows = max(2, round(w / 28)), max(2, round(h / 28))
        shifted = " ".join(f"{fmt(w * i / cols + shift)},{fmt(h * j / rows)}"
                           for j in range(rows + 1) for i in range(cols + 1))
        children = []
        if look:
            children.append(f'        <morph-target morph="look" points="{shifted}"/>')
        if clip:
            children.append('        <clip by="eye-whites"/>')
        return mesh(name, f' order="{order}"', "\n".join(children))

    return [
        mesh("eye-whites", ' id="eye-whites" order="22"'),
        moving("irises", 23, 12),
        moving("eye-shine", 23.5, 8),
        mesh("lashes", ' order="24"'),
    ]


def draw_order():
    # Paint order is set by `order`, not by the warps: the brows ride the face but paint over
    # the bangs, and each side lock passes behind the face as its side turns away.
    back = warp("back hair: least travel", -14, 0, mesh("back-hair", ' order="0"'))
    face = warp("face", 38, 14, "\n".join([
        mesh("face", ' order="20"'),
        mesh("mouth-smile", ' order="21"'),
        *eyes(),
        mesh("brows", ' order="60"'),
    ]))
    front = warp("front hair: most travel", 52, 18, "\n".join([
        mesh("lock-right", ' order="30"',
             '        <morph-target morph="turn" order="10"/>'),
        mesh("lock-left", ' order="30"',
             '        <morph-target morph="turn" order="50"/>'),
        mesh("bang-shadow", ' order="40" blend-mode="multiply"'),
        mesh("bangs", ' order="50"'),
    ]))
    return scene("\n".join([back, face, front]))


def poses():
    # Three mouths take turns: a held weight picks one, and the pose fades it in over 0.2 s
    # while the one it replaces fades out under it. A switch from the first mouth to the third
    # never shows the second.
    talk = """<morph id="mouth">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="hold"/>
        <key frame="14" value="2" ease="hold"/>
        <key frame="30" value="1" ease="hold"/>
        <key frame="46" value="0" ease="hold"/>
        <key frame="62" value="2" ease="hold"/>
        <key frame="78" value="0"/>
      </animate>
    </morph>
    <pose morph="mouth" parts="smile open o" fade="0.2s"/>"""
    back = warp("back hair: least travel", -14, 0, mesh("back-hair", ' order="0"'))
    group = lambda name, part: f'      <group id="{name}" order="21">\n{mesh(part, indent="        ")}\n      </group>'
    face = warp("face", 38, 14, "\n".join([
        mesh("face", ' order="20"'),
        *eyes(),
        group("smile", "mouth-smile"),
        group("open", "mouth-open"),
        group("o", "mouth-o"),
        mesh("brows", ' order="60"'),
    ]))
    front = warp("front hair: most travel", 52, 18, "\n".join([
        mesh("lock-right", ' order="30"', '        <morph-target morph="turn" order="10"/>'),
        mesh("lock-left", ' order="30"', '        <morph-target morph="turn" order="50"/>'),
        mesh("bang-shadow", ' order="40" blend-mode="multiply"'),
        mesh("bangs", ' order="50"'),
    ]))
    return scene("\n".join(["    " + talk, back, face, front]))


def clips():
    # The bang shadow rides the front hair's warp, which travels further than the face's, and
    # its silhouette is wider than the face. A clip by the face mesh keeps it on the skin, where
    # the face is at each sample.
    back = warp("back hair: least travel", -14, 0, mesh("back-hair", ' order="0"'))
    face = warp("face", 38, 14, "\n".join([
        mesh("face", ' id="face" order="20"'),
        mesh("mouth-smile", ' order="21"'),
        *eyes(clip=True, look=True),
        mesh("brows", ' order="60"'),
    ]))
    front = warp("front hair: most travel", 52, 18, "\n".join([
        mesh("lock-right", ' order="30"', '        <morph-target morph="turn" order="10"/>'),
        mesh("lock-left", ' order="30"', '        <morph-target morph="turn" order="50"/>'),
        mesh("bang-shadow", ' order="40" blend-mode="multiply"', '        <clip by="face"/>'),
        mesh("bangs", ' order="50"'),
    ]))
    return scene("\n".join(["    " + LOOK, back, face, front]))


# The host's side of host.nothing: what a face tracker would send, as --set tracks.
HOST = {
    "turn": "0@0f,1@20f,1@30f,-1@56f,-1@64f,0@84f",
    "look": "0@0f,1@12f,1@26f,-1@50f,-1@70f,0@86f",
    "mouth": "0@0f,0@15f,2@16f,2@31f,1@32f,1@47f,0@48f,0@61f,2@62f,2@77f,0@78f",
}


def lock_warp(name, extra, links):
    """A side lock in its own lattice of 1 x 3 cells, which the physics outputs bend: the first
    link sways the whole lock from its root, the second adds a flick at its tip. One unit of
    weight is 12.5 degrees of swing."""
    x, y, w, h = PARTS[name]
    rows = 3
    rest = [(x + w * i, y + h * j / rows) for j in range(rows + 1) for i in (0, 1)]
    flat = lambda ps: " ".join(f"{fmt(a)},{fmt(b)}" for a, b in ps)
    sway = [(px - 34 * (j / rows) ** 1.5, py) for (px, py), j in zip(rest, [j for j in range(rows + 1) for _ in (0, 1)])]
    flick = [(px - 20 * max(0.0, j / rows - 0.34) / 0.66, py) for (px, py), j in zip(rest, [j for j in range(rows + 1) for _ in (0, 1)])]
    return f"""      <warp x="{x}" y="{y}" width="{w}" height="{h}" columns="1" rows="{rows}" points="{flat(rest)}">
        <morph-target morph="{links[0]}" points="{flat(sway)}"/>
        <morph-target morph="{links[1]}" points="{flat(flick)}"/>
{mesh(name, extra[0], extra[1], indent="        ")}
      </warp>"""


def host(physics=False):
    """Every primitive on one head, with its controls as parameters and no keys: a host sets
    `turn`, `look` and `mouth` at each instant. With `physics`, two springs swing the side
    locks: each reads the turn as a sideways move of the head and writes two morphs that bend
    its lock's lattice."""
    params = """<morph id="turn" min="-1" max="1"/>
    <morph id="look" min="-1" max="1"/>
    <morph id="mouth" min="0" max="2"/>
    <pose morph="mouth" parts="smile open o" fade="0.1s"/>"""
    if physics:
        params += """
    <morph id="lockL1"/>
    <morph id="lockL2"/>
    <morph id="lockR1"/>
    <morph id="lockR2"/>
    <spring morphs="lockL1 lockL2" frequency="1.4 2.2" damping="0.26" reach="70 60" scale="0.08">
      <input morph="turn" x="64"/>
    </spring>
    <spring morphs="lockR1 lockR2" frequency="1.3 2" damping="0.26" reach="74 64" scale="0.08">
      <input morph="turn" x="64"/>
    </spring>"""
    back = warp("back hair: least travel", -14, 0, mesh("back-hair", ' order="0"'))
    group = lambda name, part: f'      <group id="{name}" order="21">\n{mesh(part, indent="        ")}\n      </group>'
    face = warp("face", 38, 14, "\n".join([
        mesh("face", ' id="face" order="20"'),
        *eyes(clip=True, look=True),
        group("smile", "mouth-smile"),
        group("open", "mouth-open"),
        group("o", "mouth-o"),
        mesh("brows", ' order="60"'),
    ]))
    right = (' order="30"', '        <morph-target morph="turn" order="10"/>')
    left = (' order="30"', '        <morph-target morph="turn" order="50"/>')
    locks = [
        lock_warp("lock-right", right, ("lockR1", "lockR2")) if physics else mesh("lock-right", *right),
        lock_warp("lock-left", left, ("lockL1", "lockL2")) if physics else mesh("lock-left", *left),
    ]
    front = warp("front hair: most travel", 52, 18, "\n".join([
        *locks,
        mesh("bang-shadow", ' order="40" blend-mode="multiply"', '        <clip by="face"/>'),
        mesh("bangs", ' order="50"'),
    ]))
    return scene("\n".join([back, face, front]), turn=params)


def main():
    (HERE / "draw-order.nothing").write_text(draw_order())
    (HERE / "clips.nothing").write_text(clips())
    (HERE / "host.nothing").write_text(host())
    (HERE / "physics.nothing").write_text(host(physics=True))
    (HERE / "host.args").write_text(" ".join(f"--set {k}={v}" for k, v in HOST.items()) + "\n")
    (HERE / "poses.nothing").write_text(poses())


if __name__ == "__main__":
    main()
