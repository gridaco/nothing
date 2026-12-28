"""Generate a minimal CJK IME witness face, CC0-1.0."""
from pathlib import Path
from runpy import run_path

source = Path(__file__)
grid = run_path(str(source.with_name("NothingGridSans.ttf.py")))
# Original strokes following the Grid Sans pen grid. The intermediate
# Hangul and kana have distinct outlines so tests can distinguish preedit
# pictures from accepted syllables and converted kanji.
witnesses = {
    "ㅎ": "2818 0727 162634332313041626",
    "하": "2808 0616 152534332212031525 4742 4545",
    "한": "2808 0616 152534432212031525 4743 4545 121242",
    "글": "084847 0646 0545242443232242",
    "に": "1707040222 2747 252343",
    "ほ": "1707040222 2747 2646 3834232223334344",
    "ん": "2702 1525363442",
    "日": "0802484808 0545",
    "本": "0747 2822 261304 263344 1444",
    "中": "060646440424 2822",
    "文": "2827 0747 364213 163142",
    "。": "232434443323",
}
grid["build"](
    grid["DRAWINGS"] | witnesses,
    source.with_name("NothingIme.generated.ttf"),
    "Nothing IME Witness",
    "NothingImeWitness",
)
