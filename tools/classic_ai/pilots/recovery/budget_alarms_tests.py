"""Tests for emergency spending diagnostics."""
import sys
from pathlib import Path
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import budget_alarms as budget


class TestAlarms(unittest.TestCase):
    def setUp(self):
        self.sample = dict(size=7, threat=2, strength=1, queued=0, share=1000,
                           goal=(2640, 0, 0, 1320, 1320), stock=(2807, 40, 101, 428, 1271),
                           rate=(246, 12, 0, 15, 167))
        self.choice = dict(free=1, requests=14, production=1, cash=1, budget=0, cost=(30, 0, 0, 0, 30))

    def test_resource_can_be_recovered(self):
        self.assertEqual(budget.supply(self.sample, [self.choice]*2),
                         ["outmatched", "empty", "saving", "blocked", "income"])
        for cost in [(0, 40, 0, 30, 0), (0, 0, 0, 0, 84), (0, 42, 0, 0, 30), (20, 0, 0, 0, 0)]:
            self.assertNotIn("income", budget.supply(self.sample, [dict(self.choice, cost=cost)]))
        self.sample["rate"] = (246, 12, 0, 15, 78)
        self.assertNotIn("income", budget.supply(self.sample, [self.choice]))

    def test_threat_and_paid_queue(self):
        self.assertFalse(budget.supply(dict(self.sample, threat=1), [self.choice]))
        self.assertEqual(budget.supply(dict(self.sample, queued=1), [self.choice]), ["outmatched"])
        self.assertNotIn("blocked", budget.supply(self.sample, [dict(self.choice, free=0)]))

    def test_last_four_price_and_priority(self):
        sample = dict(self.sample, epoch=3, size=3, rate=(246, 12, 0, 15, 60))
        self.assertIn("urgent", budget.supply(sample, [self.choice], urgent=True))
        for changes in (dict(size=4), dict(epoch=2), dict(queued=1), dict(rate=(246, 12, 0, 15, 59))):
            self.assertNotIn("urgent", budget.supply(dict(sample, **changes), [self.choice], urgent=True))
        choices = [self.choice, dict(self.choice, cost=(30, 0, 0, 0, 10))]
        self.assertEqual(budget.supply(sample, choices, urgent=True)[-1], "income")
        self.assertEqual(budget.supply(sample, [self.choice])[-1], "blocked")

    def test_urgent_receipts(self):
        start = "EE-AI 421 p1 next next.cmd train n=1 a=2024 b=1 result=ok | f=120"
        paid = ("EE-AI 421 p1 next next.print classic_lua urgent.train class=spear tech=2024 army=3 "
                "age=3 slow=iron draw=iron cost=30 income=60 | f=120")
        self.assertFalse(list(budget.orders([start, paid], 1, 421)))
        self.assertEqual(len(list(budget.orders([start, paid], 1, 421, urgent=True))), 1)
        for key, value in [("age=3", "age=2"), ("army=3", "army=4"), ("60", "59"), ("2024", "2010")]:
            with self.assertRaises(ValueError):
                list(budget.orders([start, paid.replace(key, value)], 1, 421, urgent=True))

    def test_receipt_must_match(self):
        start = "EE-AI 421 p1 next next.cmd train n=1 a=2024 b=1 result=ok | f=120"
        paid = ("EE-AI 421 p1 next next.print classic_lua relief.train class=spear tech=2024 army=0 "
                "age=2 slow=gold draw=iron cost=30 income=60 | f=120")
        self.assertEqual([t for t, _ in budget.orders([start, paid], 1, 421)], [421])
        self.assertFalse(list(budget.orders([start, paid], 2, 421)))
        for rows in [[paid], [start, paid, paid], [start.replace("ok", "fail"), paid],
                     [start, paid.replace("2024", "2010")], [start, paid.replace("421", "422")],
                     [start, paid.replace("60", "59")], [start, paid.replace("iron", "gold")]]:
            with self.assertRaises(ValueError):
                list(budget.orders(rows, 1, 500))


if __name__ == "__main__":
    unittest.main()
