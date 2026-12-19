"""RALLY. An editable 12-second launch spot in widescreen and portrait."""

from argparse import ArgumentParser
from math import pi
from pathlib import Path

import nothing as n
from nothing.edit import Composition, Shot

W, H, FPS = 1920, 1080, 60
MILK, BLUE, RED, INK = "#FFF9E9FF", "#2027E7FF", "#FF4816FF", "#121117FF"
FONT = "Helvetica Neue"
# Optical dimensions for this poster, measured on the Mac at size 180.
WIDTH = {"SERVE": 466, "SPIN": 336, "SMASH": 522, "RALLY": 458}
CENTER = {"SERVE": 0, "SPIN": 2, "SMASH": 2, "RALLY": -5}


def stage(paper, vertical=False):
    width, height = (H, W) if vertical else (W, H)
    return n.Scene(width, height, fps=FPS, background=paper)


def poster(scene, vertical):
    """In the tall version, extend the paper above and below the original design."""
    if vertical:
        return scene.group(at=(0, (W-H*H/W)/2), scale=(H/W, H/W))
    return scene


def keys(track, *points):
    track.linear(list(points), fill="freeze")


def zoom(layer, *points):
    for track in layer.scale_x, layer.scale_y:
        keys(track, *points)


def type_at(parent, word, center, width, height, color):
    """A single editable word, scaled around the optical center of the caps."""
    g = parent.group(at=center, scale=(width / WIDTH[word], height / 129))
    g.text(word, at=(CENTER[word], 64.5), font=FONT, size=180, weight=900,
           anchor="middle", fill=color)
    return g


def ball(parent, radius, color=RED):
    g = parent.group()
    g.circle(at=(0, 0), r=radius, fill=color)
    return g


def ready(vertical):
    scene = stage(MILK, vertical)
    page = poster(scene, vertical)
    if vertical:
        # Print the question above and below the ball's lane.
        for y, sign in [(-415, -1), (1440, 1)]:
            block = page.group(at=(960, y), scale=(3.12, 4.92))
            text = block.text("READY?", at=(0, 65), font=FONT, size=180, weight=900,
                              fill=RED, anchor="middle")
            keys(block.x, (0, 960+sign*680), (8, 960+sign*135), (16, 960), (90, 960),
                 (99, 960-sign*65), (111, 960+sign*1435))
            text.size.linear([(16, 180), (20, 158), (30, 180), (55, 180), (59, 158), (69, 180)])
    # Each letter gives way as the ball hits its edge. Baselines stay fixed.
    for i, (letter, x, top) in enumerate(zip(
            "READY?", (225, 517, 814, 1132, 1431, 1717),
            (129, 129, 129, 129, 129, 131), strict=True)):
        sx = 3.03
        stretch = 612 / top
        letterbox = page.group(at=(x, 902), scale=(sx, stretch))
        letterbox.text(letter, at=((-2, -2, 0, -1, 0, 0)[i], 0), font=FONT,
                       weight=900, size=180, fill=BLUE, anchor="middle")
        hit = (20, 16, 20, 55, 59, 91)[i]
        depth = 112 if i in (1, 3) else 33
        keys(letterbox.scale_y, (hit, stretch), (hit+3, (612-depth)/top),
             (hit+8, (612+depth*.39)/top), (hit+13, (612-depth*.12)/top),
             (hit+19, stretch))

    # After two bounces the ball becomes the missing dot under the question mark.
    page.rect(at=(1717, 820), width=270, height=282, fill=MILK)
    for x in [72, 1848]:
        page.rect(at=(x, 980), width=7, height=48, fill=BLUE)
    line = page.rect(at=(72, 980), width=4, height=7, anchor=(0, .5), fill=BLUE)
    keys(line.width, (0, 4), (16, 445), (55, 1060), (91, 1645), (99, 1776))
    b = ball(page, 79)
    keys(b.x, (0, 118), (16, 517), (20, 539), (55, 1132), (59, 1143),
         (86, 1703), (91, 1717), (100, 1717), (110, 1190), (119, 960))
    keys(b.y, (0, 83), (5, 96), (10, 135), (16, 212), (19, 345), (21, 298),
         (24, 162), (29, 110), (36, 81), (42, 90), (50, 139), (55, 212),
         (58, 345), (60, 298), (63, 161), (68, 91), (72, 87), (76, 131),
         (80, 236), (85, 435), (91, 821), (96, 807), (100, 821),
         (110, 600), (119, 540))
    for track, squash in [(b.scale_x, 1.27), (b.scale_y, .72)]:
        keys(track, (16, 1), (19, squash), (23, 1), (55, 1), (58, squash), (62, 1),
             (89, 1), (92, squash), (96, 1), (100, 1), (105, 1.35),
             (110, 3.9), (115, 10), (119, 26 if vertical else 15))
    return scene.freeze()


def serve(vertical):
    # Give one word several in-points. Each exposes one horizontal strip.
    width, frame, rows, height = (H, W, 6, 100) if vertical else (W, H, 12, 70)
    duration = 120
    repeats = 3 if vertical else 1
    top = (frame - rows*height*repeats) // 2
    band = n.Scene(width, height, fps=FPS)
    title = band.group()
    type_at(title, "SERVE", (width//2, top+rows*height//2), width*.925, rows*height-56, MILK)
    title.y.hold([(i*duration, -top-i*height) for i in range(rows)], fill="freeze")

    comp = Composition(width, frame, fps=FPS)
    comp.place(Shot("orange", stage(RED, vertical).freeze(), frames=duration),
               start=0, duration=duration)
    word = Shot("serve", band.freeze(), frames=rows*duration)
    for i in range(rows*repeats):
        a = round(i*1.35) if not vertical else i
        b = 77 + a
        x = -width if i % 2 == 0 else width
        strip = comp.place(word, start=0, duration=duration, at=(x, top+i*height),
                           source_start=(i % rows)*duration)
        keys(strip.x, (a, x), (a+6, x*.40), (a+12, x*.088), (a+18, -x*.009),
             (a+23, 0), (b, 0), (b+9, -76), (b+16, 360), (b+23, width))

    # A blue ball sweeps across the type, then fills the next shot.
    overlay = n.Scene(width, frame, fps=FPS)
    toss = ball(poster(overlay, vertical), 90, BLUE)
    keys(toss.x, (0, -100), (68, -100), (89, 706), (104, 1430), (112, 1593), (119, 960))
    keys(toss.y, (0, 851), (68, 851), (81, 797), (89, 812), (96, 694), (110, 295), (119, 540))
    zoom(toss, (88, 1), (91, .84), (94, 1), (106, 1.03), (111, 2.1),
         (115, 6), (119, 23 if vertical else 13))
    comp.place(Shot("toss", overlay.freeze(), frames=duration), start=0, duration=duration)
    return comp.files()


def orbit(parent, radius, count, height, color, dot):
    """Typeset SPIN along a circle. One beat of space follows each word."""
    ring = parent.group()
    step = 360 / count
    for i in range(count):
        for glyph, center, width in (("S", .125, .161), ("P", .354, .160),
                                     ("I", .520, .062), ("N", .690, .166)):
            theta = step*(i+center-.46)
            spoke = ring.group(rotation=theta)
            w = 2*pi*radius*width/count
            face = spoke.group(at=(0, -radius),
                               scale=(w / {"S": 88, "P": 88, "I": 34, "N": 90}[glyph], height/129))
            face.text(glyph, at=(0, 64), size=180, font=FONT, weight=900,
                      anchor="middle", fill=color)
        ring.group(rotation=step*(i+.456)).circle(at=(0, -radius), r=height*.194, fill=dot)
    return ring


def spin(vertical):
    scene = stage(BLUE, vertical)
    wheel = scene.group(at=(540, 960) if vertical else (960, 540))
    zoom(wheel, (0, .02), (5, .09), (13, .61), (20, 1.19), (28, 1.01), (37, 1.05),
         (102, .95), (118, .88), (128, 1.08), (138, 1.85), (145, 3.13), (149, 4.4))
    outer = orbit(wheel, 844, 7, 362, RED, MILK)
    inner = orbit(wheel, 459, 5, 224, MILK, RED)
    keys(outer.rotation, (0, 122), (14, 49), (31, 3), (46, -14), (99, -53),
         (118, -72), (135, -132), (149, -226))
    keys(inner.rotation, (0, -175), (12, -84), (25, -40), (42, -12), (98, 38),
         (120, 68), (139, 163), (149, 243))
    wheel.circle(at=(0, 0), r=300, fill=INK)
    hub = wheel.group()
    keys(hub.opacity, (136, 1), (142, 0))
    keys(hub.rotation, (0, 145), (15, 58), (32, 8), (43, -6), (55, -2),
         (104, 2), (117, -9), (128, 12), (149, 201))
    zoom(hub, (0, 1), (107, 1), (120, 1.05), (132, .57), (142, .01))
    type_at(hub, "SPIN", (0, 0), 480, 183, MILK)
    return scene.freeze()


def smash(vertical):
    scene = stage(INK, vertical)
    page = poster(scene, vertical)
    if vertical:
        page = page.group(at=(0, -540), scale=(1, 2))
    # The word flattens on impact, leaving a stack of prints as it recoils.
    deck = page.group(at=(960, 840))
    keys(deck.rotation, (28, 0), (36, 0), (46, -7), (59, -9), (78, -7),
         (99, -6), (112, -1), (119, 0))
    keys(deck.y, (30, 840), (34, 915), (50, 938), (70, 913), (95, 910),
         (106, 765), (119, -920 if vertical else -678))
    for j in range(12, -1, -1):
        layer = deck.group()
        keys(layer.y, (34, 0), (49, 6*j), (68, 25*j), (96, 19*j), (114, 39*j))
        keys(layer.x, (34, 0), (49, -5*j), (72, -13*j), (95, -7*j), (119, 6*j))
        keys(layer.scale_y, (0, .12), (11, .82), (20, 1), (30, 1), (34, .18),
             (41, 1.09), (48, 1.45), (59, 1.28), (71, 1.32), (96, 1.31), (116, 2.3))
        color = MILK if j == 0 else RED if j % 2 else INK
        type_at(layer, "SMASH", (0, -255), 1690, 500, color)
    # Short angular marks expand away from the point of contact.
    for i in range(19):
        spoke = page.group(at=(960, 696), rotation=(i-9)*9.75)
        shard = spoke.group(opacity=0)
        keys(shard.y, (32, -90), (42, -430-(i%5)*57), (57, -915-(i%3)*75))
        keys(shard.scale_y, (32, .01), (39, 1), (56, .01))
        shard.opacity.hold([(32, 1), (56, 0)], fill="freeze")
        shard.path("M-11 -90 L14 -90 L0 96 Z", fill=RED if i%3 else MILK)
    punch = ball(page.group(scale=(1, .5)) if vertical else page, 114)
    if vertical:
        keys(punch.y, (0, -810), (10, -420), (22, 120), (30, 545), (34, 1590),
             (39, 320), (46, -810))
    else:
        keys(punch.y, (0, -142), (10, -46), (22, 96), (30, 215), (34, 772),
             (39, 211), (46, -220))
    keys(punch.x, (0, 960), (31, 960), (34, 962), (46, 1431))
    keys(punch.scale_x, (30, 1), (34, 2.1), (38, 1))
    keys(punch.scale_y, (30, 1), (34, .45), (38, 1))
    return scene.freeze()


def lockup(vertical):
    paper = stage(MILK, vertical)
    scene = poster(paper, vertical)
    mark = scene.group(at=(-768, -535), scale=(1.8, 1.8)) if vertical else scene
    # Two backhands. The ball settles between them as part of the club mark.
    rackets = mark.group(at=(960, 185), opacity=0)
    rackets.opacity.hold([(0, 0), (40, 1)], fill="freeze")
    zoom(rackets, (0, .001), (39, .001), (44, .30), (51, 1.13), (62, .96), (71, 1))
    for side, t in ((1, 55), (-1, 92)):
        paddle = rackets.group(at=(side*116, 0), rotation=-side*36)
        keys(paddle.rotation, (t-5, -side*36), (t+2, -side*58),
             (t+10, -side*29), (t+23, -side*36))
        paddle.rect(at=(0, 97), width=42, height=111, radius=7, fill=BLUE)
        paddle.group(scale=(.89, 1)).circle(at=(0, 0), r=88, fill=BLUE)
        paddle.rect(at=(0, 73), width=114, height=7, fill=MILK)
    b = ball(mark, 36)
    keys(b.x, (0, 1400), (36, 1400), (55, 1026), (92, 897), (103, 949), (112, 960))
    entry = -416 if vertical else -70
    keys(b.y, (0, entry), (36, entry), (46, -12), (55, 91), (63, 59), (72, 49), (80, 53),
         (87, 70), (92, 93), (100, 72), (108, 77), (115, 81))

    # All the flyers pass except the one at center.
    wall = scene.group(at=(0, -405), scale=(1, 1.75)) if vertical else scene
    lines = 6 if vertical else 3
    for i in range(-lines, lines+1):
        row = wall.group(at=(960, 540))
        if i:
            sign = 1 if i % 2 else -1
            keys(row.x, (0, 960-sign*(1450+110*abs(i))), (11, 960-sign*280), (21, 960),
                 (24+abs(i)*3, 960+sign*90), (45+abs(i)*3, 960+sign*2400))
            type_at(row, "RALLY", (0, i*180), 1780, 161, BLUE if i%2 else RED)
        else:
            keys(row.x, (0, 2400), (11, 1275), (20, 960))
            keys(row.y, (22, 540), (36, 542), (51, 569), (65, 561))
            keys(row.scale_x, (22, 1), (39, .76), (51, .84), (65, .82))
            keys(row.scale_y, (22, 1), (33, 1.01), (46, 2.94),
                 (53, 2.45), (62, 2.67), (74, 2.62))
            type_at(row, "RALLY", (0, 0), 2000 if vertical else 1780, 161, BLUE)

    footer = scene.group(at=(-384, -55), scale=(1.4, 1.4)) if vertical else scene
    info = footer.group(opacity=0)
    keys(info.opacity, (52, 0), (63, 1))
    keys(info.y, (52, 40), (72, 0))
    info.text("TABLE TENNIS CLUB", at=(960, 877), font=FONT, size=82, weight=900,
              anchor="middle", fill=BLUE)
    label = info.text("", at=(960, 966), font=FONT, size=45, weight=700,
                      anchor="middle", fill=INK)
    label.value.hold([(66, "SEOUL"), (76, "SEOUL   /"), (85, "SEOUL   /   NOW"),
                      (92, "SEOUL   /   NOW OPEN")], fill="freeze")
    label.size.linear([(92, 45), (98, 51), (108, 45)])
    return paper.freeze()


def build(folder, *, sound=False, vertical=False):
    folder = Path(folder)
    folder.mkdir(parents=True)
    for stem, shot in [("ready", ready), ("spin", spin), ("smash", smash)]:
        (folder / f"{stem}.nothing").write_bytes(shot(vertical).ncf())
    for name, payload in serve(vertical).items():
        (folder / name).write_bytes(payload)

    # Film frame 630 and the project cover share the same title drawing.
    width, height = (H, W) if vertical else (W, H)
    cover = Composition(width, height, fps=FPS)
    card = Shot("rally", lockup(vertical), frames=210)
    cover.place(card, start=0, duration=1, source_start=120)
    files = cover.files()
    (folder / "rally.nothing").write_bytes(files["rally.nothing"])
    (folder / "thumbnail.nothing").write_bytes(files["main.nothing"])

    rows = ["#timeline 0.9", f"composition fps {FPS}/1 size {width}x{height}"]
    if sound:
        from effects import render

        render(str(folder / "effects.wav"))
    for start, end, stem, cue in [(0, 120, "ready", "Ready"), (120, 240, "main", "Serve"),
                                  (240, 390, "spin", "Spin"), (390, 510, "smash", "Smash"),
                                  (510, 720, "rally", "Rally")]:
        rows.append(f'marker {stem} at {start}f "{cue}"')
        rows.append(f"[{start},{end}) V1 {stem}.nothing")
        if sound and start == 0:
            rows.append("[0,720) A1 effects.wav")
    (folder / "composition.timeline").write_text("\n".join(rows) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    parser.add_argument("--sound", action="store_true", help="add paddle contacts and air sounds")
    parser.add_argument("--vertical", action="store_true", help="restage for a 9:16 screen")
    args = parser.parse_args()
    build(args.folder, sound=args.sound, vertical=args.vertical)
