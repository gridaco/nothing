"""Original artwork for postcard.py, drawn entirely with libnothing."""

INK = "#291C51FF"
CREAM = "#FFF1B1FF"
MINT = "#66E998FF"


def garden(page):
    page.circle(at=(640, 2640), r=2060, fill="#12504EFF")
    for x, y, size in [
        (95, 208, 16), (421, 98, 22), (854, 152, 18), (1143, 76, 12),
        (1192, 279, 26), (468, 411, 14), (780, 493, 20), (118, 490, 9),
    ]:
        star = page.group(at=(x, y))
        star.rotation.linear([(0, 0), (95, 135)], fill="freeze")
        for angle in (0, 90):
            arm = star.group(rotation=angle, scale=(0.19, 1))
            arm.circle(at=(0, 0), r=size, fill=CREAM)
        page.circle(at=(x + 36, y + 22), r=4, fill="#B4B6FFFF")


def plant(page, x, height, color, drop, bloom, wink):
    start, landed = drop
    lift, open_at = bloom
    soil = page.group(at=(x, 608))
    shadow = soil.group(scale=(0.3, 0.13))
    shadow.circle(at=(0, 10), r=100, fill="#082844FF")
    shadow.scale_x.linear([(start, 0.3), (start + 12, 1), (landed, 0.8)], fill="freeze")

    # The stalk grows from the ground. Its tip carries the face.
    stalk = soil.group(scale=(1, 0.001))
    stalk.rect(at=(0, 0), anchor=(0.5, 1), width=21, height=height, fill=MINT)
    for side, y in [(-1, -78), (1, -46)]:
        leaf = stalk.group(at=(side * 52, y), rotation=-35 * side, scale=(1, 0.5))
        leaf.circle(at=(0, 0), r=66, fill=MINT)

    tip = soil.group()
    growth = [(lift, 0.001), (lift + 9, 1.08), (lift + 14, 0.97), (open_at, 1)]
    stalk.scale_y.linear(growth, fill="freeze")
    tip.y.linear([(f, -height * s) for f, s in growth], fill="freeze")

    head = tip.group(at=(0, -446))
    head.y.linear([
        (start, -446), (start + 4, -396), (start + 8, -248), (start + 12, 0),
        (start + 15, -72), (start + 17, -83), (start + 19, -72), (landed, 0),
    ], fill="freeze")
    head.scale_y.linear([
        (start, 1), (start + 10, 1.14), (start + 12, 0.74),
        (start + 15, 1), (landed, 1), (lift + 9, 1.15), (open_at, 1),
    ], fill="freeze")

    petals = head.group(scale=(0.01, 0.01))
    for angle in range(0, 360, 36):
        petal = petals.group(rotation=angle)
        petal.circle(at=(0, -110), r=51, fill=color)
    for axis in (petals.scale_x, petals.scale_y):
        axis.linear([(lift, 0.01), (lift + 12, 1.1), (open_at, 1)], fill="freeze")
    petals.rotation.linear([(lift, 0), (open_at, 72), (95, 105)], fill="freeze")

    head.circle(at=(0, 0), r=72, fill=CREAM)
    head.circle(at=(0, 11), r=21, fill=INK)
    head.rect(at=(0, 3), width=45, height=27, fill=CREAM)
    for side in (-1, 1):
        head.circle(at=(side * 47, 12), r=10, fill="#FF8673FF")
        eye = head.group(at=(side * 21, -12))
        eye.rect(at=(0, 0), width=13, height=25, radius=6, fill=INK)
        if side == 1:
            eye.scale_x.linear([(wink.start, 1), (wink.start + 3, 1.8), (wink.end, 1)],
                               fill="freeze")
            eye.scale_y.linear([
                (wink.start, 1), (wink.start + 2, 0.18),
                (wink.end - 2, 0.18), (wink.end, 1),
            ], fill="freeze")
