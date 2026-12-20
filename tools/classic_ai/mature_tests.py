"""Timed late-epoch games retain weak economies and distinguish land workers from boats."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import mature


class LateEconomyTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        (self.folder / "log").write_text("SAVE 0 requested at game ms 60062 PT 2640\n")
        (self.folder / "trace").write_text(
            "debugstring EE-AI 60062 p2 next next.view epoch=8 cit=61 idle=1 boats=2 army=1/1\n"
            "debugstring EE-AI 30400 p3 next next.view epoch=8 cit=53 idle=0 boats=10 army=1/1\n")
        p = dict(human=False, epoch=8, strength=1, citizens=63, buildings=45, army=12,
                 naval=1, air=2, value=100, resources={"food": 101})
        self.report = dict(samples=[dict(game_ms=60062, players=[dict(p, index=i) for i in (2, 3)])])

    def test_census_keeps_both_sides_and_their_own_worker_sample_times(self):
        at, sides = mature.census(self.folder, self.report, 8, 60000)
        self.assertEqual(at, 60062)
        self.assertEqual(sides[2]["land_workers"], 61)
        self.assertEqual(sides[3]["land_workers"], 53)
        self.assertEqual(sides[3]["fishing_boats"], 10)
        self.assertEqual(sides[3]["view_ms"], 30400)
        self.assertEqual(sides[3]["economy"], 201)

    def test_reject_wrong_epoch_missing_clock_or_missing_worker_sample(self):
        with self.assertRaisesRegex(ValueError, "starting epoch"):
            mature.census(self.folder, self.report, 10, 60000)
        with self.assertRaisesRegex(ValueError, "late checkpoint"):
            mature.census(self.folder, self.report, 8, 120000)
        (self.folder / "trace").write_text("")
        with self.assertRaisesRegex(ValueError, "missing worker"):
            mature.census(self.folder, self.report, 8, 60000)


if __name__ == "__main__":
    unittest.main()
