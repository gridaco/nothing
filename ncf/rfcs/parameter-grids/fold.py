"""RFC 198 study. Two paper creases, three contours and one independent beacon."""

from itertools import product


def drawing(x, y):
    # The outer leaves turn independently. A small diagonal correction shifts
    # the center panel when both folds tighten. Store only 2D drawing points.
    a = 178 - 3 * x + 3 * y + 4 * x * y
    b = 48 + 2 * x + 3 * y + 4 * x * y
    top = [
        (a - 116 + 32 * x + 6 * x * y, b + 33 + 19 * x + 5 * x * y),
        (a, b), (a + 124, b + 34),
        (a + 240 - 32 * y - 6 * x * y, b + 1 - 17 * y + 4 * x * y),
    ]
    paper = top + [(u, v + 176) for u, v in reversed(top)]
    lift = [5 * x, 0, 0, 5 * y]
    shadow = [(u + 8, v + 14 + height)
              for (u, v), height in zip(paper, lift + lift[::-1])]

    # Each bend is a fraction across one panel and a distance below its top.
    # A point at either crease keeps the printed line continuous there.
    def bend(panel, fraction, down):
        u, v = top[panel]
        r, s = top[panel + 1]
        return u + fraction * (r - u), v + fraction * (s - v) + down

    route = [bend(*stop) for stop in [
        (0, .25, 135), (0, .25, 102), (0, .625, 102), (0, .625, 74),
        (1, 0, 74), (1, .25, 74), (1, .25, 123), (1, .75, 123),
        (1, .75, 85), (2, 0, 85), (2, .375, 85), (2, .375, 54), (2, .75, 54),
    ]]
    return {"paper": paper, "route": route, "shadow": shadow}


def build():
    drawings = {name: {} for name in ("shadow", "paper", "route")}
    for xy in product((-1, 0, 1), repeat=2):
        for name, points in drawing(*xy).items():
            drawings[name][xy] = {"points": [float(n) for pair in points for n in pair]}

    def contour(name):
        tag = "polyline" if name == "route" else "polygon"
        basis = " ".join(f"{u:g},{v:g}" for u, v in drawing(0, 0)[name])
        return f'<{tag} points="{basis}">\n        <!--grid:{name}-->\n      </{tag}>'

    scene = f"""<scene width="480" height="320" frame-rate="24" background="#123047FF">
  <group>
    <morph id="fold-x" min="-1" max="1"/>
    <morph id="fold-y" min="-1" max="1"/>
    <morph id="beacon" min="0" max="1"/>
    <!--grid-->
    <shape>
      {contour("shadow")}
      <fill><paint><solid color="#06192DDD"/></paint></fill>
    </shape>
    <shape>
      {contour("paper")}
      <fill><paint><solid color="#FFF0CFFF"/></paint></fill>
      <stroke stroke-width="5" stroke-linejoin="round"><paint><solid color="#FFF0CFFF"/></paint></stroke>
      <group vertex="1">
        <shape>
          <polygon points="0,0 124,34 124,210 0,176"/>
          <fill><paint><solid color="#EFD7A9FF"/></paint></fill>
        </shape>
        <shape>
          <polygon points="26,7 60,16 97,65 51,131 83,199 49,189 20,122 65,62"/>
          <fill><paint><solid color="#46BDCAFF"/></paint></fill>
        </shape>
        <shape>
          <polyline points="0,41 22,47 47,32 57,48 105,61 105,93 124,98"/>
          <stroke stroke-width="5"><paint><solid color="#FFF7DEFF"/></paint></stroke>
        </shape>
      </group>
      <group vertex="0.5">
        <shape translate-x="-19" translate-y="30">
          <circle r="9"/>
          <fill><paint><solid color="#FFAF3CFF"/></paint></fill>
        </shape>
        <shape>
          <polygon points="-30,57 -8,15 2,35 14,14 31,41"/>
          <fill><paint><solid color="#28937EFF"/></paint></fill>
        </shape>
      </group>
      <group vertex="4.5">
        <shape>
          <polyline points="-34,-56 -8,-63 -8,-41 31,-51"/>
          <stroke stroke-width="5"><paint><solid color="#E3C995FF"/></paint></stroke>
        </shape>
        <shape>
          <polygon points="-24,-19 -13,-41 -8,-30 5,-54 20,-28"/>
          <fill><paint><solid color="#28937EFF"/></paint></fill>
        </shape>
      </group>
    </shape>
    <shape>
      {contour("route")}
      <stroke stroke-width="13" stroke-linejoin="round"><paint><solid color="#FFFFFFFF"/></paint></stroke>
      <stroke stroke-width="7" stroke-linejoin="round"><paint><solid color="#F45436FF"/></paint></stroke>
      <shape vertex="0">
        <circle r="9"/>
        <fill><paint><solid color="#123047FF"/></paint></fill>
        <stroke stroke-width="4"><paint><solid color="#FFFFFFFF"/></paint></stroke>
      </shape>
      <shape vertex="12">
        <circle r="14"><morph-target morph="beacon" r="24"/></circle>
        <fill><paint><solid color="#F4543644"/></paint></fill>
      </shape>
      <shape vertex="12">
        <path d="M0 0 Q-16 -17 -16 -24 A16 16 0 1 1 16 -24 Q16 -17 0 0Z"/>
        <fill><paint><solid color="#F45436FF"/></paint></fill>
        <stroke stroke-width="3"><paint><solid color="#FFFFFFFF"/></paint></stroke>
        <shape translate-y="-24">
          <circle r="6"/>
          <fill><paint><solid color="#FFFFFFFF"/></paint></fill>
        </shape>
      </shape>
    </shape>
  </group>
</scene>
"""
    return scene, drawings
