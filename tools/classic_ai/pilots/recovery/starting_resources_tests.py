"""Regression tests for the paired High and Low opening comparison."""
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))
import starting_resources as study


class Resources(unittest.TestCase):
    labels = ("old", "new", "swapped_old", "swapped_new")

    def setUp(self):
        scratch = TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.root = Path(scratch.name)
        self.games = [self.root / "7" / f"2-{label}" for label in self.labels]
        for i, folder in enumerate(self.games):
            folder.mkdir(parents=True)
            config = dict(seeds=[7], seconds=10800 if i < 2 else 4800, policy=i % 2)
            if i < 2:
                config["resources"] = "high"
            (folder / "config.json").write_text(json.dumps(config))
            (folder / "opening").write_text(
                f"STATE rng=123a oos={i}\nphysics clock=2\nTOWN 1\nTOWN 2\n"
                "U 1 x=3\nREGION 1\nUPDATE 1\n")

    def settings(self):
        return study.settings(self.games, 7, 3600)

    def test_hold_policies_and_maps_fixed(self):
        self.assertEqual(self.settings(), ["high", "high", "low", "low"])
        with self.assertRaisesRegex(ValueError, "duration"):
            study.settings(self.games, 7, 5000)

    def test_reject_changed_units_or_rng(self):
        path = self.games[3] / "opening"
        source = path.read_text()
        for field in ("x=3", "rng=123a", "UPDATE 1"):
            path.write_text(source.replace(field, field + "4"))
            with self.assertRaisesRegex(ValueError, "changed setup"):
                self.settings()
        path.write_text("")
        with self.assertRaisesRegex(ValueError, "incomplete"):
            self.settings()

    def test_both_policies_must_change_stock_only(self):
        path = self.games[2] / "config.json"
        config = json.loads(path.read_text())
        path.write_text(json.dumps(dict(config, resources="high")))
        with self.assertRaisesRegex(ValueError, "resource setting"):
            self.settings()
        path.write_text(json.dumps(dict(config, policy=1)))
        with self.assertRaisesRegex(ValueError, "changed setup"):
            self.settings()

    def test_distance_is_relative_to_the_owner(self):
        lines = [
            f"EE-AI {ms} p{owner} cp unit.death unit={unit} d={d} killer={killer}:unit:s"
            for ms, owner, unit, d, killer in (
                (30, 2, "inf02_spearman", 16, 1), (30, 2, "arch02_slinger", 17, 1),
                (30, 2, "cav03_horseman", 30, 1), (31, 2, "inf01_clubman", 31, 1),
                (30, 1, "inf01_clubman", 31, 2), (30, 2, "inf01_clubman", 5, -1),
                (30, 1, "domestic_wolf", 1, 2), (30, 2, "inf01_clubman", -1, 1))]
        actual = study.casualties(lines, 2, 30)
        self.assertEqual([actual["soldiers_" + k] for k in study.DISTANCES], [1, 2, 0, 1])
        self.assertEqual([actual["enemy_soldiers_" + k] for k in study.DISTANCES], [0, 0, 1, 0])

    def test_no_shortened_or_misaligned_windows(self):
        def score(ms):
            return {"policy": "a", "sample_ms": ms, "military_exchange": 0, "relative_military_exchange": 0,
                    "deposit_net_advantage": 0, **{p + k: 0 for p in ("", "enemy_") for k in study.FIELDS}}

        paid = dict.fromkeys(study.matched_spending.KINDS, 0)
        receipts = [([10, 20], paid)] * 3 + [([11, 20], paid)]
        with (patch.object(study.panel, "score", return_value=[score(60010)] * 2) as scores,
              patch.object(study.panel.duel.game_log, "path_lines", return_value=[]),
              patch.object(study.matched_spending, "spending", side_effect=receipts)):
            with self.assertRaisesRegex(ValueError, "clocks"):
                study.compare(self.root, 7, self.labels, 1, {})
            scores.return_value = [score(30000)]
            with self.assertRaisesRegex(ValueError, "before"):
                study.compare(self.root, 7, self.labels, 1, {})


if __name__ == "__main__":
    unittest.main()
