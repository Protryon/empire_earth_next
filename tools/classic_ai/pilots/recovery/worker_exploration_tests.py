"""Verify combat attribution without treating every explorer as a dead worker."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import worker_exploration as audit


class Casualties(unittest.TestCase):
    def test_contact_is_distinct_from_last_order(self):
        scout, move = dict(action="explore"), dict(action="move")
        rows = [
            dict(before_contact=scout, before_death=move, killer="2:b_guard_tower_bronze:t", d=25),
            dict(before_contact=None, before_death=scout, killer="2:inf04_phalanx:s", d=24),
            dict(before_contact=scout, before_death=scout, killer="2:b_guard_tower_copper:t", d=14),
        ]
        report = audit.summarize(rows, 3)
        self.assertEqual(report["before_contact_known"], 2)
        self.assertEqual(report["before_contact_explore"], 2)
        self.assertEqual(report["before_contact_tower"], 2)
        self.assertEqual(report["before_contact_far"], 1)
        self.assertEqual(report["before_death_known"], 3)
        self.assertEqual(report["before_death_explore"], 2)
        self.assertEqual(report["before_death_tower"], 1)
        self.assertEqual(report["before_death_far"], 0)

    def test_missing_receipts_are_not_a_zero_loss_result(self):
        self.assertEqual(audit.summarize([], 0)["before_contact_explore"], 0)
        with self.assertRaises(ValueError):
            audit.summarize([], 1)


if __name__ == "__main__":
    unittest.main()
