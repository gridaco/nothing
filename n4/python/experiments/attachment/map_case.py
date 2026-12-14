"""Pierce a ticket over a harbor on a folded map. No SDK or fonts required.

The map, ticket and scene are original artwork created for this repository's
attachment experiment and dedicated to the public domain under CC0-1.0.
The SVG strings below are the complete sources of the two test textures.
"""

from pathlib import Path


HOST = ("coast", (320, 160))
FOLLOWER = ("ticket", (24, 32))
CONTENT = "pin"
FRAMES = [0, 5, 10, 15, 20, 10, 0, 20]


_SCENE = """<scene width="608" height="400" frame-rate="24" background="#133B45FF">
  <group>
    <animate attributeName="translate-x" fill="freeze">
      <key frame="0" value="8" ease="linear"/>
      <key frame="20" value="-8"/>
    </animate>
    <morph id="fold" min="0" max="1">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="linear"/>
        <key frame="10" value="1"/>
      </animate>
    </morph>
    <morph id="lift" min="0" max="1">
      <animate attributeName="weight" fill="freeze">
        <key frame="0" value="0" ease="linear"/>
        <key frame="10" value="0" ease="linear"/>
        <key frame="20" value="1"/>
      </animate>
    </morph>
    <mesh id="coast" href="coast.svg" x="48" y="40"
          points="0,0 256,0 512,0 0,320 256,320 512,320" triangles="0 1 4 0 4 3 1 2 5 1 5 4">
      <morph-target morph="fold" points="0,0 256,0 512,0 0,320 256,320 512,320"/>
    </mesh>
    <group id="pin">
      <mesh id="ticket" href="ticket.svg" x="344" y="168" order="1"
            points="0,0 160,0 160,64 0,64" triangles="0 1 2 0 2 3">
        <morph-target morph="lift" points="0,0 160,0 160,64 0,64"/>
      </mesh>
    </group>
  </group>
</scene>
"""


def edit(text: str) -> str:
    """Two artists change one target vertex each on opposite sides of the pin."""
    return text.replace('morph="fold" points="0,0 256,0', 'morph="fold" points="0,0 176,32').replace(
        'morph="lift" points="0,0', 'morph="lift" points="16,-24')


# Both edited corners carry half the weight at their image points.
# The shared pan cancels. The ticket displacement has the opposite sign.
_REFERENCE = """    <group id="pin">
      <morph-target morph="fold" translate-x="-40" translate-y="16"/>
      <morph-target morph="lift" translate-x="-8" translate-y="12"/>"""


def write(directory: Path):
    directory.mkdir(parents=True, exist_ok=True)
    stale = edit(_SCENE)
    reference = stale.replace('    <group id="pin">', _REFERENCE)
    second = reference.replace("176,32", "208,16").replace(
        'translate-x="-40" translate-y="16"', 'translate-x="-24" translate-y="8"')
    for name, source in (("coast.svg", _MAP), ("ticket.svg", _TICKET),
                         ("start.nothing", _SCENE), ("shared.nothing", stale),
                         ("second-reference.nothing", second),
                         ("reference.nothing", reference)):
        (directory / name).write_bytes(source.encode())


_MAP = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 512 320">
  <rect width="512" height="320" fill="#fff1c7"/>
  <path fill="#91d6cc" d="M12 12H500V308H12Z"/>
  <path fill="#f8e2a7" stroke="#fff8db" stroke-width="4"
        d="M10 10H281Q242 43 276 77T336 138L312 172Q290 172 287 206L224 185L212 222Q199 250 229 270L221 310H10Z
           M455 309L400 280L380 249L412 225L439 230L501 187V309ZM383 74L411 37L440 67L427 97L407 110Z"/>
  <path fill="#93b988" d="M12 12H152Q184 59 147 84Q113 102 139 134L101 157L56 130L12 158Z
                       M203 33L236 12H270Q243 50 260 70L221 83L194 64Z
                       M15 253L87 240Q141 233 144 308H15ZM403 247L435 231L498 194V271L454 287Z"/>
  <g fill="none" stroke="#fff9df" stroke-width="5">
    <path d="M164 12Q201 117 133 168T68 308M12 181Q86 127 149 170T300 141M194 308Q174 242 224 177L273 91M90 12L70 135L118 193L177 221L213 213"/>
    <path stroke-width="2" d="M12 240L76 205L143 217L187 142L240 97L235 12M12 90L164 204L255 174M46 12L38 306M12 269L159 270L195 240"/>
  </g>
  <g fill="#3c7c64">
    <path d="M41 79L57 53L73 79ZM68 79L90 43L112 79ZM85 96L100 75L115 96Z"/>
    <path d="M43 272L57 249L71 272ZM65 272L77 253L89 272Z"/>
  </g>
  <path fill="none" stroke="#fff1c7" stroke-width="2.5"
        d="M308 267q6 -5 12 0t12 0t12 0M319 278q6 -5 12 0t12 0M348 58q6 -5 12 0t12 0M461 119q6 -5 12 0t12 0"/>
  <g fill="#153946">
    <path d="M469 36L479 74L469 67L459 74Z"/><path fill="#fff8db" d="M469 36V67L459 74Z"/>
    <path d="M32 281H102V286H32ZM32 278H34V290H32ZM100 278H102V290H100Z"/>
  </g>
  <path d="M12 12H256V308H12Z" fill="#4b493a" opacity=".09"/>
  <path d="M256 8V312" stroke="#fff9db" stroke-width="3"/>
  <path d="M87 209C95 142 170 168 184 119S237 81 257 111S254 185 320 160"
        fill="none" stroke="#d54a29" stroke-width="4" stroke-linecap="round" stroke-dasharray="6 9"/>
  <g fill="#153946" stroke="#fff9db" stroke-width="3">
    <circle cx="87" cy="209" r="8"/><circle cx="184" cy="119" r="6"/>
    <circle cx="320" cy="160" r="8"/>
  </g>
</svg>
"""

_TICKET = """<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 64">
  <path fill="#ff5635" stroke="#b53825" stroke-width="2" fill-rule="evenodd"
        d="M4 32L20 5H114a5 5 0 0 0 10 0H155V59H124a5 5 0 0 0 -10 0H20Z
           M14 32a10 10 0 1 0 20 0a10 10 0 1 0 -20 0"/>
  <circle cx="24" cy="32" r="12" fill="none" stroke="#fff8d9" stroke-width="4"/>
  <path d="M119 14V52" stroke="#ffe4c0" stroke-width="2" stroke-dasharray="3 3"/>
  <g fill="#fff8d9">
    <path d="M48 24Q49 14 59 14Q70 14 70 24V40Q69 50 59 50Q48 50 48 40ZM55 24V40Q55 44 59 44Q63 44 63 40V24Q63 20 59 20Q55 20 55 24Z" fill-rule="evenodd"/>
    <path d="M77 15H100V20L88 49H80L92 21H77Z"/>
    <path d="M129 18H131V46H129ZM134 18H138V46H134ZM141 18H142V46H141ZM144 18H147V46H144Z"/>
  </g>
</svg>
"""
