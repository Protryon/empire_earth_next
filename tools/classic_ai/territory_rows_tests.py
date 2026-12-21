"""Verify the pairing and perspective of the territory CSVs."""
import csv
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import territory_rows as report


class TerritoryRowTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.folder = Path(tmp.name)
        for ms in (100, 500):
            resume = self.folder / f"resume-{ms}"
            resume.mkdir()
            (resume / "verified.json").write_text(json.dumps({"at_ms": ms}))
        config = dict(source=str(self.folder), checkpoint={"at_ms": 500}, candidate_seat=1)
        (self.folder / "config.json").write_text(json.dumps(config))
        log = ("EE-GAME 0 p0 start seed=4\n"
               "EE-GAME 500 p1 sample citizens=8 boats=2 army=3 got=9/0/0/0/0\n"
               "EE-GAME 30000 p1 sample citizens=7 boats=2 army=4 got=0/5/2/0/0\n")
        for folder in (self.folder / "resume-500", self.folder):
            (folder / "game.log").write_text(log)
        self.write()

    def write(self, **changes):
        record = dict.fromkeys(report.COLUMNS, "")
        record.update(seed=4, policy="control", first_sample_ms=500, last_sample_ms=30000, workers=5,
                      army=4, land_combat_deaths=0, result="cap")
        with (self.folder / "positions.csv").open("w", newline="") as stream:
            w = csv.DictWriter(stream, fieldnames=list(record))
            w.writeheader()
            w.writerows([record, dict(record, policy="candidate", **changes)])

    def test_reversed_seat_inverts_exchange_and_outcome(self):
        row = dict(result="win", workers="30", enemy_workers="45", military_exchange="10", net_advantage="-20")
        changed = report.orient(row, 2)
        self.assertEqual((changed["result"], changed["workers"], changed["enemy_workers"]), ("loss", "45", "30"))
        self.assertEqual((changed["military_exchange"], changed["net_advantage"]), (-10, 20))
        self.assertEqual(report.orient(dict(row, result="cap"), 2)["result"], "cap")
        self.assertEqual(row["workers"], "30")

    def test_match_verified_save_and_share_control(self):
        records = report.collect([("b", self.folder), ("a", self.folder)])
        self.assertEqual([r["policy"] for r in records], ["control", "a", "b"])
        self.assertEqual(records[0]["tail_gathered"], 7)
        self.assertIsNone(records[0]["restored_ms"])
        self.assertEqual(records[0]["lost_farms"], "")

    def test_reject_wrong_checkpoint_and_duplicate_comparisons(self):
        with self.assertRaisesRegex(ValueError, "duplicate"):
            report.collect([("a", self.folder), ("a", self.folder)])
        (self.folder / "resume-500/verified.json").write_text("{}")
        with self.assertRaisesRegex(ValueError, "checkpoint"):
            report.collect([("a", self.folder)])

    def test_old_trial_only_corrects_a_matching_off_map_loss_before_cutoff(self):
        with (self.folder / "game.log").open("a") as stream:
            for ms in (5000, 30001):
                stream.write(f"EE-AI {ms} p1 next next.death unit=citizen x=-10000 y=-10000 d=14200 killer=2:spear:s\n")
            stream.write("EE-AI 5000 p2 next next.death unit=citizen x=-10000 y=-10000 d=14200 killer=1:spear:s\n")
        self.write(land_combat_deaths=1, land_combat_unlocated=1)
        _, row = report.collect([("old", self.folder)])
        self.assertEqual((row["land_combat_deaths"], row["land_combat_unlocated"], row["land_off_map"]), (0, 0, 1))
        self.write(land_combat_deaths=1, land_combat_unlocated=0)
        with self.assertRaisesRegex(ValueError, "mismatched"):
            report.collect([("wrong", self.folder)])

    def test_reject_different_cutoffs_and_inconsistent_scores(self):
        self.write(last_sample_ms=500)
        with self.assertRaisesRegex(ValueError, "unpaired"):
            report.collect([("a", self.folder)])
        self.write(workers=99)
        with self.assertRaisesRegex(ValueError, "mismatched"):
            report.collect([("a", self.folder)])


if __name__ == "__main__":
    unittest.main()
