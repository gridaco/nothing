"""A little sunrise in a field of daisies. Original vector artwork for Nothing (CC0)."""

import nothing as n

CREAM = "#FFF3CBFF"
INK = "#233D3BFF"


def daisy(scene, x, y, scale, color, tilt):
    stem = scene.group(at=(x, y), scale=(scale, scale))
    stem.rotation.linear([(0, tilt), (32, tilt+9), (64, tilt-4), (96, tilt)])
    stem.rect(at=(0, -10), width=8, height=158, fill=INK)
    stem.path("M0 -12 Q-47 -15 -43 -52 Q0 -51 0 -12", fill="#168A62FF")
    stem.path("M0 -24 Q7 -68 47 -63 Q40 -25 0 -24", fill="#168A62FF")
    flower = stem.group(at=(0, -95))
    for angle in range(0, 360, 60):
        flower.group(rotation=angle).circle(at=(0, -24), r=17, fill=color)
    flower.circle(at=(0, 0), r=15, fill="#FFA11AFF")


def backdrop():
    scene = n.Scene(1280, 720, fps=24, background="#91DFE4FF")
    for x, y, drift in [(116, 140, 83), (1090, 87, 68), (954, 244, -56)]:
        cloud = scene.group(at=(x, y))
        cloud.x.linear([(0, x), (96, x+drift)])
        cloud.rect(at=(0, 0), width=212, height=33, radius=16, fill=CREAM)
        for dx, r in [(-45, 29), (0, 52), (50, 23)]:
            cloud.circle(at=(dx, -5), r=r, fill=CREAM)

    sun = scene.group(at=(640, 334))
    sun.y.linear([(0, 334), (8, 283), (18, 219), (26, 194), (36, 199),
                  (65, 189), (96, 200)])
    rays = sun.group()
    rays.rotation.linear([(0, -13), (96, 24)])
    for angle in range(0, 360, 20):
        rays.group(rotation=angle).rect(at=(0, -165), width=18, height=41,
                                        radius=9, fill="#FF9522FF")
    sun.circle(at=(0, 0), r=127, fill="#FFBE22FF")
    for side in (-1, 1):
        eye = sun.group(at=(side*45, -8))
        eye.scale_y.linear([(0, .1), (11, .1), (15, 1), (48, 1), (50, .1),
                            (53, .1), (56, 1)], fill="freeze")
        eye.rect(at=(0, 0), width=16, height=35, radius=8, fill=INK)
        sun.rect(at=(side*73, 19), width=40, height=21, radius=10, fill="#FF7955FF")
    sun.path("M-27 20 C-23 58 23 58 27 20").stroke(INK, width=9, cap="round")

    for d, color in [
        ("M0 246 Q450 272 926 596 L0 636Z", "#66BD82FF"),
        ("M1280 216 Q942 230 502 531 L1280 592Z", "#219975FF"),
        ("M0 342 Q354 285 654 480 L0 642Z", "#90CA48FF"),
        ("M1280 318 Q828 296 616 513 L1280 581Z", "#C2DE58FF"),
        ("M0 450 Q122 393 253 414 Q434 335 611 377 Q852 340 1040 401 "
         "Q1160 366 1280 421 L1280 721 L0 721 Z", CREAM),
        ("M0 641 Q143 599 381 664 Q552 708 770 685 Q1119 603 1280 649 L1280 721 L0 721 Z", "#ABD853FF"),
        ("M0 645 Q222 654 470 722 L0 722 Z", "#219975FF"),
        ("M1280 624 Q1057 642 876 722 L1280 722 Z", "#219975FF"),
    ]:
        scene.path(d, fill=color)

    for x, y, scale, color, tilt in [
        (79, 703, .97, "#FF7270FF", -6), (175, 714, .68, CREAM, 15),
        (292, 732, .82, "#FF9C30FF", -13), (1005, 735, .64, CREAM, 7),
        (1120, 714, 1.02, "#FF7982FF", 14), (1220, 690, .70, CREAM, -11),
    ]:
        daisy(scene, x, y, scale, color, tilt)
    return scene
