from collections import Counter
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import copper_returners as q


def move(ms, x=5, reason="militia"):
    return {"action": "move", "ms": ms, "a": x, "b": 27, "n": 10, "withdrawal": reason}


def follow(moves, *, hits=(), drops=(), loss=None, begin=0, end=200_000):
    counts = Counter()
    history = {"orders": moves, "hits": hits}
    return list(q.track(history, drops, loss, begin, end, counts)), counts


class ReturnTests(unittest.TestCase):
    def test_first_twelve_seconds(self):
        got, stats = follow([move(1), move(12_001)], hits=(1, 12_001, 12_002),
                            drops=((1, 5), (12_001, 15), (12_002, 20), (120_001, 1), (120_002, 50)))
        (_, recent, early, v), = got
        self.assertEqual((recent, early, v["credit"], v["credit_late"]), (1, "same", 36, 21))
        self.assertTrue(v["hit_late"])
        self.assertEqual(stats, Counter(included=1, selections=2, recent=1))

    def test_do_not_classify_the_dead_by_a_later_order(self):
        got, _ = follow([move(1), move(9001, 7)], loss=12_001)
        self.assertEqual(got[0][2], "killed")
        self.assertEqual(got[0][3]["killed"], 1)
        got, _ = follow([move(1), move(9001, 7)], loss=12_002)
        self.assertEqual(got[0][2], "redirect")
        self.assertEqual(got[0][3]["killed"], 1)

    def test_prior_recall_counts_before_copper(self):
        got, stats = follow([move(1, reason="danger_zone"), move(120_001), move(240_002)],
                            begin=100_000, end=360_002)
        self.assertEqual([a[0]["ms"] for a in got], [240_002])
        self.assertEqual(stats["recent"], 1)

    def test_next_withdrawal_can_be_automatic(self):
        got, _ = follow([move(1), {"ms": 50, "action": "gather"}, move(500, 9, "enemy_tower")])
        self.assertEqual(got[0][2], "redirect")

    def test_full_window_and_censoring(self):
        got, stats = follow([move(1), move(120_002), move(250_000)], end=249_999)
        self.assertEqual(len(got), 2)
        self.assertEqual(stats["truncated"], 0)
        got, stats = follow([move(1), move(120_002)], end=240_001)
        self.assertEqual([r[2] for r in got], ["none"])
        self.assertEqual(stats["truncated"], 1)

    def test_later_jobs_and_returns(self):
        log = [move(1), {"action": "gather", "ms": 60_000}, {"action": "stop", "ms": 90_000},
               {"action": "gather", "ms": 95_000}, move(120_000)]
        row = q.activity(log, [(0, 10)], 1, None)
        for k in ("job", "work_60s", "gather", "gather_again", "unpaid_gather", "active_before"):
            self.assertTrue(row[k], k)
        trace = q.recovery(log, [(150_000, 10)], 1, 191_000)
        self.assertTrue(trace["stopped_paid"])
        self.assertTrue(trace["paid_within"])
        self.assertTrue(trace["by3"])
        self.assertFalse(trace["by2"])
        self.assertFalse(trace["move"])
        self.assertFalse(trace["unpaid_loss"])

    def test_early_delivery_and_late_assignment(self):
        orders = [{"action": "gather", "ms": 125_000}]
        trace = q.recovery(orders, [(2, 15)], 1, None)
        self.assertTrue(trace["by2"])
        self.assertTrue(trace["started_late"])
        self.assertFalse(trace["gathered"])
        self.assertFalse(trace["paid_within"])
        self.assertFalse(trace["inactive"])

    def test_chronology(self):
        with self.assertRaises(ValueError):
            follow([move(10), move(7)])
        with self.assertRaises(ValueError):
            follow([move(20)], loss=19)
        with self.assertRaises(ValueError):
            follow([move(20)], loss=30, drops=[(31, 15)])


if __name__ == "__main__":
    unittest.main()
