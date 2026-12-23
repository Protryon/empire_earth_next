"""Keep orders before first contact distinct from orders before death."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import withdrawal_losses as losses


class Losses(unittest.TestCase):
    def setUp(self):
        self.order = dict(ms=1000, action="move", a=17, b=41, n=16, withdrawal="militia")
        self.worker = dict(contact_ms=6000, ms=7300, x=25, y=41, d=14, tower=8, own=0,
                           now="fight", doing="move", before_contact=self.order, before_death=dict(ms=7000),
                           killer="1:cav04_war_elephant:s")

    def summary(self, **changes):
        return losses.summarize(dict(combat_deaths=1, casualties=[dict(self.worker, **changes)]))

    def test_interval(self):
        row = self.summary()
        for field in ("ordered", "militia", "moving_when_hit", "ordered_moving_when_hit", "within_5s",
                      "later_order", "near_destination", "near_tower", "near_town", "sent_16",
                      "no_soldier", "cavalry"):
            self.assertEqual(row[field], 1, field)
        self.assertEqual(row["neither"], 0)
        self.assertEqual(row["moving_at_death"], 0)
        self.assertEqual(row["ordered_moving_at_death"], 0)

    def test_missing_tower(self):
        row = self.summary(tower=-1, d=-1, now="move", y=42, contact_ms=6001)
        for field in ("near_destination", "within_5s", "near_tower", "near_town"):
            self.assertEqual(row[field], 0, field)
        for field in ("moving_without_soldier", "ordered_moving_at_death", "neither"):
            self.assertEqual(row[field], 1, field)

    def test_late_order(self):
        row = self.summary(before_contact=None, before_death=self.order, doing="farm", now="move", own=2)
        self.assertEqual(row["ordered"], 0)
        self.assertEqual(row["moving_when_hit"], 0)
        self.assertEqual(row["moving_at_death"], 1)
        self.assertEqual(row["moving_without_soldier"], 0)

    def test_bad_trace(self):
        self.assertFalse(any(losses.summarize(dict(combat_deaths=0)).values()))
        with self.assertRaises(ValueError):
            losses.summarize(dict(combat_deaths=1))
        for time in (900, None, 8800):
            with self.assertRaises(ValueError):
                self.summary(contact_ms=time)


if __name__ == "__main__":
    unittest.main()
