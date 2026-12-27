"""Checks for conflicting orders, shared construction sites and partial traces."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import site_orders as study


def line(ms, body, seat=1):
    return f"EE-AI {ms} p{seat} next {body} | f=0 w=20"


def order(ms, kind, a, b=0, worker=16777351, status="ok", seat=1):
    return line(ms, f"next.cmd {kind} n=1 a={a} b={b} first={worker} result={status}", seat)


class SiteOrders(unittest.TestCase):
    def test_jobs_do_not_cross_updates_seats_or_end(self):
        events = [
            order(10, "build", 31, 221, status="failed"), order(10, "build", 31, 222),
            order(10, "repair", 222), order(10, "repair", 222), order(10, "repair", 224, seat=2),
            order(11, "garrison", 225), order(11, "garrison", 226),
        ]
        row = study.conflicts(events, 1, 10)
        self.assertEqual((row["build"], row["repair"], row["same_job"]), (1, 2, 2))
        self.assertEqual((row["first_ms"], row["conflicts"]), (None, 0))
        self.assertEqual(study.conflicts(events, 1, 11)["first_ms"], 11)

    def test_repeated_worker_in_group(self):
        events = [
            order(20, "build", 50, 66),
            line(20, "next.members garrison ids=4c15293c units=16777365,16777351,16777217"),
            line(20, "next.cmd garrison n=3 a=66 b=0 first=16777365 ids=4c15293c result=ok"),
        ]
        row = study.conflicts(events, 1, 20)
        self.assertEqual((row["garrison"], row["conflicts"], row["from_build"], row["to_garrison"]),
                         (3, 1, 1, 1))
        for bad in (events[1:2], events[2:], [events[1], events[2].replace("4c15293c", "4c15293d")],
                    [events[1], order(20, "stop", 0)]):
            with self.assertRaises(ValueError):
                study.conflicts(bad, 1, 20)

    def test_distinct_jobs_and_diagnostic_counts(self):
        events = [
            order(10, "wall", 11, 222), order(10, "repair", 222),
            order(20, "repair", 20), order(20, "repair", 30),
            line(21, "next.print classic_lua crew.keep worker=8 first=repair other=repair"),
            line(30, "next.print classic_lua build.exit cls=settlement tile=10,12"),
            line(40, "next.print classic_lua build.exit cls=settlement tile=10,12"),
        ]
        row = study.conflicts(events, 1, 100)
        self.assertEqual((row["conflicts"], row["from_wall"], row["to_repair"]), (2, 1, 2))
        self.assertEqual((row["declined"], row["logged_exits"]), (1, 1))
        with self.assertRaises(ValueError):
            study.conflicts(events + [line(60, "next.error in=step")], 1, 100)


if __name__ == "__main__":
    unittest.main()
