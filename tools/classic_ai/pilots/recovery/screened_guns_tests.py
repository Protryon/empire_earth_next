"""Exercise combat receipts, ownership and the start boundary in a saved fight."""
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import screened_guns as guns
from artillery_windows_tests import line

SAMPLE = "EE-GAME 5 p2 sample epoch=6 citizens=72 army=37"
ATTACK = "next next.cmd attack n=2 a=19 b=0 ids=cdef first=7 result=ok"


class Engagement(unittest.TestCase):
    def test_batches_and_costs(self):
        lines = [SAMPLE, line(1, ATTACK, 2), line(2, ATTACK, 1),
                 line(2, ATTACK.replace("n=2", "n=25").replace("ok", "no"), 2),
                 line(2, ATTACK, 2), line(3, ATTACK.replace("n=2", "n=8").replace("a=19", "a=33"), 2),
                 line(3, "combat hit source=19 victim=2 hp=43"),
                 line(3, "combat hit source=19 victim=3 hp=12", 2),
                 line(4, "combat hit source=4 victim=19 hp=53", 2),
                 line(4, "cp unit.death unit=foo id=3 last=19", 2),
                 line(4, "cp building.lost unit=b_guard_tower id=77 last=19", 2),
                 line(4, "cp building.lost unit=b_farm id=30 last=7", 2),
                 line(4, "cp unit.death unit=gun id=19 last=10"),
                 line(5, "cp unit.death unit=foo id=20 last=19"),
                 line(10002, ATTACK.replace("n=2", "n=9"), 2),
                 line(10003, ATTACK.replace("n=2", "n=55"), 2)]
        result = guns.engagement(lines, 2, 2, 10003, "19")
        self.assertEqual((result["first_batch"], result["peak_batch"], result["gun_batch"]), (2, 8, 9))
        self.assertEqual((result["gun_first_ms"], result["gun_died_ms"]), (0, 2))
        self.assertEqual((result["gun_hp_lost"], result["gun_damage"]), (53, 43))
        self.assertEqual((result["gun_kills"], result["gun_buildings"]), (1, 1))
        self.assertEqual((result["towers_lost"], result["buildings_lost"]), (1, 2))
        self.assertEqual((result["army"], result["workers"]), (37, 72))

    def test_no_shot_and_no_census(self):
        row = guns.engagement([SAMPLE], 2, 5, 10, "19")
        self.assertEqual(row["gun_batch"], 0)
        self.assertIsNone(row["gun_first_ms"])
        self.assertIsNone(row["gun_died_ms"])
        self.assertIsNone(guns.engagement([SAMPLE], 2, 5, 10)["gun_batch"])
        for seat, start, end in ((1, 0, 10), (2, 6, 10), (2, 0, 5)):
            with self.assertRaisesRegex(ValueError, "no player sample"):
                guns.engagement([SAMPLE], seat, start, end)

    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.folders = [Path(temp.name) / tag for tag in ("control", "variant")]
        for i, path in enumerate(self.folders):
            path.mkdir()
            (path / "game.log").write_text(line(2, ATTACK, 2) if not i else SAMPLE)
            (path / "ticks").write_text(f"LOADED ms=1 pt=5\nCT 1 ms=3 rng={i}\nCT 2 ms=6 rng=0\n")

    def test_accept_decision_at_start(self):
        _, tick, order = guns.validate(*self.folders, 2, 2, 6, "19")
        self.assertEqual((tick, order), (3, 2))
        with self.assertRaisesRegex(ValueError, "did not attack"):
            guns.validate(*self.folders, 2, 2, 6, "20")

    def test_refuse_early_difference_partial_recording_or_changed_load(self):
        with self.assertRaisesRegex(ValueError, "diverged"):
            guns.validate(*self.folders, 2, 3, 6, None)
        with self.assertRaisesRegex(ValueError, "incomplete"):
            guns.validate(*self.folders, 2, 2, 7, None)
        (self.folders[1] / "ticks").write_text("LOADED ms=1 pt=6\nCT 1 ms=6 rng=0\n")
        with self.assertRaisesRegex(ValueError, "mismatched loads"):
            guns.validate(*self.folders, 2, 2, 6, None)


if __name__ == "__main__":
    unittest.main()
