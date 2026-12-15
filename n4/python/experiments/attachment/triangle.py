"""The 20 px texture and the independently calculated example from RFC 0015."""

from pathlib import Path
from shutil import copyfile

HOST = ("fabric", (3, 6))
FOLLOWER = ("charm", (1, 1))
CONTENT = "charm"
FRAMES = [0, 5, 10, 5, 0, 10]
TEXTURE = Path(__file__).resolve().parents[4] / "ncf/conformance/painted-meshes/half.png"

START = """<scene width="24" height="24" frame-rate="24">
  <group translate-x="6" translate-y="5">
    <morph id="lean" min="0" max="1">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="linear"/>
        <key frame="10" value="1"/>
      </animate>
    </morph>
    <mesh id="fabric" opacity="0.42" href="half.png" points="0,0 12,0 0,12" triangles="0 1 2">
      <morph-target morph="lean" points="0,0 12,0 0,12"/>
    </mesh>
    <mesh id="charm" href="half.png" x="2" y="5" points="0,0 3,0 0,3" triangles="0 1 2">
      <animate attributeName="opacity" fill="freeze">
        <key frame="0" value="0.8" ease="linear"/>
        <key frame="10" value="0.9"/>
      </animate>
    </mesh>
  </group>
</scene>
"""


def edit(text):
    return (text.replace('morph="lean" points="0,0 12,0 0,12"', 'morph="lean" points="0,0 12,0 -3,8"')
            .replace('value="0.9"', 'value="1"')
            .replace('<mesh id="charm"', '<!-- Keep this key brighter. -->\n    <mesh id="charm"'))


def write(directory):
    directory.mkdir(parents=True, exist_ok=True)
    copyfile(TEXTURE, directory / "half.png")
    stale = edit(START)
    # The last corner carries half the weight, so translate by half (-3, -4).
    reference = stale.replace('    <!--', '''    <group id="pin">
      <morph-target morph="lean" translate-x="-1.5" translate-y="-2"/>
    <!--''').replace('  </group>', '    </group>\n  </group>')
    # Next edit moves the same vertex by (+2, -2) from rest.
    second = reference.replace("12,0 -3,8", "12,0 2,10").replace(
        'translate-x="-1.5" translate-y="-2"', 'translate-x="1" translate-y="-1"')
    for name, text in [('start', START), ('shared', stale), ('reference', reference),
                       ('second-reference', second)]:
        (directory / (name + '.nothing')).write_text(text, encoding='utf-8')
