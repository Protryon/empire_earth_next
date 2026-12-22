"""Checks for the queue trace readers. Run with python3 -I."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import barracks
import queue_orders


def order(ms=100, player=1, kind=2024, producer=17, count=1, requested=1, result="ok"):
    return (f"EE-AI {ms} p{player} next next.cmd train n={count} a={kind} b={requested} ids=abcd "
            f"first={producer} result={result} reason=none | f=5 w=11 s=2 g=0 i=0\n")


def change(first, second):
    return queue_orders.first_change(queue_orders.batches(first, 1), queue_orders.batches(second, 1),
                                     {"2024": "spear", "3011": "mace"})


class Orders(unittest.TestCase):
    def test_new_producer(self):
        old = [order(), order(kind=3011)]
        new = [order(), order(kind=3011, producer=24)]
        self.assertEqual(change(old, new), dict(ms=100, change="producer",
                                               previous="spear*1@17/mace*1@17", updated="spear*1@17/mace*1@24"))

    def test_new_time(self):
        new = [order(ms=99), order(ms=103)]
        self.assertEqual(change([order()], new),
                         dict(ms=99, change="orders", previous="", updated="spear*1@17"))

    def test_paid_only(self):
        old = [order(player=2), order(result="refused", count=0), order(count=2, requested=5)]
        self.assertEqual(change(old, [order(count=2, requested=2)])["change"], "same")
        self.assertEqual(change(old, [])["previous"], "spear*2@17")
        with self.assertRaises(ValueError):
            change([order(count=2, requested=1)], [])

    def test_unchanged_length_different_class(self):
        self.assertEqual(change([order()], [order(kind=3011)])["change"], "orders")

    def test_out_of_order(self):
        with self.assertRaises(ValueError):
            list(queue_orders.batches([order(), order(ms=50)], 1))


class Snapshots(unittest.TestCase):
    line = ("EE-AI 140 p1 next next.print classic_lua queue.inspect class=mace ask=4 try=1 "
            "size=2 free=1 live=1 before=14:0/21:3 now=0/4 | f=3 w=0 s=0 g=4 i=1")

    def test_mismatched_busy_building(self):
        records = list(barracks.inspections([self.line.replace("p1", "p2"), self.line], 1))
        self.assertEqual(len(records), 1)
        self.assertEqual(records[0]["stale"], 1)
        self.assertEqual(records[0]["cached_idle"], records[0]["actual_idle"])

    def test_truncated_or_ambiguous(self):
        for edit in ("size=3", "live=0", "before=14:0/14:3", "now=0/-1"):
            with self.subTest(edit=edit), self.assertRaises(ValueError):
                list(barracks.inspections([self.line + " " + edit], 1))


if __name__ == "__main__":
    unittest.main()
