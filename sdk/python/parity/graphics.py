"""Exercise editable NCF graphics via documented Python calls only."""

import nothing as n
from nothing import paint

INK = "#14120FFF"
SKY = "#4ABCC0FF"
RAMP = [(0, INK), (.5, SKY), (1, "white")]
TIP = b"""<svg xmlns="http://www.w3.org/2000/svg" width="40" height="20">
  <path d="M0 0H35L40 10L35 20H0Z"/>
</svg>
"""
GRAIN = b"""// Dots of another ink over the paint that is there.
fn effect(p: vec2f, color: vec4f, size: f32, ink: vec4f) -> vec4f {
    let dot = step(0.5, fract(p.x / size)) * step(0.5, fract(p.y / size));
    return mix(color, ink * color.a, 0.2 * dot);
}
"""


def registration(box):
    box.anchor_u.linear([(0, .5), (8, .6)])
    box.anchor_v.linear([(0, 1), (8, .75)])
    box.offset_x.linear([(0, 1), (8, -2)])
    box.offset_y.linear([(0, 2), (8, -1)])


def transform(item):
    item.transform(at=(2, 4), rotation=5, pivot=(4, 8), scale=(1, .9),
                   skew_x=-5, opacity=.9, blend_mode="normal")
    for track in (item.x, item.y, item.rotation, item.pivot_x, item.pivot_y, item.skew_x):
        track.linear([(0, 0), (8, 4)])
    for track in (item.scale_x, item.scale_y, item.opacity):
        track.linear([(0, 1), (8, .85)])
    item.blend_mode.hold([(0, "normal"), (4, "multiply"), (8, "screen")])


def shapes():
    page = n.Scene(200, 160, fps=24)
    tray = page.group()
    transform(tray)
    tray.blur(.5)
    card = tray.rect(at=(42, 60), width=60, height=40, radius=6, corners=(1, 2, 3, 4),
                     anchor=(.5, 1), offset=(1, 2), fill=SKY)
    card.width.linear([(0, 60), (8, 65)])
    card.height.linear([(0, 40), (8, 56)])
    card.radius.linear([(0, 6), (8, 8)])
    card.top_left_radius.linear([(0, 1), (8, 4)])
    card.top_right_radius.linear([(0, 2), (8, 0)])
    card.bottom_right_radius.linear([(0, 3), (8, 5)])
    card.bottom_left_radius.linear([(0, 4), (8, 2)])
    dot = tray.circle(at=(98, 60), r=15, anchor=(.5, 1), offset=(1, 2), fill=SKY)
    dot.r.linear([(0, 15), (8, 20)])
    oval = tray.ellipse(at=(150, 60), rx=28, ry=14, anchor=(.5, 1), offset=(1, 2), fill=SKY)
    oval.rx.linear([(0, 28), (8, 20)])
    oval.ry.linear([(0, 14), (8, 24)])
    for box in (card, dot, oval):
        registration(box)

    a, b = [(6, 107), (36, 70), (63, 100)], [(6, 105), (38, 80), (68, 105)]
    flag = tray.polygon(a, fill=INK)
    flag.points.linear([(0, a), (8, b)])
    transform(flag)
    ridge = tray.polyline(a)
    ridge.points.hold([(0, a), (4, b)])
    ridge.stroke(SKY, width=3)
    mark = tray.line((12, 122), (74, 122))
    mark.stroke(INK, width=3)
    mark.x1.linear([(0, 12), (8, 15)])
    mark.y1.linear([(0, 122), (8, 130)])
    mark.x2.linear([(0, 74), (8, 59)])
    mark.y2.linear([(0, 122), (8, 112)])

    cut = tray.boolean("subtraction", fill=INK)
    cut.circle(at=(103, 103), r=21)
    cut.rect(at=(120, 105), width=34, height=30)
    cut.operation.hold([(0, "subtraction"), (4, "intersection"), (8, "union"), (12, "exclusion")])
    outer = "M145 75h32v40h-32z"
    hole = outer + " m6 6h20v28h-20z"
    tag = tray.path(hole, fill=INK, fill_rule="evenodd")
    tag.d.linear([(0, hole), (8, outer + " m6 6h20v16h-20z")])
    tag.fill_rule.hold([(0, "evenodd"), (10, "nonzero")])
    edge = card.stroke(INK, width=3, align="outside", cap="round", join="bevel", miter_limit=3)
    edge.miter_limit.linear([(0, 3), (8, 6)])
    edge.align.hold([(0, "outside"), (4, "inside"), (8, "center")])
    edge.cap.hold([(0, "round"), (4, "square"), (8, "butt")])
    edge.join.hold([(0, "bevel"), (4, "round"), (8, "miter")])
    return page.freeze().ncf()


def paints():
    page = n.Scene(200, 120, fps=24, background="white")
    base = paint.gradient("linear", RAMP, start=(-40, 0), end=(40, 0), center=(0, 0), r=50)
    tile = page.rect(at=(50, 60), width=80, height=84,
                     fill=[base, paint.solid("#CC334466", blend_mode="screen")])
    ramp, tint = tile.paints
    ramp.type.hold([(0, "linear"), (8, "radial"), (16, "sweep")])
    ramp.units.hold([(0, "userSpaceOnUse"), (16, "userSpaceOnUse")])
    ramp.x1.linear([(0, -40), (8, -30)])
    ramp.y1.linear([(0, 0), (8, -20)])
    ramp.x2.linear([(0, 40), (8, 30)])
    ramp.y2.linear([(0, 0), (8, 20)])
    ramp.cx.linear([(8, 0), (16, 4)])
    ramp.cy.linear([(8, 0), (16, -6)])
    ramp.r.linear([(8, 50), (16, 30)])
    ramp.stops[1].offset.linear([(0, .5), (16, .8)])
    ramp.stops[1].color.linear([(0, SKY), (16, "red")])
    tint.blend_mode.hold([(0, "screen"), (8, "multiply"), (16, "normal")])
    emblem = page.circle(at=(148, 60), r=40, fill=paint.image("./tip.svg", fit="xMidYMid slice"))
    emblem.paints[0].fit.hold([(0, "xMidYMid slice"), (16, "xMidYMid slice")])
    return page.freeze().ncf()


def diamond():
    # Vary the two local radii independently while keeping the stops fixed.
    page = n.Scene(100, 100, fps=24)
    gem = page.rect(at=(50, 50), width=80, height=80, fill=paint.diamond((0, 0), (40, 32), RAMP))
    gem.paints[0].rx.linear([(0, 40), (8, 32)])
    gem.paints[0].ry.linear([(0, 32), (8, 40)])
    return page.freeze().ncf()


def brushes():
    page = n.Scene(240, 160, fps=24)
    rail = page.line((20, 40), (220, 40)).stroke(INK, width=20, start=0, end=1)
    brush = rail.brush("./tip.svg", type="stretch", slice=(3, 5),
                       widths=(.5, 1, .5), positions=(0, .4, 1))
    rail.end.linear([(0, .25), (16, 1)])
    brush.type.hold([(0, "stretch"), (8, "stretch-progressive")])
    brush.slice.hold([(0, (3, 5)), (12, 5)])
    brush.widths.hold([(0, (.5, 1, .5)), (12, (1, .5, 1))])
    brush.positions.hold([(0, (0, .4, 1)), (12, (0, .6, 1))])

    trail = page.path("M20 105Q120 65 220 130").stroke(SKY, width=14)
    tip = trail.brush("./tip.svg", type="scatter", spacing=30, phase=5, seed=17,
                      orient="auto", overlap="max", size_variation=.1, angle_variation=10)
    tip.spacing.linear([(0, 30), (16, 22)])
    tip.phase.linear([(0, 5), (16, 40)])
    tip.seed.hold([(0, 17), (8, 3)])
    tip.orient.hold([(0, "auto"), (8, "none")])
    tip.overlap.hold([(0, "max"), (8, "accumulate")])
    tip.size_variation.linear([(0, .1), (16, .25)])
    tip.angle_variation.linear([(0, 10), (16, 25)])
    return page.freeze().ncf()


def effects():
    page = n.Scene(160, 90, fps=24, background="white")
    tile = page.rect(at=(80, 45), width=110, height=60, fill=SKY)
    box = tile.box_shadow(INK, dx=1, dy=2, sigma=3, spread=1, inset=False)
    box.inset.hold([(0, False), (12, True)])
    box.spread.linear([(0, 1), (8, 3)])
    tile.blur(1).sigma.linear([(0, 1), (8, 2)])
    drop = tile.drop_shadow(INK, dx=1, dy=2, sigma=3)
    inner = tile.inner_shadow(INK, dx=1, dy=2, sigma=3)
    for shadow in (box, drop, inner):
        shadow.color.linear([(0, INK), (8, "#12345677")])
        shadow.dx.linear([(0, 1), (8, -3)])
        shadow.dy.linear([(0, 2), (8, 4)])
        shadow.sigma.linear([(0, 3), (8, 1)])
    tile.backdrop_blur(2)
    grain = tile.shader("./grain.wgsl", size=2, ink=INK)
    grain.size.linear([(0, 2), (8, 4)])
    page.camera("view").shader("./grain.wgsl", size=3, ink="#12345677")
    return page.freeze().ncf()


def graphics():
    return {
        "shapes.nothing": shapes(),
        "paints.nothing": paints(),
        "diamond.nothing": diamond(),
        "brushes.nothing": brushes(),
        "effects.nothing": effects(),
        "tip.svg": TIP,
        "grain.wgsl": GRAIN,
    }
