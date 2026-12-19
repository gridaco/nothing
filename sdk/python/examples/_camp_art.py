"""Two views from the same campsite. Original vector artwork for Nothing (CC0)."""

from math import sin, tau

import nothing as n


def _sway(track, base, distance, phase, cycles=1):
    # A 42-frame cycle keeps the flames and ripples in step across the two views.
    frames = sorted([*range(0, 53, 3), 11, 53])
    track.linear([(f, base + distance * sin(phase + tau * cycles * (f % 42) / 42))
                  for f in frames], fill="freeze")


def _pine(parent, x, y, size, ink):
    tree = parent.group(at=(x, y), scale=(size, size))
    tree.path("M-9 0 L0 -380 L9 0 Z", fill=ink)
    tree.path("M0 -425 Q-10 -372 -43 -328 L-23 -332 Q-40 -287 -68 -266 L-36 -271 "
              "Q-63 -223 -91 -202 L-45 -211 Q-70 -153 -110 -133 L-56 -140 "
              "Q-89 -85 -124 -61 Q0 -79 118 -57 Q83 -93 55 -139 L98 -129 "
              "Q64 -175 43 -215 L80 -205 Q47 -250 36 -275 L62 -267 "
              "Q30 -314 22 -338 L41 -330 Q15 -366 0 -425 Z", fill=ink)


def _landscape(scene, night):
    haze = "#347CFF08" if night else "#FFEA920A"
    for y in range(360, 710, 7):
        scene.rect(at=(640, y), width=1290, height=720, fill=haze)
    if night:
        for i in range(96):
            scene.circle(at=(i*613 % 1280, i*i*31 % 281), r=1 + i % 3 / 2, fill="#DBFAFFBF")
        for i, point in enumerate([(299, 68), (581, 133), (666, 43), (946, 194), (1044, 86)]):
            star = scene.group(at=point)
            star.path("M0 -11 Q1 -1 8 0 Q1 1 0 11 Q-1 1 -8 0 Q-1 -1 0 -11 Z", fill="white")
            _sway(star.opacity, 0.7, 0.3, i, 2)
    else:
        flock = scene.group()
        flock.x.linear([(0, 435), (53, 627)], fill="freeze")
        for i, point in enumerate([(0, 85), (56, 64), (115, 94)]):
            bird = flock.group(at=point)
            for side in (-1, 1):
                wing = bird.group(scale=(side, 1))
                wing.path("M0 0 Q7 -6 17 -5").stroke("#542A51FF", width=4, cap="round")
                _sway(wing.rotation, 0, side*22, i, 3)
    light = scene.group(at=(840, 148))
    for r in range(80, 220, 10):
        light.circle(at=(0, 0), r=r, fill="#71EBFF06" if night else "#FFEA750C")
    if night:
        light.path("M20 -55 C-78 -73 -78 73 20 55 Q47 47 55 18 C-11 50 -35 -36 20 -55 Z", fill="white")
    else:
        light.circle(at=(0, 0), r=78, fill="#FFFFCBFF")

    # Mirror the range about the far shore, foreshortened in the water.
    for scale in (1, -0.64):
        shore = scene.group(at=(0, 357), scale=(1, scale))
        shore.path("M0 -168 L215 -88 L387 -218 L578 -63 L716 -115 L878 -51 "
                   "L1105 -203 L1300 -60 L1300 0 L0 0 Z", fill="#4257AEFF" if night else "#EF8284FF")
        shore.path("M60 0 L312 -139 L350 -130 L467 -252 L525 -186 L556 -180 "
                   "L803 0 Z", fill="#28377DFF" if night else "#A65B80FF")
        snow = "#73B9EEFF" if night else "#FFF1C7FF"
        shore.path("M467 -252 L525 -186 L556 -180 L634 -123 L530 -154 L503 -148 "
                   "L464 -207 L420 -179 Z", fill=snow)
        shore.path("M1105 -203 L1154 -167 L1107 -173 L1080 -145 L1074 -158 L1015 -143 Z", fill=snow)
        shore.path("M0 -76 L330 -111 L480 -52 L554 -70 L759 -6 L932 -62 L999 -70 "
                   "L1300 -156 L1300 0 L0 0 Z", fill="#16295DFF" if night else "#604976FF")
        ink = "#111C4CFF" if night else "#36405EFF"
        for i in range(72):
            x = 227 + i*13 + 3*sin(i)
            _pine(shore, x, 0, (0.12 + i*i % 29 / 220) * (0.16 + abs(x - 814) / 535), ink)
        shore.rect(at=(640, -4), width=1280, height=8, fill=ink)
    scene.rect(at=(640, 537), width=1280, height=360, fill="#0D2E7CBD" if night else "#FF926B88")
    for i in range(21):
        ripple = scene.group(at=(840, 365 + 6*i))
        _sway(ripple.x, 840 + i*79 % 113 - 56, 13, i*2)
        ripple.rect(at=(0, 0), width=18 + i*43 % 99, height=4, radius=2,
                    fill="#AFEBFFCF" if night else "#FFF8AEFF")
    for i in range(47):
        scene.rect(at=(i*439 % 1280, 362 + i*47 % 174), width=17 + i % 7*8,
                   height=3, radius=2, fill="#FFFBDC69")


def _camp(scene, night):
    pole = "#371D38FF" if night else "#411E37FF"
    scene.path("M141 565 L655 614 L546 645 L104 616 Z", fill="#25163979")
    for x, y, stake in [(289, 345, 83), (486, 308, 721)]:
        scene.path(f"M{x} {y} L{stake} 588").stroke("#FFE5A7FF", width=3)
        scene.path(f"M{stake+4} 595 L{stake-7} 574").stroke(pole, width=7, cap="round")
    scene.path("M289 345 L486 308 L319 614 L141 565 Z", fill="#F26226FF" if night else "#F47B31FF")
    scene.path("M344 335 L457 313 L295 607 L188 578 Z", fill="#FF9523FF" if night else "#FFA625FF")
    scene.path("M486 308 L655 614 L314 614 Z", fill="#FFDC50FF" if night else "#FFBF2CFF")
    scene.path("M486 363 Q451 490 382 521 L401 614 L571 614 L590 521 Q521 490 486 363 Z",
               fill="#FFFBD5FF" if night else pole)
    if night:
        for r in range(30, 180, 4):
            scene.circle(at=(818, 594), r=r, fill="#FF722103")
        scene.path("M484 364 L488 364 L488 440 L506 459 L498 459 L503 489 L469 489 "
                   "L474 459 L466 459 L484 440 Z", fill="#FC9F37FF")
        scene.rect(at=(486, 472), width=17, height=21, radius=3, fill="white")
    for side in (-1, 1):
        flap = scene.group(at=(486, 363), scale=(side, 1))
        flap.path("M0 0 Q35 127 104 158 L85 251 L132 251 L101 158 Z", fill="#FF9034FF")
        flap.path("M0 0 Q35 127 104 158 L85 251 L120 251 L93 158 Z", fill="#FFF078FF")
        flap.path("M82 152 L101 158").stroke(pole, width=6, cap="round")
    for x, dx in [(311, 19), (661, -19)]:
        scene.path(f"M{x} 617 L{486+dx} 279").stroke(pole, width=10, cap="round")
    scene.path("M141 565 L314 614 L655 614").stroke(pole, width=10, join="round")

    ground = scene.group(at=(818, 635), scale=(1, 0.24))
    for r in range(100, 219, 5):
        ground.circle(at=(0, 0), r=r, fill="#FF6A2907")
    ground.circle(at=(0, 17), r=98, fill="#301235A6")
    for angle in (-12, 12):
        log = scene.group(at=(818, 629), rotation=angle)
        log.rect(at=(0, 0), width=122, height=20, radius=8, fill="#401D31FF")
        log.circle(at=(54, 0), r=9, fill="#C35938FF")
    for i, (size, color) in enumerate([(1, "#FF5522FF"), (0.7, "#FFAE1AFF"), (0.4, "#FFF999FF")]):
        flame = scene.group(at=(817, 623), scale=(size, size))
        _sway(flame.scale_y, size, size*0.16, i, 4)
        _sway(flame.rotation, 0, 6, i, 3)
        flame.path("M-41 -72 Q-38 -40 -19 -45 Q2 -63 -6 -116 Q34 -85 21 -52 "
                   "Q33 -53 40 -69 C70 26 -77 26 -41 -72 Z", fill=color)


def drawing(*, night=False):
    scene = n.Scene(1280, 720, fps=24, background="#120F46FF" if night else "#EA5362FF")
    _landscape(scene, night)
    for x, size in [(0, 1.47), (252, 0.76), (147, 1.22), (1096, 0.69), (1270, 1.32)]:
        _pine(scene, x, 532, size, "#0B1440FF" if night else "#23405AFF")
    scene.path("M0 452 Q350 460 612 530 Q819 567 982 525 L1280 474 L1280 730 L0 730 Z",
               fill="#111337FF" if night else "#713C58FF")
    scene.path("M39 555 Q282 456 621 557 Q970 551 1160 639 Q544 747 39 555 Z",
               fill="#F5653F37" if night else "#CA6158FF")
    _camp(scene, night)
    near = "#080D26FF" if night else "#1D203CFF"
    for x, size in [(34, 1.8), (1186, 1.36), (1316, 1.78)]:
        _pine(scene, x, 617, size, near)
    scene.path("M0 595 Q136 633 385 730 L799 730 Q1013 688 1280 566 L1280 730 L0 730 Z", fill=near)
    for x, y in [(88, 635), (218, 688), (275, 710), (978, 697), (1118, 659), (1256, 604)]:
        scene.group(at=(x, y)).path("M-36 22 Q-32 -23 -55 -48 Q-24 -46 -9 -23 Q-10 -61 17 -79 "
                                    "Q7 -52 13 -34 Q33 -54 60 -50 Q31 -17 36 22 Z", fill=near)
    if night:
        for i, point in enumerate([(167, 438), (218, 340), (699, 485), (985, 556), (1097, 437)]):
            bug = scene.group(at=point)
            _sway(bug.x, point[0], 20, i + 2)
            _sway(bug.y, point[1], 14, i)
            _sway(bug.opacity, 0.6, 0.4, i*3, 2)
            bug.circle(at=(0, 0), r=12, fill="#D2FF692E")
            bug.circle(at=(0, 0), r=4, fill="#E2FF85FF")
    return scene.freeze()
