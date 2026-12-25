"""Regression tests for the raid log replay checker."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import guard_trace as trace


class SupportTests(unittest.TestCase):
    def test_ignore_only_prior_placeholders(self):
        before = ["debugstring EE-AI 56 p0 sim hash units=1/a",
                  "EE-AI 24000 p1 next next.death own=1 guard=-1:-:0",
                  "EE-AI 56000 p1 next next.raid guard0=-1 own0=1 guard_ms=-1"]
        after = [before[0], "EE-AI 24000 p1 next next.death own=1 guard=3:pike:7",
                 "EE-AI 56000 p1 next next.raid guard0=4 own0=1 guard_ms=0"]
        self.assertEqual(trace.compare(before, after), {"events": 3, "hashes": 1})
        for i, a, b in [(0, "1/a", "2/a"), (1, "own=1", "own=0"), (2, "56000", "57000")]:
            wrong = after.copy()
            wrong[i] = wrong[i].replace(a, b)
            with self.assertRaises(ValueError):
                trace.compare(before, wrong)
        with self.assertRaises(ValueError):
            trace.compare(before, after[:-1])

    def test_distance_is_rounded_down(self):
        trace.coverage(0, 10)
        trace.coverage(1, 10)
        for count, distance in ((1, -1), (0, 9), (1, 11)):
            with self.assertRaises(ValueError):
                trace.coverage(count, distance)

    def test_support_must_match_soldier_and_arrival(self):
        c = trace.cases()[3]
        events = [f"EE-AI 40000 p1 next next.print mine.soldier id={i} type=pike" for i in range(c.help)]
        events += ["EE-AI 47000 p1 next next.print mine.sample near=1",
                   "EE-AI 50000 p1 next next.death inc=1 own=4 guard=3:pike:2",
                   "EE-AI 81000 p1 next next.raid id=1 start=29000 ms=21000 lost=1 guard0=-1 own0=0 guard_ms=11000"]
        self.assertEqual(trace.check_support(events, c)["arrived"], 1)
        late = events + ["EE-AI 92000 p1 next next.death inc=2 inc_ms=5000 own=4 guard=3:pike:2"]
        self.assertEqual(trace.check_support(late, c)["later_deaths"], 1)
        with self.assertRaises(ValueError):
            trace.check_support(late+["EE-AI 124000 p1 next next.view end=1"], c)
        for old, new in (("pike:2", "pike:25"), ("11000", "0"), ("11000", "1060"), ("11000", "22000"),
                         ("near=1", "near=0"), ("lost=1", "lost=2")):
            with self.assertRaises(ValueError):
                trace.check_support((line.replace(old, new) for line in events), c)


if __name__ == "__main__":
    unittest.main()
