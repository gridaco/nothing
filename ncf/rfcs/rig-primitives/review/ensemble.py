"""Compose the four trials in a single shot. Generate controls from the review inputs."""
import argparse
from pathlib import Path
import re
from xml.etree import ElementTree as ET


def combined(source):
    root = ET.fromstring(source)
    stage = root.find("group[@id='stage']")
    shadow = stage.find("shape[@blend-mode='multiply'][@translate-x='0']")
    track = shadow.find("animate[@attributeName='translate-x']")
    assert len(track.findall("key")) == 26
    # Retain the ellipse, the fixed contact offset and the opacity corrections.
    shadow.remove(track)
    follower = ET.fromstring('<group pivot-x="300"><follow target="foot-L" axis="x"/></group>')
    stage.insert(list(stage).index(shadow), follower)
    stage.remove(shadow)
    follower.append(shadow)
    # The mark inside the button points toward the hand until the lamp lights.
    button = stage.find("group[@translate-x='953']/group")
    lamp = button.find("group[@id='light']")
    pointer = ET.fromstring("""
      <group>
        <aim target="hand-R"/>
        <shape>
          <path d="M27 0 L-12 -15 L-4 0 L-12 15 Z"/>
          <fill><paint><solid color="#FFF7E5FF"/></paint></fill>
        </shape>
      </group>""")
    button.insert(list(button).index(lamp), pointer)
    return ET.tostring(root, encoding="unicode")


def main(out):
    fade = (out / "actions/fade.nothing").read_text()
    (out / "actions/signal.nothing").write_text(combined(fade))
    (out / "actions/ensemble.nothing").write_text("""<scene width="1440" height="1080" frame-rate="24">
  <sequence href="signal.nothing" begin="0f" dur="288f" source-start="0s"/>
  <sequence href="signal.nothing" begin="0f" dur="288f" source-start="0s" translate-x="720">
    <performance inputs="reach.delay=6f"/>
  </sequence>
</scene>
""")
    # Known wrong variants isolate a missing reach, identical acting and a fixed pointer.
    pair = (out / "performers/arcade-pair.nothing").read_text()
    neutral = re.sub(r'<performance [^>]+/>', '', pair)
    (out / "performers/neutral.nothing").write_text(neutral)
    aim = (out / "helpers/aim.nothing").read_text()
    assert aim.count('<aim target="ball"') == 1
    (out / "helpers/fixed.nothing").write_text(aim.replace('<aim target="ball"', '<aim target="ball" mix="0"'))
    # Independent reference edits. Compare the source bytes before replay.
    inputs = re.findall('inputs="([^"]+)"', pair)
    assert len(inputs) == 2
    swapped = re.sub('inputs="[^"]+"', lambda _: f'inputs="{inputs.pop()}"', pair)
    (out / "performers/swapped.nothing").write_text(swapped)
    case = Path(__file__).resolve().parents[3] / "conformance/performances/03-helpers.nothing"
    y_only = case.read_text().replace('axis="x"', 'axis="y"')
    half = y_only.replace('<aim target="ball"', '<aim target="ball" mix="0.5"')
    (out / "helpers/half.nothing").write_text(half)
    for name, ref in [("fade", "actions/fade-late"), ("arcade-pair", "performers/swapped"),
                      ("03-helpers", "helpers/half")]:
        copy = out / f"replica/{name}.nothing"
        if copy.exists():
            assert copy.read_bytes() == (out / f"{ref}.nothing").read_bytes(), name
            print(name, "matched the independent edit")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    main(parser.parse_args().out)
