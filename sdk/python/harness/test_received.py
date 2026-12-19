"""One specific direct row in the received Route Card. No general timeline parser."""

from pathlib import Path
import unittest

from nothing.timeline import Timeline

CARD = Path(__file__).resolve().parents[3] / "runtime/examples/route-card"
INDEX = "composition.timeline"
ART = "route.nothing"
COPY = "return.nothing"
ROW = b"[52,92) V2 route.nothing in 14"


def read_card():
    return {p.name: p.read_bytes() for p in CARD.iterdir() if p.suffix in (".timeline", ".nothing")}


def rebuild(second=ART):
    edit = Timeline(800, 450, fps=24)
    edit.marker("route-check", at=24, label="Check the first reveal")
    edit.place("map.nothing", start=0, duration=96)
    edit.place(ART, track="V2", start=8, duration=36)
    edit.place(second, track="V2", start=52, duration=40, source_start=14)
    return edit


def suggest(files):
    """Keep the sibling beside its dependencies. Work only on the known fixture."""
    if COPY in files:
        raise ValueError("Choose an unused sibling")
    lines = files[INDEX].splitlines(keepends=True)
    matches = [i for i, line in enumerate(lines) if line.rstrip(b"\r\n") == ROW]
    if len(matches) != 1:
        raise ValueError("Review the selected return trip")
    i = matches[0]
    lines[i] = lines[i].replace(ART.encode(), COPY.encode())
    return {INDEX: b"".join(lines), COPY: files[ART]}


def reviewed(before, changes, current):
    """Build a detached delivery from complete byte snapshots. Never patch a live project."""
    if before != current:
        raise ValueError("Reopen the changed project")
    return current | changes


class OneTrip(unittest.TestCase):
    def test_only_one_direct_use(self):
        card = read_card()
        authored = rebuild()
        self.assertEqual(authored.index(), card[INDEX])
        both = authored.replace_source(ART, COPY)
        self.assertEqual([p.source for p in both.placements if p.track == "V2"], [COPY, COPY])
        self.assertEqual(suggest(card), {INDEX: rebuild(COPY).index(), COPY: card[ART]})
        self.assertEqual(card, read_card())

    def test_review_received_edits_and_reopen(self):
        card = read_card()
        changes = suggest(card)
        for later in ({ART: card[ART] + b"\n"}, {COPY: b"reserved"}, {INDEX: card[INDEX] + b"\n"}):
            current = card | later
            with self.assertRaisesRegex(ValueError, "Reopen"):
                reviewed(card, changes, current)
            self.assertEqual(current, card | later)
        with self.assertRaisesRegex(ValueError, "unused"):
            suggest(card | {COPY: b"reserved"})
        for index in (card[INDEX] + ROW, card[INDEX].replace(ROW, b"")):
            with self.assertRaisesRegex(ValueError, "Review"):
                suggest(card | {INDEX: index})

        def received(index):
            return (index + b"# Approved " + ROW + b"\n").replace(b"\n", b"\r\n")

        newer = card | {INDEX: received(card[INDEX])}
        result = reviewed(newer, suggest(newer), newer.copy())
        self.assertEqual(result[INDEX], received(rebuild(COPY).index()))
        self.assertEqual(result[COPY], newer[ART])

    def test_new_reader_of_the_copy_invalidates_a_pending_paint_edit(self):
        card = read_card()
        draft = card | suggest(card)
        paint = {COPY: draft[COPY].replace(b"#F9DE6680", b"#F5B8FF80")}
        # A second writer has made the outbound trip use the same drawing.
        shared = draft | {INDEX: rebuild().replace_source(ART, COPY).index()}
        with self.assertRaisesRegex(ValueError, "Reopen"):
            reviewed(draft, paint, shared)
        self.assertEqual(shared[COPY], card[ART])
        # Keep the other writer's new row. Give only the return a fresh sibling.
        retry = {
            INDEX: shared[INDEX].replace(b"return.nothing in 14", b"pink.nothing in 14"),
            "pink.nothing": paint[COPY],
        }
        result = reviewed(shared, retry, shared.copy())
        self.assertEqual(result[INDEX], rebuild("pink.nothing").replace_source(ART, COPY).index())
        self.assertNotEqual(result[COPY], result["pink.nothing"])
