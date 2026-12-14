"""Build the independent wink and shared hair edit for the Arcade review."""

import argparse
from copy import deepcopy
from pathlib import Path
import shutil
from xml.etree import ElementTree as ET

SOURCE = Path(__file__).resolve().parents[1]
PAIR = """<scene width="1920" height="920" frame-rate="24">
  <sequence href="arcade.nothing" begin="0f" dur="96f" source-start="0s">
    <performance inputs="wink=0@35f,1@38f,1@39f,0@43f,0@62f,1@65f,1@70f,0@73f"/>
  </sequence>
  <sequence href="arcade.nothing" begin="0f" dur="96f" source-start="0s" translate-x="960">
    <performance inputs="look=0@8f,-1@15f,-1@28f,0@34f,0@57f,-1@62f,-1@76f,0@83f"/>
  </sequence>
</scene>"""


def split_eyes(root):
    # The painter supplied one texture for both eyes on each layer. Keep
    # all its rest points and targets. The transparent gap at x = 480
    # lets us divide its triangles into two independently animated sets.
    group = root.find("group")
    wink = deepcopy(group.find('morph[@id="blink"]'))
    wink.set("id", "wink")
    group.insert(0, wink)
    for warp in root.iter("warp"):
        for mesh in list(warp.findall("mesh")):
            if mesh.find('morph-target[@morph="blink"]') is None:
                continue
            right = deepcopy(mesh)
            if mesh.get("id"):
                right.set("id", mesh.get("id") + "-right")
            for target in right.findall('morph-target[@morph="blink"]'):
                target.set("morph", "wink")
            xs = [float(p.split(",")[0]) + float(mesh.get("x")) for p in mesh.get("points").split()]
            indices = list(map(int, mesh.get("triangles").split()))
            halves = [[], []]
            for i in range(0, len(indices), 3):
                triangle = indices[i : i + 3]
                center = sum(xs[j] for j in triangle) / 3
                halves[center > 480].extend(triangle)
            for half, owner in zip(halves, (mesh, right)):
                assert half, mesh.get("href")
                owner.set("triangles", " ".join(map(str, half)))
            warp.insert(list(warp).index(mesh) + 1, right)
    # Both irises, shines and eyelid shades share the combined coverage.
    for clip in root.findall('.//clip[@by="eye-whites"]'):
        clip.set("by", "eye-whites eye-whites-right")


def change_buns(root):
    for side in ("left", "right"):
        mesh = root.find(f'.//mesh[@href="art/bun-{side}.png"]')
        mesh.set("id", "bun-" + side)
    # One held edit in the shared source. The paint follows the deformed
    # bun silhouettes and stays behind the bangs and hair clips.
    head = root.find('.//group[@pivot-x="480"]')
    tint = ET.fromstring(
        """
      <shape order="4" opacity="0" blend-mode="multiply">
        <clip by="bun-left bun-right"/>
        <rect width="960" height="920" anchor-u="0" anchor-v="0"/>
        <fill><paint><solid color="#FF815CFF"/></paint></fill>
        <animate attributeName="opacity" fill="freeze">
          <key frame="0" value="0" ease="hold"/>
          <key frame="48" value="0.92"/>
        </animate>
      </shape>"""
    )
    head.insert(list(head).index(head.find("warp")) + 1, tint)


def generate(out):
    root = ET.parse(SOURCE / "arcade.nothing").getroot()
    split_eyes(root)
    change_buns(root)
    out.mkdir(exist_ok=True, parents=True)
    shutil.copytree(SOURCE / "art", out / "art", dirs_exist_ok=True)
    for scene, name in [(root, "arcade.nothing"), (ET.fromstring(PAIR), "arcade-pair.nothing")]:
        ET.indent(scene, space="  ")
        ET.ElementTree(scene).write(out / name, encoding="unicode")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("out", type=Path)
    generate(parser.parse_args().out)
