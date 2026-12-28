"""Typeset the animated transform reference from the lessons it actually plays."""

import argparse
from pathlib import Path
from textwrap import dedent, indent
from xml.sax.saxutils import escape


ROOT = Path(__file__).resolve().parent
CHAPTER_FRAMES = 240
WHITE = "#F5F7FAFF"
BLUE = "#659CFFFF"
GRAY = "#B6C0CEFF"

# Each entry supplies the title, what changes, and a result to look for.
CHAPTERS = [
    ("place", "Move in parent space",
     "Move the entire plate right, then down. Its bolt and slot travel with it.",
     "The two axes have separate keys. Y holds at 109 while X moves from 130 to 374."),
    ("turn", "Turn about the center",
     "Give the plate a quarter turn. The blue pin stays at the center.",
     "A plain rectangle is centered on local (0, 0). Positive rotation turns clockwise on screen."),
    ("angles", "Choose the long or short turn",
     "Start both pointers at 350°. Give one a target of 370° and the other a target of 10°.",
     "The pointers finish together. The first travels +20° and the second travels −340°."),
    ("mount", "Use the edge as a hinge",
     "Apply the same angle to two plates. The blue pins show where each one is mounted.",
     "Both shapes turn about local (0, 0). The rectangle’s registration chooses which part lies on that point."),
    ("register", "Choose which edge stays put",
     "Give both plates the same width keys. Mount one through its center and one at its left edge.",
     "The top plate gains 66 units at each end. The bottom plate extends all 132 units to the right."),
    ("resize", "Keep the left edge fixed",
     "Keep the rectangle centered on its origin. To extend just its right edge, move the origin as it grows.",
     "Width grows by 120 and X moves by 60. The left edge stays at 160 throughout the resize."),
    ("round", "Register by height",
     "Pin the circle and ellipse at their tops. Change the circle’s radius and the ellipse’s vertical radius.",
     "Both top edges stay at Y = 97. The circle grows wider and deeper. The ellipse keeps its width."),
    ("offset", "Slide the contour",
     "Offset the rectangle inside the shape. Watch which details follow its outline.",
     "The black slot follows the right edge. The blue dot is an ordinary child at the shape’s local origin."),
    ("registration-track", "Put the mount outside the plate",
     "Double both widths. The upper gap grows from a quarter to half the plate’s current width.",
     "At the finish, the top gap is 96 units. The bottom offset keeps exactly 24 units of clearance."),
    ("coordinates", "Locate a path and a label",
     "Rotate the box, triangle and type as one drawing. Each defines its own relation to the blue origin.",
     "The box straddles zero. The triangle starts there. The text ends there on its baseline."),
    ("pivot", "Turn about a hinge",
     "Choose a pivot in the plate’s local coordinates. The blue ring marks the hinge.",
     "The pivot is 76 units right and 12 up from the origin. The solid blue dot orbits that pin."),
    ("pivot-track", "Animate the pivot",
     "Hold a half-turn and move its pivot. The plate moves while its rotation stays at 180°.",
     "Move the ring 80 units right. At this angle the plate’s center travels 160."),
    ("scale", "Stretch along local axes",
     "Scale the assembled plate. Follow the round blue insert as the plate widens and flattens.",
     "The X factor reaches 1.75 and Y reaches 0.6. The child circle stretches into an ellipse."),
    ("reflect", "Pass through zero",
     "Take horizontal scale from one to zero to minus one. The blue tail identifies the same end.",
     "The arrow disappears while X is zero. It returns facing left as the scale becomes negative."),
    ("skew", "Shear before rotating",
     "Increase horizontal shear on a plate already turned 90°. Follow the blue crossbar.",
     "At 45° of local shear, each extra unit of local Y adds one to X before the quarter-turn."),
    ("compose", "Read a combined transform",
     "Follow one blue point through scale, shear and rotation about a single hinge.",
     "At 90°, local (36, 22) lands at (242, 228). Changing the order would move that point elsewhere."),
    ("hierarchy", "Spin while orbiting",
     "Rotate the arm about its bearing. Give the spindle a second rotation in the arm’s coordinates.",
     "The arm turns −90° and the spindle turns +180° locally. Its final orientation on screen is +90°."),
    ("vertices", "Pin to a vertex or to bounds",
     "Step the elbow through three positions. The dot tracks its vertex and the ring tracks the bounds center.",
     "Only the middle vertex moves. The endpoints still define the same box, so the ring stays put."),
    ("attach", "Follow a contour",
     "Slide the blue pointer along the rail. Its local axes turn with the tangent through the elbow.",
     "A constant local Y offset keeps the pointer beside the rail as its direction changes."),
    ("instance", "Place the same scene twice",
     "Both placements play the same part. The tilted copy starts two seconds into its source.",
     "Edit the part to change both plates. Edit one placement’s angle or in-point to change just that use."),
    ("opacity", "Fade a whole assembly",
     "Fade the two circles as a group on the left. Fade each circle separately on the right.",
     "At half opacity, fading the two pieces separately leaves a brighter patch where they overlap."),
    ("camera", "Frame the scene",
     "Cut from the wide view to a detail, then roll the camera. The plate stays fixed in scene space.",
     "The close view magnifies by 1.5. At +90° of camera roll the blue bolt appears above the center."),
    ("plane", "Tilt a plane in depth",
     "Spatial trial. Turn a front-facing plate sideways and compare the heights of its two vertical edges.",
     "At 60° of yaw the near edge appears taller. The blue strip identifies that side throughout the turn."),
]


def excerpt(path):
    """Keep the source indentation inside each fragment. Mark gaps in print."""
    source = path.read_text().splitlines()
    spans = []
    start = None
    for index, line in enumerate(source):
        if line.strip() == "<!-- excerpt -->" and start is None:
            start = index + 1
        elif line.strip() == "<!-- /excerpt -->" and start is not None:
            spans.append((start, index))
            start = None
        elif line.strip() in ("<!-- excerpt -->", "<!-- /excerpt -->"):
            raise ValueError(f"{path}: misplaced excerpt marker on line {index + 1}")
    if not spans or start is not None:
        raise ValueError(f"{path}: expected a complete source excerpt")
    # Preserve shared nesting depth across fragments to show ownership.
    fragments = ["\n".join(source[a:b]) for a, b in spans]
    lines = dedent("\n\n".join(fragments)).splitlines()
    if len(lines) > 12 or max(map(len, lines)) > 58:
        raise ValueError(f"{path}: excerpt exceeds the page")
    return [line if line else "⋯" for line in lines]


def label(x, y, value, *, size=20, color=WHITE, mono=False, bold=False):
    font = "Menlo" if mono else "Helvetica Neue"
    weight = ' font-weight="700"' if bold else ""
    return (f'<shape><text x="{x}" y="{y}" font-family="{font}" font-size="{size}"'
            f'{weight}>{escape(value)}</text>'
            f'<fill><paint><solid color="{color}"/></paint></fill></shape>')


def chapter_page(number, entry):
    key, title, description, observation = entry
    source = f"lessons/{key}.nothing"
    body = [
        label(56, 54, "NCF  /  Transform reference", mono=True, size=19),
        '<shape><path d="M56 79H1224 M594 242V606 M56 636H1224"/>'
        '<stroke stroke-width="1"><paint><solid color="#455365FF"/></paint></stroke></shape>',
        label(1113, 54, f"{number:02} / {len(CHAPTERS):02}", mono=True, size=19, color=BLUE),
        label(54, 154, title, size=54, bold=True),
        label(57, 201, description, size=23, color=GRAY),
        label(620, 258, source, size=18, mono=True, color=BLUE),
    ]
    # Short lines also reduce first-frame text layout at the cut.
    for row, line in enumerate(excerpt(ROOT / source)):
        body.append(label(620, 303 + row * 27, line, mono=True, size=17))
    body.append(label(57, 680, observation, size=21))
    # Keep all static type together so Nothing can cache it throughout the shot.
    body.append(f'<sequence href="../{source}" begin="0f" dur="{CHAPTER_FRAMES}f"'
                ' source-start="0s" translate-x="52" translate-y="273"/>')
    return ('<scene width="1280" height="720" frame-rate="24" background="#000000FF">\n'
            '  <!-- Generated by build.py from the editable lesson. -->\n'
            + indent("\n".join(body), "  ") + "\n</scene>\n")


def outputs():
    pages = {}
    timeline = ["#timeline 0.9", "composition fps 24/1 size 1280x720"]
    clips = []
    for i, entry in enumerate(CHAPTERS):
        key, title, _, _ = entry
        start = i * CHAPTER_FRAMES
        path = f"pages/{key}.nothing"
        pages[path] = chapter_page(i + 1, entry)
        timeline.append(f'marker {key} at {start}f "{title}"')
        clips.append(f"[{start},{start + CHAPTER_FRAMES}) V1 {path}")
    return {**pages, "composition.timeline": "\n".join(timeline + clips) + "\n"}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="report stale generated pages")
    args = parser.parse_args()
    for name, content in outputs().items():
        path = ROOT / name
        if path.exists() and path.read_text() == content:
            continue
        if args.check:
            parser.exit(1, f"{name} needs rebuilding with {Path(__file__).name}\n")
        path.parent.mkdir(exist_ok=True)
        temp = path.with_suffix(path.suffix + ".tmp")
        temp.write_text(content)
        temp.replace(path)
