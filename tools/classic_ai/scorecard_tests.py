"""Regression tests for the economy and army snapshot windows."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scorecard


def sample(at, army, citizens):
    player = dict(index=2, epoch=3, army=army, strength=army * 100, citizens=citizens,
                  value=100, resources={"wood": 5, "food": 6}, buildings=2, towers=1)
    return dict(game_ms=at, players=[dict(player, index=3, army=1, citizens=1), player])


class ScorecardTests(unittest.TestCase):
    def test_recovery_before_cutoff_and_later_loss(self):
        data = [sample(1000, 0, 10), sample(60000, 0, 10), sample(120000, 3, 0),
                sample(180000, 0, 2), sample(180875, 0, 2), sample(240000, 0, 2),
                sample(300000, 1, 5), sample(360000, 0, 0)]
        result = scorecard.snapshots(data, 0, 300000, 2)
        self.assertEqual(result["zero_army_streak"], 2)
        self.assertEqual(result["zero_citizens_streak"], 1)
        self.assertEqual(result["citizens"], 5)
        self.assertEqual(result["army"], 1)
        self.assertEqual(result["economy"], 111)
        self.assertEqual(scorecard.snapshots(data, 0, 300000, 3)["zero_army_streak"], 0)

    def test_army_can_have_no_strength(self):
        last = sample(120000, 6, 0)
        last["players"][1]["strength"] = 0
        result = scorecard.snapshots([sample(60000, 30, 5), last], 0, 120000, 2)
        self.assertEqual(result["zero_army_streak"], 0)
        self.assertEqual(result["zero_strength_streak"], 1)
        self.assertEqual(result["zero_citizens_streak"], 1)

    def test_does_not_use_later_snapshot(self):
        with self.assertRaisesRegex(ValueError, "no samples"):
            scorecard.snapshots([sample(5000, 1, 2)], 0, 4000, 2)


if __name__ == "__main__":
    unittest.main()
