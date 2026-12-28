"""Check exposure, attribution and verification of hiring probes."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import center_exits as c
from arrivals_tests import arrival, center, receipt


class CenterTests(unittest.TestCase):
    def test_exclude_short_minutes_and_garrison_losses(self):
        worker = dict(seen_ms=1000, risk=1, amount=0, first_ms=None, death_ms=61_000, off_map=0)
        crew = [worker, worker | dict(seen_ms=1001), worker | dict(off_map=1),
                worker | dict(risk=0, amount=45, first_ms=44_000, death_ms=None, off_map=None)]
        self.assertEqual(c.outcomes(crew, 61_000),
                         dict(new_workers=4, new_exposed=3, new_delivered=1, new_value=45,
                              new_died_first=2, new_full_minute=3, new_died_minute=1))

    def test_follow_new_ids_between_decision_and_paired_stop(self):
        rows = [arrival(9, 1), center(10, 3, 2), receipt(11, 4), center(11, 4, 1),
                arrival(11, 7, 1), arrival(12, 8), arrival(12, 9).replace("p1", "p2"),
                "EE-AI 13 p1 - deposit unit=1 amount=70", "EE-AI 13 p1 - deposit unit=7 amount=15",
                "EE-AI 15 p1 next next.death unit=citizen id=8 x=-10000 y=-10000",
                "EE-AI 16 p1 - deposit unit=7 amount=45",
                "EE-AI 17 p1 next next.death unit=citizen id=7 x=20 y=15"]
        buildings, people = c.decisions(rows, 1, 10, 16)
        mixed = [row.replace("unit=citizen id=8", "unit=female_citizen id=8") for row in rows]
        self.assertEqual((buildings, people), c.decisions(mixed, 1, 10, 16))
        self.assertEqual([x["building"] for x in buildings], ["3"])
        self.assertEqual([x["unit"] for x in people], [7, 8])
        a, b = people
        self.assertEqual((a["first_ms"], a["amount"], a["risk"], a["death_ms"]), (3, 60, 1, None))
        self.assertEqual((b["first_ms"], b["death_ms"], b["off_map"]), (None, 5, 1))
        with self.assertRaisesRegex(ValueError, "duplicate worker death"):
            c.decisions(rows+[rows[-3]], 1, 10, 17)
        with self.assertRaisesRegex(ValueError, "duplicate worker arrival"):
            c.decisions(rows+[rows[4]], 1, 10, 17)

    def test_full_history_checks(self):
        with TemporaryDirectory() as tmp:
            paths = Path(tmp) / "ordinary", Path(tmp) / "observer"
            for p in paths:
                p.mkdir()
                (p / "ticks").write_text("exact")
                (p / "game.log").write_text(receipt(50, 11)+"\n")
            a, b = paths
            with (b / "game.log").open("a") as f:
                print(center(50, 11, 3), file=f)
                print(arrival(600, 9), file=f)
            c.verify(a, b, 1)
            with self.assertRaisesRegex(ValueError, "history"):
                c.verify(a, b, 2)
            with (b / "game.log").open("a") as f:
                print(receipt(650, 11), file=f)
            with self.assertRaisesRegex(ValueError, "history"):
                c.verify(a, b, 1)
            (a / "ticks").write_text("different")
            with self.assertRaisesRegex(ValueError, "ticks"):
                c.verify(a, b, 1)

    def test_instrument_once(self):
        src = (Path(__file__).resolve().parents[4] / "data/ai/classic_lua/purchasing.lua").read_text()
        observed = c.observe(src).decode()
        self.assertEqual(observed.count("classic_lua labor.center "), 1)
        self.assertEqual(observed.count("classic_lua labor.arrival "), 1)
        with self.assertRaisesRegex(ValueError, "unique"):
            c.observe(src + src)
        with self.assertRaisesRegex(ValueError, "already"):
            c.observe(observed)


if __name__ == "__main__":
    unittest.main()
