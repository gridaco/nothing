"""Original packaging, lettering and fruit for Pop. Artwork CC0."""

from math import sin, tau
from random import Random

from nothing import paint


CREAM = "#FFF9D9FF"
INK = "#172D26FF"
SILVER = [(0, "#314760FF"), (.08, "#9FACB6FF"), (.22, "white"), (.4, "#B8C7C9FF"),
          (.63, "#738699FF"), (.8, "#DAE2E4FF"), (.92, "white"), (1, "#658393FF")]
YUZU = ("#9E2333FF", "#EF361AFF", "#FF7712FF", "#FFAC21FF", "#FFE348FF")
LIME = ("#005C4BFF", "#0B983DFF", "#68C929FF", "#ACEE25FF", "#F4FA71FF")

# Single-line capitals for the small print, each on a 10 x 14 grid.
LETTERS = {
    "A": "M0 14L5 0L10 14M2 9H8", "G": "M10 3C7 -3 0 0 0 7S7 16 10 12V8H6",
    "E": "M10 0H0V14H10M0 7H8", "I": "M5 0V14", "K": "M0 0V14M10 0L0 8M4 5L10 14",
    "L": "M0 0V14H10", "M": "M0 14V0L5 8L10 0V14", "N": "M0 14V0L10 14V0",
    "P": "M0 14V0H6C11 0 11 8 6 8H0", "R": "M0 14V0H6C11 0 11 8 6 8H0M5 8L10 14",
    "S": "M10 2C7 -2 0 0 0 4C0 8 10 6 10 10S3 16 0 12",
    "U": "M0 0V9C0 16 10 16 10 9V0", "Y": "M0 0L5 7L10 0M5 7V14",
    "Z": "M0 0H10L0 14H10",
}


def words(g, copy, size, gap, color):
    left = -(len(copy)-1)*gap/2 - 5
    for i, char in enumerate(copy):
        glyph = g.path(LETTERS[char])
        glyph.transform(at=((left + i*gap)*size, -7*size), scale=(size, size))
        glyph.stroke(color, width=2.8, cap="round", join="round")


def logo(can, colors):
    # A pinched counter and a round O. Keep all three counters clear.
    p = ("M0 3H49C86 3 105 17 105 56C105 96 84 111 48 111H43V159H0Z"
         "M43 37V77H47C59 77 63 70 63 56C63 42 59 37 47 37Z")
    o = ("M109 81C109 24 127 -6 169 -6S229 24 229 81S211 168 169 168S109 138 109 81Z"
         "M154 81C154 116 157 132 169 132S184 116 184 81S181 30 169 30S154 46 154 81Z")
    label = can.group(at=(0, -86), rotation=-9, scale=(.96, .96))
    label.transform(skew_x=-8)
    for y, fill in ((-68, colors[0]), (-81, CREAM)):
        line = label.group(at=(-169, y))
        line.path(p + o, fill=fill, fill_rule="evenodd")
        line.path(p, fill=fill, fill_rule="evenodd").transform(at=(233, 0))


def leaf(g, x, y, size, angle):
    blade = g.group(at=(x, y), scale=(size, size), rotation=angle)
    blade.path("M0 0Q36 -95 170 -48Q100 49 0 0Z",
               fill=paint.linear((3, 0), (136, -77), [(0, "#00512DFF"), (1, "#8BDD2AFF")]))
    blade.path("M0 0Q36 -95 170 -48Q85 -48 0 0Z", fill="#ACFA3B85")
    blade.path("M6 -2Q73 -44 151 -47Q84 -36 6 -2Z", fill="#CEFF85CC")
    for i in range(3):
        blade.path("M0 0q13 10 36 9Q14 14 0 0Z", fill="#CEFF8559").transform(
            at=(42+25*i, -20-8*i))
    return blade


def fruit(g, colors, *, face=False):
    dark, red, orange, gold, yellow = colors
    g.circle(at=(0, 8), r=138, fill=red)
    g.circle(at=(0, 0), r=138, fill=paint.linear((-90, -110), (80, 110), [(0, yellow), (1, orange)]))
    g.circle(at=(0, 0), r=125, fill=CREAM)
    pulp = paint.radial((0, 0), 118, [(0, yellow), (.73, gold), (1, orange)])
    for i in range(9):
        wedge = g.group(rotation=40*i)
        wedge.path("M-4 -21L-33 -102Q-35 -109 -26 -112Q0 -120 26 -112"
                   "Q35 -109 33 -102L4 -21Q0 -11 -4 -21Z", fill=pulp)
        wedge.path("M-12 -99Q-7 -114 0 -108L-3 -53Z M9 -94Q19 -110 21 -98L6 -62Z",
                   fill="#FFFFB240")
        wedge.path("M-25 -104Q-29 -90 -7 -53Z", fill="#FFFFAF86")
        wedge.ellipse(at=(15, -102), rx=5, ry=3, fill="#FFFCE09A")
        wedge.ellipse(at=(21, -128), rx=3, ry=1.7, fill="#FFFFFFAD")
    g.path("M-112 -46A121 121 0 0 1 -45 -112").stroke("white", width=5, cap="round")
    if face:
        for x in (-37, 37):
            eye = g.ellipse(at=(x, -12), rx=9, ry=19, fill=INK)
            if x > 0:
                eye.ry.linear([(58, 19), (60, 4), (63, 4), (66, 19)])
                eye.rx.linear([(58, 9), (60, 17), (63, 17), (66, 9)])
        g.path("M-40 29C-22 67 23 67 40 29").stroke(INK, width=10, cap="round")
        leaf(g, -8, -119, .75, -11)
        leaf(g, -8, -119, .55, -126)


def rim(g, y, width):
    flat = g.group(at=(0, y), scale=(width/160, 1))
    flat.ellipse(at=(0, 3), rx=160, ry=22, fill="#445566FF")
    flat.path("M-160 -10H160V0C160 29 -160 29 -160 0Z", fill=paint.linear((-160, 0), (160, 0), SILVER))
    flat.path("M-160 -7C-160 19 160 19 160 -7").stroke("#F5FFFFFF", width=1.8)


def can(g, *, lime):
    colors = LIME if lime else YUZU
    dark, red, orange, gold, yellow = colors
    rim(g, 354, 160)
    skin = paint.linear((-190, 0), (190, 0), [
        (0, dark), (.04, red), (.12, orange), (.22, gold), (.45, orange),
        (.66, red), (.92, dark), (1, orange)])
    shine = paint.linear((-190, 0), (190, 0), [
        (0, "#FFFFDD00"), (.48, "#FFFFDD00"), (.55, "#FFFFDD6D"), (.59, "#FFFFDD00"), (1, "#FFFFDD00")],
        blend_mode="screen")
    body = g.path("M-149 -344C-149 -327 -191 -312 -191 -274L-191 283"
                  "C-191 321 -165 323 -158 345C-140 371 140 371 158 345"
                  "C165 323 191 321 191 283V-274C191 -312 149 -327 149 -344Z",
                  fill=[skin, shine])
    body.inner_shadow("#852B272F", dy=-12, sigma=12)
    # Sweep a reflection across the lacquer without moving the label.
    band = body.paints[1]
    band.x1.linear([(28, -445), (58, 45), (90, 45), (106, -445)], fill="freeze")
    band.x2.linear([(28, -65), (58, 425), (90, 425), (106, -65)], fill="freeze")
    g.path("M-186 -293Q-173 -311 -149 -342H149Q173 -311 186 -293Q0 -266 -186 -293Z", fill="#2D020C18")
    g.path("M-183 -282Q-175 -303 -141 -321Q-156 -301 -157 -268V229Q-167 176 -166 51L-169 -253Z",
           fill="#FFFFED54")
    g.path("M-145 -267V-136M-144 48V247M174 -207V99").stroke("#FFFFDF56", width=3, cap="round")
    g.path("M-190 291Q-174 356 158 331L180 311Q-6 339 -190 291Z", fill="#51083422")
    g.path("M-185 306Q-70 340 122 328Q-64 350 -178 317Z", fill="#FFFEB32D")
    rim(g, -334, 157)
    g.ellipse(at=(0, -344), rx=154, ry=20, fill="#F2F5FDFF")
    g.ellipse(at=(0, -344), rx=145, ry=17, fill=paint.linear((-134, 0), (141, 0), SILVER))
    g.ellipse(at=(4, -343), rx=132, ry=13, fill="#617281FF")
    g.ellipse(at=(0, -341), rx=124, ry=11, fill="#B0C1C9FF")
    g.ellipse(at=(2, -339), rx=49, ry=7, fill="#314451FF")
    g.ellipse(at=(-24, -347), rx=34, ry=6).stroke("#F9FFFEFF", width=6)
    words(g.group(at=(-2, -224)), "LIME" if lime else "YUZU", 2.35, 22, CREAM)
    logo(g, colors)
    fruit(g.group(at=(0, 133), scale=(.68, .68), rotation=-6), colors, face=True)
    words(g.group(at=(0, 273)), "SPARKLING", 1.08, 21, CREAM)

    # Small specular reflections on beads of condensation.
    rng = Random(499)
    for _ in range(92):
        x, y = rng.randrange(-182, 183), rng.randrange(-278, 304)
        if (abs(x) < 122 or -185 < y < 44) and -250 < y < 289:
            continue
        r = rng.uniform(1.5, 7)
        g.circle(at=(x, y+1), r=r, fill="#4C190A4F")
        g.circle(at=(x, y), r=r, fill=paint.radial((r*.5, r*.6), r*1.2, [(0, "#FFFFD3DB"), (1, "#FFE89408")]))
        g.circle(at=(x-r*.35, y-r*.4), r=r*.29, fill="white")


def studio(page):
    glow = paint.radial((-34, -87), 740, [(0, "#F6FFD9FF"), (.46, "#74F4DBFF"), (1, "#00AEBDFF")])
    page.rect(at=(540, 540), width=1080, height=1080, fill=glow)
    shadow = page.ellipse(at=(534, 941), rx=212, ry=32, fill="#007A8EB5")
    shadow.blur(22)
    shadow.rx.linear([(0, 170), (18, 215), (52, 160), (80, 208), (120, 170)])
    rng = Random(309)
    for i in range(32):
        x, y = rng.randrange(14, 1066), rng.randrange(25, 1250)
        r = rng.uniform(4, 20)
        bubble = page.group(at=(x, y))
        bubble.circle(at=(0, 0), r=r, fill="#B3FFF51B").stroke("#EEFFFC90", width=1.6)
        bubble.circle(at=(-.33*r, -.48*r), r=.18*r, fill="white")
        speed = rng.uniform(2, 5)
        bubble.y.linear([(f, y-speed*f) for f in (0, 120)])
        bubble.x.linear([(f, x+20*sin(i+tau*f/120)) for f in range(0, 121, 10)])
