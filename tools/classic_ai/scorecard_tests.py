"""Regression tests for the economy and army snapshot windows."""
from pathlib import Path
import json
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import scorecard


def sample(at, army, citizens):
    player = dict(index=2, epoch=3, army=army, strength=army * 100, citizens=citizens,
                  value=100, resources={"wood": 5, "food": 6}, buildings=2, towers=1)
    return dict(game_ms=at, players=[dict(player, index=3, army=1, citizens=1), player])


class ScorecardTests(unittest.TestCase):
    def test_citizen_loss_breakdown_by_side_and_cutoff(self):
        final = dict(citizens=10, army=2, strength=200, economy=110, result="cap", bronze_ms=None)
        game = dict(seed=1, start_ms=0, end_ms=120000, players={"2": final, "3": final})
        income = "cp income got=1/0/0/0/0 gatherers=1/0/0/0/0"
        loss = ("cp losses citizens=6 buildings=0 other=0 "
                "citizens_by_distance=1/2/3 citizens_by_killer=4/0/2")
        with tempfile.TemporaryDirectory() as root:
            path = Path(root) / "1"
            path.mkdir()
            (path / "report.json").write_text(json.dumps({"samples": [sample(60000, 2, 10)]}))
            (path / "trace").write_text("\n".join(
                f"debugstring EE-AI {at} p{seat} {msg}" for at, seat, msg in
                [(100, 2, income), (100, 3, income), (60000, 3, loss), (60001, 2, loss)]))
            row = scorecard.position(path.parent, "1", game, 3, 60000, {})
        self.assertEqual([row["lost_citizens_" + k] for k in scorecard.CITIZEN_LOSSES], [1, 2, 3, 4, 0, 2])
        self.assertEqual(row["enemy_lost_citizens_by_player"], 0)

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
