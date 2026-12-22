"""Regression checks for tower range and stone paid in a paired game."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import tower_range


class TowerRangeTests(unittest.TestCase):
    def setUp(self):
        tower = "class=b_guard_tower_paleo id=71"
        self.lines = [
            f"EE-AI 310438 p2 next next.print classic_lua tower.stats {tower} range=400 level=1 max=1 | s=482",
            f"EE-AI 310438 p2 next next.print classic_lua tower.range {tower} level=1 price=0/0/149/0/0 | s=334",
            "EE-AI 330000 p1 cp spend improve=0/0/0/0/0",
            "EE-AI 330500 p2 cp spend improve=0/0/148/0/0",
            f"EE-AI 370773 p2 next next.print classic_lua tower.stats {tower} range=500 level=2 max=1 | s=334",
            "EE-AI 380000 p1 cp unit.death unit=inf02_spearman killer=2:b_guard_tower_paleo:t kd=5",
            "EE-AI 399000 p2 next next.print classic_lua tower.stats class=b_guard_tower_copper id=89 "
            "range=500 level=2 max=1 | s=355",
            "EE-AI 400001 p1 cp unit.death unit=inf02_spearman killer=2:b_guard_tower_paleo:t kd=6",
        ]

    def read(self, verify=True):
        return tower_range.read(self.lines, 2, 400000, candidate=True, verify_spending=verify)

    def test_debit_progress_and_cutoff(self):
        r = self.read()
        self.assertEqual((r["stone_quote"], r["stone_debited"], r["stone_reported"]), (149, 148, 148))
        self.assertEqual((r["unit_kills"], r["at_least_five_tiles"]), (1, 1))
        self.assertEqual(r["ranges"], "paleo=500/copper=500")

    def test_missing_reported_improvements_in_older_builds(self):
        self.lines[3] = self.lines[3].replace("148", "0")
        with self.assertRaisesRegex(ValueError, "recorded 0"):
            self.read()
        self.assertEqual(self.read(False)["stone_reported"], 0)

    def test_queue_does_not_prove_range_changed(self):
        self.lines[4] = self.lines[4].replace("range=500", "range=400")
        with self.assertRaisesRegex(ValueError, "gain range"):
            self.read()

    def test_duplicate_order_or_unpaid_class(self):
        self.lines.insert(2, self.lines[1])
        with self.assertRaisesRegex(ValueError, "unexpected purchase"):
            self.read()
        self.lines.pop(2)
        self.lines[6] = self.lines[6].replace("level=2", "level=1")
        with self.assertRaisesRegex(ValueError, "unpaid class"):
            self.read()


if __name__ == "__main__":
    unittest.main()
