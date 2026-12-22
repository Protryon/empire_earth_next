import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import builder_orders


def line(ms, body):
    return f"EE-AI {ms} p1 next {body}"


def command(ms, action, worker, a, b=0, *, result="ok", n=1):
    return line(ms, f"next.cmd {action} first={worker} n={n} a={a} b={b} result={result}")


def start():
    return [command(123, "build", 7, 43, 55),
            line(123, "next.print classic_lua settlement.order resource=iron x=3 y=4 patch=3,2 workers=4"),
            line(123, "next.print classic_lua settlement.builder id=7 action=idle waiting=0 target=-1")]


class BuilderOrdersTests(unittest.TestCase):
    def test_first_new_order_from_same_worker(self):
        events = start() + [
            command(123, "repair", 7, 55), command(123, "move", 7, 1, n=2),
            command(123, "repair", 7, 99, result="failed"), command(123, "gather", 7, 42),
            command(123, "repair", 7, 71), command(124, "repair", 12, 55),
            line(124, "building.lost id=55 built=0 hp=1 last_owner=-1"), command(124, "delete", 55, 0),
        ]
        job, = builder_orders.orders(events, 1)
        self.assertEqual((job["next"], job["target"], job["same_repair"]), ("gather", "42", 1))
        self.assertEqual((job["helper_ms"], job["lost_ms"], job["canceled"]), (1, 1, 1))
        summary = builder_orders.summarize([job])
        self.assertEqual((summary["direct_gather"], summary["one_hp"], summary["canceled"]), (1, 1, 1))

    def test_payments_follow_site_across_workers(self):
        events = start() + [
            command(123, "gather", 8, 10), command(124, "repair", 7, 60),
            line(125, "deposit store=55 amount=0"), line(126, "deposit store=54 amount=14"),
            line(127, "deposit store=55 amount=12"), line(120123, "deposit store=55 amount=12"),
            line(120124, "deposit store=55 amount=15"), line(120126, "building.lost id=55 built=1 hp=1 last_owner=2")
        ]
        job, = builder_orders.orders(events, 1, 120125)
        self.assertEqual(job["next"], "")
        self.assertEqual((job["first_payment_ms"], job["paid_in_120s"]), (4, 24))
        self.assertIsNone(job["lost_ms"])
        job, = builder_orders.orders(events, 1)
        self.assertEqual((job["lost_ms"], job["enemy"], job["canceled"]), (120003, 1, 0))

    def test_trace_must_match_worker(self):
        events = start()
        events[-1] = events[-1].replace("id=7", "id=8")
        with self.assertRaises(ValueError):
            list(builder_orders.orders(events, 1))


if __name__ == "__main__":
    unittest.main()
