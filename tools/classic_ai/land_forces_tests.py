"""Checks for matching army snapshots by player and actual simulation time."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import land_forces


PAIR = [dict(seed="8", seat="2", first_sample_ms="56", last_sample_ms="90002",
             army="8", strength="240", policy=policy) for policy in ("control", "test")]


def trace(t, count=3):
    return [
        "EE-GAME 0 p0 start map=Continental seed=8",
        "EE-GAME 60001 p2 sample army=5 strength=180",
        "EE-AI 60220 p2 next next.view army=2/30",
        "EE-GAME 90002 p2 sample army=8 strength=240",
        "EE-AI 90002 p1 next next.view army=15/675",
        f"EE-AI {t} p2 next next.view army={count}/75",
    ]


class LandForceTests(unittest.TestCase):
    def test_separate_armed_land_from_total(self):
        a, b = land_forces.compare(PAIR, [trace(90002), trace(90002, 4)])
        self.assertEqual((a["army"], a["strength"], a["armed_land"], a["land_strength"]), (8, 240, 3, 75))
        self.assertEqual((b["armed_land"], b["view_ms"]), (4, 90002))

    def test_same_instant_only_and_no_lookahead(self):
        for x, y in ((90001, 90002), (90003, 90003)):
            for row in land_forces.compare(PAIR, [trace(x), trace(y)]):
                self.assertEqual((row["sample_ms"], row["view_ms"]), (60001, 60220))
                self.assertEqual((row["army"], row["armed_land"]), (5, 2))

    def test_invalid_source_or_missing_comparison(self):
        for message, other in [
            ("missing game", trace(90002)[1:]),
            ("one duel", [s.replace("seed=8", "seed=9") for s in trace(90002)]),
            ("totals disagree", [s.replace("strength=240", "strength=1") for s in trace(90002)]),
            ("no recent", [s for s in trace(90003) if "60220" not in s]),
        ]:
            with self.assertRaisesRegex(ValueError, message):
                list(land_forces.compare(PAIR, [trace(90002), other]))
        with self.assertRaisesRegex(ValueError, "same seed"):
            list(land_forces.compare([PAIR[0], dict(PAIR[1], seat="1")], []))


if __name__ == "__main__":
    unittest.main()
